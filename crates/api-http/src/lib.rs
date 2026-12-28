//! HTTP adapter of the control plane.
//!
//! * [`auth`]: OIDC/JWT verification with a hardened JWKS cache.
//! * [`error`]: the single error envelope, completed with the trace id by [`context`].
//! * [`router`]: the Axum router with body-size, timeout and panic protection.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::middleware::from_fn;
use axum::routing::get;
use sagat_application::clock::Clock;
use sagat_application::identity::{IdentityService, IdentityStore};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::{RequestBodyTimeoutLayer, TimeoutLayer};

mod admission;
pub mod auth;
pub mod blobs;
mod concurrency;
mod context;
mod core;
pub mod denial;
mod dto;
mod dto_batch;
mod dto_chains;
mod dto_database;
mod dto_declared_operations;
mod dto_events;
mod dto_exec;
mod dto_gov;
mod dto_ops;
mod dto_primitives;
mod dto_resets;
mod dto_schedules;
mod dto_scripts;
mod dto_versioning;
pub mod error;
pub mod exec;
mod extract;
pub mod governance;
mod limits;
#[path = "routes/reveal_grants.rs"]
pub mod reveal_grants;
mod routes;
mod server;
pub mod streams;
pub mod studio;

pub use auth::{AuthConfig, HttpJwksFetcher, TokenVerifier};
pub use blobs::HttpBlobTransfer;
pub use concurrency::{TenantAtCapacity, TenantConcurrency, TenantPermit};
pub use core::Core;
pub use exec::{Exec, ExecState};
pub use extract::{
    Authenticated, Budgets, authenticate_bearer, authenticate_bearer_with, parse_bearer,
};
pub use governance::{GovState, Governance};
pub use limits::{
    DEFAULT_MAX_TRACKED_KEYS, MAX_RETRY_AFTER, RateLimitConfig, RateLimitConfigError, RateLimiter,
    not_serving,
};
pub use routes::declared_operations::DeclaredOperationApiState;
pub use routes::primitives::ApprovalApiState;
pub use server::{HttpTlsConfig, ServerConfig, serve, serve_tls, serve_unix};

/// Shared handler state. Cloning is cheap (a few `Arc`s).
pub struct AppState<S, C> {
    pub identity: Arc<IdentityService<S, C>>,
    pub verifier: Arc<TokenVerifier>,
    /// Publication switches advertised to all authenticated tenants of this replica.
    pub(crate) capabilities: Arc<[sagat_application::capabilities::AdvertisedCapability]>,
    /// Per-tenant request budget, checked after authentication.
    pub limiter: Arc<RateLimiter>,
    /// Per-subject request budget, checked right after the token verifies and BEFORE any database
    /// lookup, so a caller who holds a valid token but no membership (or names a tenant that does
    /// not exist) cannot make the database work for free. Keyed by the token's `sub`: the verifier
    /// accepts a single configured issuer, so `(iss, sub)` would add nothing.
    pub subject_limiter: Arc<RateLimiter<String>>,
    /// Requests of one tenant being served at once. [`router`] replaces it with the cap of its
    /// [`HttpLimits`], so the cap is configured in one place together with the other limits.
    pub tenant_concurrency: Arc<TenantConcurrency>,
    /// Last readiness probe result, so a flood of `/v1/ready` calls cannot exhaust the pool.
    pub(crate) ready_cache: Arc<Mutex<Option<(Instant, bool)>>>,
    /// Serialises readiness refreshes so concurrent probes share one storage ping.
    pub(crate) ready_refresh: Arc<tokio::sync::Mutex<()>>,
    /// Whether this process may serve (the instance-capability registry, `FR-018-052`): while it is closed every
    /// call but the liveness probe is answered `503 UNAVAILABLE` / `BINARY_CAPABILITY_MISSING`. `None` is a process
    /// with no registry (a test), which serves.
    pub(crate) serving_gate: Option<Arc<sagat_application::instances::ServingGate>>,
}

impl<S, C> AppState<S, C> {
    /// State with the default budgets.
    #[must_use]
    pub fn new(identity: IdentityService<S, C>, verifier: TokenVerifier) -> Self {
        Self::assemble(
            identity,
            verifier,
            RateLimiter::from_valid(RateLimitConfig::default()),
        )
    }

    /// State with an explicit per-tenant budget.
    ///
    /// # Errors
    /// [`RateLimitConfigError`] when the budget is not usable (NaN, infinite or too small).
    pub fn with_rate_limit(
        identity: IdentityService<S, C>,
        verifier: TokenVerifier,
        rate_limit: RateLimitConfig,
    ) -> Result<Self, RateLimitConfigError> {
        Ok(Self::assemble(
            identity,
            verifier,
            RateLimiter::new(rate_limit)?,
        ))
    }

    fn assemble(
        identity: IdentityService<S, C>,
        verifier: TokenVerifier,
        limiter: RateLimiter,
    ) -> Self {
        Self {
            identity: Arc::new(identity),
            verifier: Arc::new(verifier),
            capabilities: Arc::default(),
            limiter: Arc::new(limiter),
            subject_limiter: Arc::new(RateLimiter::from_valid(RateLimitConfig::subject_default())),
            tenant_concurrency: Arc::new(TenantConcurrency::new(
                HttpLimits::default().max_in_flight_per_tenant,
            )),
            ready_cache: Arc::new(Mutex::new(None)),
            ready_refresh: Arc::new(tokio::sync::Mutex::new(())),
            serving_gate: None,
        }
    }

    /// Install the publication capabilities at startup, before cloning the state for the routers.
    #[must_use]
    pub fn with_capabilities(
        mut self,
        capabilities: Vec<sagat_application::capabilities::AdvertisedCapability>,
    ) -> Self {
        self.capabilities = capabilities.into();
        self
    }

    /// Makes the state obey the gate of the process's registry membership: a closed gate refuses every call but
    /// `GET /v1/health` with `503 UNAVAILABLE` and `details.reason = BINARY_CAPABILITY_MISSING`.
    #[must_use]
    pub fn with_serving_gate(
        mut self,
        gate: Arc<sagat_application::instances::ServingGate>,
    ) -> Self {
        self.serving_gate = Some(gate);
        self
    }

    /// Replaces the per-subject budget (the default is [`RateLimitConfig::subject_default`]).
    ///
    /// # Errors
    /// [`RateLimitConfigError`] when the budget is not usable (NaN, infinite or too small).
    pub fn with_subject_rate_limit(
        mut self,
        rate_limit: RateLimitConfig,
    ) -> Result<Self, RateLimitConfigError> {
        self.subject_limiter = Arc::new(RateLimiter::new(rate_limit)?);
        Ok(self)
    }
}

impl<S, C> Clone for AppState<S, C> {
    fn clone(&self) -> Self {
        Self {
            identity: Arc::clone(&self.identity),
            verifier: Arc::clone(&self.verifier),
            capabilities: Arc::clone(&self.capabilities),
            limiter: Arc::clone(&self.limiter),
            subject_limiter: Arc::clone(&self.subject_limiter),
            tenant_concurrency: Arc::clone(&self.tenant_concurrency),
            ready_cache: Arc::clone(&self.ready_cache),
            ready_refresh: Arc::clone(&self.ready_refresh),
            serving_gate: self.serving_gate.clone(),
        }
    }
}

/// Protective limits applied to every request.
#[derive(Debug, Clone, Copy)]
pub struct HttpLimits {
    /// Largest accepted request body.
    pub max_body_bytes: usize,
    /// Longest a request may take before it is answered `408`.
    pub request_timeout: Duration,
    /// Requests served at the same time; beyond it requests are refused at once with a retryable
    /// `503` instead of queueing. Probes are exempt.
    pub max_in_flight: usize,
    /// Requests of ONE tenant served at the same time; beyond it that tenant's requests are
    /// refused at once with a retryable `429`, so a tenant whose clients hold requests open (a slow
    /// or stalled upload) cannot occupy every slot of `max_in_flight`.
    pub max_in_flight_per_tenant: usize,
    /// Longest the server waits for the next piece of a request body before it gives up with `408`.
    /// Bounds the slot a client holds by announcing a body and not sending it.
    pub body_idle_timeout: Duration,
}

impl HttpLimits {
    /// The per-tenant concurrency to use with a given global cap: a quarter of it, at least one.
    #[must_use]
    pub fn default_per_tenant(max_in_flight: usize) -> usize {
        (max_in_flight / 4).max(1)
    }
}

impl Default for HttpLimits {
    fn default() -> Self {
        let max_in_flight = 512;
        Self {
            max_body_bytes: 64 * 1024,
            request_timeout: Duration::from_secs(15),
            max_in_flight,
            max_in_flight_per_tenant: Self::default_per_tenant(max_in_flight),
            body_idle_timeout: Duration::from_secs(5),
        }
    }
}

/// Builds the API router (all routes live under `/v1`).
pub fn router<S, C>(mut state: AppState<S, C>, limits: HttpLimits) -> Router
where
    S: IdentityStore + 'static,
    C: Clock + 'static,
{
    use routes::{health, identity};

    // One place configures every limit: the per-tenant cap comes from `limits`, like the global one.
    state.tenant_concurrency = Arc::new(TenantConcurrency::new(limits.max_in_flight_per_tenant));

    // Everything except the probes competes for the in-flight budget; probes must keep answering
    // while the API is saturated or the orchestrator would restart a healthy but busy pod.
    let slots = Arc::new(tokio::sync::Semaphore::new(limits.max_in_flight.max(1)));
    let api = Router::new()
        .route("/auth/context", get(identity::auth_context))
        .route("/version", get(identity::platform_version::<S, C>))
        .route(
            "/workspaces",
            get(identity::list_workspaces::<S, C>).post(identity::create_workspace::<S, C>),
        )
        .route(
            "/workspaces/{workspace_id}",
            get(identity::get_workspace::<S, C>),
        )
        .route(
            "/workspaces/{workspace_id}/namespaces",
            axum::routing::post(identity::create_namespace::<S, C>),
        )
        .route("/namespaces", get(identity::list_namespaces::<S, C>))
        .route_layer(axum::middleware::from_fn_with_state(
            slots,
            limits::shed_excess,
        ));
    let v1 = Router::new()
        .route("/health", get(health::health))
        .route("/ready", get(health::ready::<S, C>))
        .merge(api)
        .route_layer(axum::middleware::from_fn_with_state(
            state.serving_gate.clone(),
            limits::require_serving,
        ))
        .route_layer(from_fn(context::record_route));

    protect(Router::new().nest("/v1", v1).with_state(state), limits)
}

/// Largest body of the definition and run routes: a workflow document (1 MiB) plus a little room
/// for the envelope. Every other route keeps [`HttpLimits::max_body_bytes`].
pub const EXEC_MAX_BODY_BYTES: usize = 1024 * 1024 + 4096;

/// Builds the API router with the definition and run routes next to the identity ones.
pub fn router_with_execution<S, C, P, X, E>(
    state: ExecState<S, C, P, X, E>,
    limits: HttpLimits,
) -> Router
where
    S: IdentityStore + 'static,
    C: Clock + 'static,
    ExecState<S, C, P, X, E>: Exec,
{
    compose(state, limits, |_, _, _| Router::new())
}

/// Builds the API router with the governance routes (quotas) next to the definition, run and
/// identity ones. The governance routes share the in-flight budget and the protective layers.
pub fn router_with_governance<S, C, P, X, E, G>(
    state: ExecState<S, C, P, X, E>,
    mut governance: GovState<S, C, G>,
    limits: HttpLimits,
) -> Router
where
    S: IdentityStore + 'static,
    C: Clock + 'static,
    G: sagat_application::reveal_grants::RevealGrantStore
        + sagat_application::quotas::QuotaStore
        + sagat_application::api_admission::ApiAdmissionStore
        + sagat_application::bindings::BindingStore
        + sagat_application::secrets::SecretStore
        + sagat_application::managed_secrets::ManagedSecretStore
        + sagat_application::database::ConnectionStore
        + sagat_application::egress::EgressStore
        + sagat_application::events::EventStore
        + sagat_application::outbound::OutboundStore
        + sagat_application::connectors::ConnectorStore
        + sagat_application::scripts::ScriptStore
        + sagat_application::scripts::RunnerStore
        + sagat_application::operations::AlertReader
        + sagat_application::operations::WorkerAdmin
        + sagat_application::operations::AuditStore
        + 'static,
    ExecState<S, C, P, X, E>: Exec,
{
    compose(state, limits, move |slots, limits, core| {
        governance.core = core;
        governance_routes(governance, slots, limits)
    })
}

/// Builds the complete control-plane router, including durable workflow approval decisions.
#[allow(clippy::too_many_arguments)]
pub fn router_with_governance_and_approvals<S, C, P, X, E, G, A, O, V>(
    state: ExecState<S, C, P, X, E>,
    mut governance: GovState<S, C, G>,
    approval_admission: sagat_application::api_admission::ApiAdmissionService<P, C>,
    approvals: A,
    operation_admission: sagat_application::api_admission::ApiAdmissionService<P, C>,
    operations: O,
    operation_evaluator: V,
    approval_clock: C,
    limits: HttpLimits,
) -> Router
where
    S: IdentityStore + 'static,
    C: Clock + Clone + 'static,
    P: sagat_application::api_admission::ApiAdmissionStore
        + sagat_application::chain_progress::ChainCommandStore
        + 'static,
    <P as sagat_application::runs::RunStore>::Tx: sagat_application::chain_progress::ChainRunTx,
    A: sagat_application::approval_progress::ApprovalProgressStore + 'static,
    O: sagat_application::declared_operations::DeclaredOperationStore + 'static,
    V: sagat_application::declared_operations::DeclaredOperationEvaluator + 'static,
    G: sagat_application::reveal_grants::RevealGrantStore
        + sagat_application::quotas::QuotaStore
        + sagat_application::api_admission::ApiAdmissionStore
        + sagat_application::bindings::BindingStore
        + sagat_application::secrets::SecretStore
        + sagat_application::managed_secrets::ManagedSecretStore
        + sagat_application::database::ConnectionStore
        + sagat_application::egress::EgressStore
        + sagat_application::events::EventStore
        + sagat_application::outbound::OutboundStore
        + sagat_application::connectors::ConnectorStore
        + sagat_application::scripts::ScriptStore
        + sagat_application::scripts::RunnerStore
        + sagat_application::operations::AlertReader
        + sagat_application::operations::WorkerAdmin
        + sagat_application::operations::AuditStore
        + 'static,
    ExecState<S, C, P, X, E>: Exec,
    <ExecState<S, C, P, X, E> as Exec>::Store: sagat_application::chain_progress::ChainCommandStore,
    <<ExecState<S, C, P, X, E> as Exec>::Store as sagat_application::runs::RunStore>::Tx:
        sagat_application::chain_progress::ChainRunTx,
{
    let chain_state = state.clone();
    compose(state, limits, move |slots, limits, core| {
        governance.core = core.clone();
        let approval_state = ApprovalApiState::new(
            core.clone(),
            approval_admission,
            approvals,
            approval_clock.clone(),
        );
        let operation_state = DeclaredOperationApiState::new(
            core,
            operation_admission,
            operations,
            operation_evaluator,
            approval_clock,
        );
        governance_routes(governance, slots, limits)
            .merge(
                routes::primitives::routes(approval_state, limits.max_body_bytes).route_layer(
                    axum::middleware::from_fn_with_state(Arc::clone(slots), limits::shed_excess),
                ),
            )
            .merge(
                routes::declared_operations::routes(operation_state, limits.max_body_bytes)
                    .route_layer(axum::middleware::from_fn_with_state(
                        Arc::clone(slots),
                        limits::shed_excess,
                    )),
            )
            .merge(
                routes::chains::routes(chain_state, limits.max_body_bytes).route_layer(
                    axum::middleware::from_fn_with_state(Arc::clone(slots), limits::shed_excess),
                ),
            )
    })
}

fn governance_routes<S, C, G, T>(
    state: GovState<S, C, G>,
    slots: &Arc<tokio::sync::Semaphore>,
    limits: &HttpLimits,
) -> Router<T>
where
    T: Clone + Send + Sync + 'static,
    S: IdentityStore + 'static,
    C: Clock + 'static,
    G: sagat_application::reveal_grants::RevealGrantStore
        + sagat_application::quotas::QuotaStore
        + sagat_application::api_admission::ApiAdmissionStore
        + sagat_application::bindings::BindingStore
        + sagat_application::secrets::SecretStore
        + sagat_application::managed_secrets::ManagedSecretStore
        + sagat_application::database::ConnectionStore
        + sagat_application::egress::EgressStore
        + sagat_application::events::EventStore
        + sagat_application::outbound::OutboundStore
        + sagat_application::connectors::ConnectorStore
        + sagat_application::scripts::ScriptStore
        + sagat_application::scripts::RunnerStore
        + sagat_application::operations::AlertReader
        + sagat_application::operations::WorkerAdmin
        + sagat_application::operations::AuditStore
        + 'static,
{
    use routes::governance as gov;
    use routes::operations as ops;
    type B<S, C, G> = GovState<S, C, G>;

    let serves_secrets = state.secrets().is_some();
    let serves_events = state.events().is_some();
    let serves_schedules = state.schedules().is_some();
    let serves_batches = state.batches().is_some();
    let serves_outbound = state.outbound().is_some();
    let serves_connectors = state.connectors().is_some();
    let serves_scripts = state.scripts().is_some();
    let mut router = Router::new()
        .route("/quotas", get(gov::list_tenant_quotas::<B<S, C, G>>))
        .route(
            "/quotas/{resource}",
            axum::routing::put(gov::set_tenant_quota::<B<S, C, G>>)
                .delete(gov::clear_tenant_quota::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/quotas",
            get(gov::list_namespace_quotas::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/quotas/{resource}",
            axum::routing::put(gov::set_namespace_quota::<B<S, C, G>>)
                .delete(gov::clear_namespace_quota::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/activity-quotas",
            get(gov::list_activity_quotas::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/activity-quotas/{activity}",
            axum::routing::put(gov::set_activity_quota::<B<S, C, G>>)
                .delete(gov::clear_activity_quota::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/worker-bindings",
            get(gov::list_bindings::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/worker-bindings/{subject}",
            axum::routing::put(gov::bind_worker::<B<S, C, G>>)
                .delete(gov::unbind_worker::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/alerts",
            get(ops::list_alerts::<B<S, C, G>>),
        )
        .route("/audit", get(ops::list_audit::<B<S, C, G>>))
        .route(
            "/namespaces/{namespace_id}/workers",
            get(ops::list_workers::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/workers/{subject}/drain",
            axum::routing::post(ops::drain_worker::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/workers/{subject}/undrain",
            axum::routing::post(ops::undrain_worker::<B<S, C, G>>),
        )
        .route(
            "/namespaces/{namespace_id}/egress-policy",
            get(gov::get_egress_policy::<B<S, C, G>>)
                .put(gov::set_egress_policy::<B<S, C, G>>)
                .delete(gov::reset_egress_policy::<B<S, C, G>>),
        );
    // Without a key ring there is nothing to seal with: the secret routes do not exist.
    if state.connections().is_some() {
        router = router
            .route(
                "/namespaces/{namespace_id}/database-drivers",
                get(routes::database::drivers::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/connections",
                get(routes::database::list::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/connections/{name}",
                get(routes::database::get::<B<S, C, G>>)
                    .put(routes::database::put::<B<S, C, G>>)
                    .delete(routes::database::delete::<B<S, C, G>>),
            );
    }
    if serves_secrets {
        router = router
            .route(
                "/namespaces/{namespace_id}/secrets",
                get(gov::list_secrets::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/secrets/{name}",
                axum::routing::put(gov::put_secret::<B<S, C, G>>)
                    .delete(gov::delete_secret::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/secrets/{name}/access",
                get(gov::list_secret_access::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/secrets/{name}/pools",
                get(gov::list_secret_pools::<B<S, C, G>>).put(gov::set_secret_pools::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/secrets/{name}/access/{subject}",
                axum::routing::put(gov::grant_secret_access::<B<S, C, G>>)
                    .delete(gov::revoke_secret_access::<B<S, C, G>>),
            );
    }
    if serves_secrets {
        router = router
            .route(
                "/namespaces/{namespace_id}/secrets/{name}/migrate",
                axum::routing::post(gov::migrate_secret::<B<S, C, G>>),
            )
            .route(
                "/namespaces/{namespace_id}/secret-operations/{request_id}/reconcile",
                axum::routing::post(gov::reconcile_secret::<B<S, C, G>>),
            );
    }
    let mut router = router.layer(RequestBodyLimitLayer::new(limits.max_body_bytes));
    // The event service is deployment-gated with the key ring required by its HMAC profiles.
    if serves_events {
        use routes::events as ev;
        router = router.merge(
            Router::new()
                .route(
                    "/namespaces/{namespace_id}/event-endpoints",
                    get(ev::list_endpoints::<B<S, C, G>>).post(ev::create_endpoint::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/event-endpoints/{endpoint_id}",
                    get(ev::get_endpoint::<B<S, C, G>>)
                        .put(ev::update_endpoint::<B<S, C, G>>)
                        .delete(ev::delete_endpoint::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/events/{source}/{event_id}",
                    get(ev::get_event::<B<S, C, G>>),
                )
                .route(
                    "/events",
                    axum::routing::post(ev::publish_event::<B<S, C, G>>),
                )
                .route(
                    "/webhooks/{endpoint_id}",
                    axum::routing::post(ev::receive_webhook::<B<S, C, G>>),
                )
                .layer(RequestBodyLimitLayer::new(ev::EVENT_MAX_BODY_BYTES)),
        );
    }
    // Schedules are deployment-gated: without the service the routes are not there at all.
    if serves_schedules {
        use routes::schedules as sc;
        router = router.merge(
            Router::new()
                .route(
                    "/namespaces/{namespace_id}/schedules",
                    get(sc::list_schedules::<B<S, C, G>>).post(sc::create_schedule::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}",
                    get(sc::get_schedule::<B<S, C, G>>)
                        .put(sc::update_schedule::<B<S, C, G>>)
                        .delete(sc::delete_schedule::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/pause",
                    axum::routing::post(sc::pause_schedule::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/resume",
                    axum::routing::post(sc::resume_schedule::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/actions",
                    get(sc::list_schedule_actions::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/trigger",
                    axum::routing::post(sc::trigger_schedule::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/backfills",
                    get(sc::list_schedule_backfills::<B<S, C, G>>)
                        .post(sc::create_schedule_backfill::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/backfills/{backfill_id}/cancel",
                    axum::routing::post(sc::cancel_schedule_backfill::<B<S, C, G>>),
                )
                .layer(RequestBodyLimitLayer::new(sc::SCHEDULE_MAX_BODY_BYTES)),
        );
    }
    // The input of a schedule is disclosed only where the service for it is wired (feature 018).
    if serves_schedules && state.schedule_input_disclosures().is_some() {
        router = router.merge(
            Router::new()
                .route(
                    "/namespaces/{namespace_id}/schedules/{schedule_id}/input-disclosures",
                    axum::routing::post(routes::schedules::disclose_schedule_input::<B<S, C, G>>),
                )
                .layer(RequestBodyLimitLayer::new(
                    routes::payload_disclosure::DISCLOSURE_MAX_BODY_BYTES,
                ))
                .route_layer(axum::middleware::from_fn(
                    routes::payload_disclosure::no_store,
                )),
        );
    }
    // Batch operations are deployment-gated: without the service the routes are not there at all.
    if serves_batches {
        use routes::batch as ba;
        router = router.merge(
            Router::new()
                .route(
                    "/namespaces/{namespace_id}/batch-operations/preview",
                    axum::routing::post(ba::preview_batch::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/batch-operations",
                    get(ba::list_batches::<B<S, C, G>>).post(ba::create_batch::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/batch-operations/{batch_id}",
                    get(ba::get_batch::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/batch-operations/{batch_id}/cancel",
                    axum::routing::post(ba::cancel_batch::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/batch-operations/{batch_id}/items",
                    get(ba::list_batch_items::<B<S, C, G>>),
                )
                .layer(RequestBodyLimitLayer::new(ba::BATCH_MAX_BODY_BYTES)),
        );
    }
    if serves_outbound {
        use routes::outbound as ob;
        router = router.merge(
            Router::new()
                .route(
                    "/namespaces/{namespace_id}/webhook-subscriptions",
                    get(ob::list_subscriptions::<B<S, C, G>>)
                        .post(ob::create_subscription::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/webhook-subscriptions/{subscription_id}",
                    get(ob::get_subscription::<B<S, C, G>>)
                        .put(ob::update_subscription::<B<S, C, G>>)
                        .delete(ob::delete_subscription::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/webhook-subscriptions/{subscription_id}/deliveries",
                    get(ob::list_deliveries::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/webhook-subscriptions/{subscription_id}/deliveries/{delivery_id}",
                    get(ob::get_delivery::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/webhook-subscriptions/{subscription_id}/deliveries/{delivery_id}/redrive",
                    axum::routing::post(ob::redrive_delivery::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/webhook-subscriptions/{subscription_id}/redrive",
                    axum::routing::post(ob::redrive_dead::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/broker-subscriptions",
                    get(ob::list_broker_subscriptions::<B<S, C, G>>)
                        .post(ob::create_broker_subscription::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/broker-subscriptions/{subscription_id}",
                    get(ob::get_broker_subscription::<B<S, C, G>>)
                        .put(ob::update_broker_subscription::<B<S, C, G>>)
                        .delete(ob::delete_broker_subscription::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/broker-subscriptions/{subscription_id}/deliveries",
                    get(ob::list_broker_deliveries::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/broker-subscriptions/{subscription_id}/deliveries/{delivery_id}",
                    get(ob::get_broker_delivery::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/broker-subscriptions/{subscription_id}/deliveries/{delivery_id}/redrive",
                    axum::routing::post(ob::redrive_broker_delivery::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/broker-subscriptions/{subscription_id}/redrive",
                    axum::routing::post(ob::redrive_broker_dead::<B<S, C, G>>),
                )
                .layer(RequestBodyLimitLayer::new(limits.max_body_bytes)),
        );
    }
    if serves_connectors {
        use routes::connectors as cn;
        router = router.merge(
            Router::new()
                .route(
                    "/namespaces/{namespace_id}/connectors",
                    get(cn::list_connectors::<B<S, C, G>>)
                        .post(cn::create_connector::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/connectors/{connector_id}",
                    get(cn::get_connector::<B<S, C, G>>)
                        .put(cn::update_connector::<B<S, C, G>>)
                        .delete(cn::delete_connector::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/connectors/{connector_id}/dead-letters",
                    get(cn::list_dead_letters::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/connectors/{connector_id}/dead-letters/{dead_letter_id}",
                    get(cn::get_dead_letter::<B<S, C, G>>)
                        .delete(cn::discard_dead_letter::<B<S, C, G>>),
                )
                .route(
                    "/namespaces/{namespace_id}/connectors/{connector_id}/dead-letters/{dead_letter_id}/redrive",
                    axum::routing::post(cn::redrive_dead_letter::<B<S, C, G>>),
                )
                .layer(RequestBodyLimitLayer::new(limits.max_body_bytes)),
        );
    }
    // Without a signing key an artifact cannot be trusted: the script routes do not exist.
    if serves_scripts {
        use axum::routing::{get as get_, post};
        use routes::runner as rn;
        use routes::scripts as sc;
        router = router
            .merge(
                Router::new()
                    .route(
                        "/namespaces/{namespace_id}/scripts",
                        get_(sc::list_scripts::<B<S, C, G>>).post(sc::create_script::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/scripts/{script_id}",
                        get_(sc::get_script::<B<S, C, G>>)
                            .patch(sc::update_script::<B<S, C, G>>)
                            .delete(sc::delete_script::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/scripts/{script_id}/versions",
                        get_(sc::list_versions::<B<S, C, G>>)
                            .post(sc::publish_version::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/scripts/{script_id}/versions/{number}",
                        get_(sc::get_version::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/scripts/{script_id}/test-runs",
                        get_(sc::list_test_runs::<B<S, C, G>>)
                            .post(sc::create_test_run::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/scripts/{script_id}/test-runs/{run_id}",
                        get_(sc::get_test_run::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/script-executions",
                        get_(sc::list_executions::<B<S, C, G>>),
                    )
                    .route(
                        "/namespaces/{namespace_id}/script-executions/{execution_id}",
                        get_(sc::get_execution::<B<S, C, G>>),
                    )
                    .route(
                        "/script-artifacts/{digest}",
                        get_(sc::get_artifact::<B<S, C, G>>),
                    )
                    .layer(RequestBodyLimitLayer::new(sc::SCRIPT_MAX_BODY_BYTES)),
            )
            .merge(
                Router::new()
                    .route(
                        "/script-runner/builds/claim",
                        post(rn::claim_build::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/builds/{job_id}/heartbeat",
                        post(rn::heartbeat_build::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/builds/{job_id}/complete",
                        post(rn::complete_build::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/test-runs/claim",
                        post(rn::claim_test::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/test-runs/{run_id}/heartbeat",
                        post(rn::heartbeat_test::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/test-runs/{run_id}/complete",
                        post(rn::complete_test::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/artifacts/{digest}",
                        get_(rn::get_artifact::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/signing-key",
                        get_(rn::signing_key::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/namespaces/{namespace_id}/egress-policy",
                        get_(rn::egress_policy::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/namespaces/{namespace_id}/pending-activities",
                        get_(rn::pending_activities::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/executions",
                        post(rn::record_execution::<B<S, C, G>>),
                    )
                    .route(
                        "/script-runner/incidents",
                        post(rn::record_incident::<B<S, C, G>>),
                    )
                    .layer(RequestBodyLimitLayer::new(rn::RUNNER_MAX_BODY_BYTES))
                    // The `Json` extractor limits a body to 2 MiB by itself, which is under what an
                    // artifact of 2 MiB takes once it is encoded.
                    .layer(axum::extract::DefaultBodyLimit::max(
                        rn::RUNNER_MAX_BODY_BYTES,
                    )),
            );
    }
    router
        .merge(
            reveal_grants::routes::<B<S, C, G>, B<S, C, G>>(state.clone())
                .layer(RequestBodyLimitLayer::new(limits.max_body_bytes)),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            Arc::clone(slots),
            limits::shed_excess,
        ))
        .with_state(state)
}

fn compose<S, C, P, X, E>(
    mut state: ExecState<S, C, P, X, E>,
    limits: HttpLimits,
    extra: impl FnOnce(
        &Arc<tokio::sync::Semaphore>,
        &HttpLimits,
        AppState<S, C>,
    ) -> Router<AppState<S, C>>,
) -> Router
where
    S: IdentityStore + 'static,
    C: Clock + 'static,
    ExecState<S, C, P, X, E>: Exec,
{
    use routes::execution as ex;
    use routes::resets;
    use routes::{health, identity};

    // One place configures every limit: the per-tenant cap comes from `limits`, like the global one.
    state.core.tenant_concurrency =
        Arc::new(TenantConcurrency::new(limits.max_in_flight_per_tenant));
    let core = state.core.clone();
    type B<S, C, P, X, E> = ExecState<S, C, P, X, E>;

    let slots = Arc::new(tokio::sync::Semaphore::new(limits.max_in_flight.max(1)));
    let shed = || axum::middleware::from_fn_with_state(Arc::clone(&slots), limits::shed_excess);
    // a process whose binary lacks a capability the platform requires serves nothing but its liveness (FR-018-052)
    let serving =
        || axum::middleware::from_fn_with_state(core.serving_gate.clone(), limits::require_serving);

    // Large streaming uploads have their own size/time budget. Ordinary JSON routes retain
    // their existing protection; no caller can smuggle a larger run request through this path.
    let uploads = if let Some(blobs) = state.runs().input_blobs() {
        let upload_limits = HttpLimits {
            max_body_bytes: usize::try_from(blobs.limits().max_bytes).unwrap_or(usize::MAX),
            request_timeout: state.blob_transfers().limits.timeout,
            ..limits
        };
        protect(
            Router::new()
                .route(
                    "/v1/run-input-blobs",
                    axum::routing::post(blobs::upload::<B<S, C, P, X, E>>),
                )
                .route_layer(shed())
                .route_layer(serving())
                .route_layer(from_fn(context::record_route))
                .with_state(state.clone()),
            upload_limits,
        )
    } else {
        Router::new()
    };

    let database_executions = Router::new()
        .route(
            "/namespaces/{namespace_id}/database-executions",
            axum::routing::post(routes::database_executions::create::<B<S, C, P, X, E>>),
        )
        .route(
            "/namespaces/{namespace_id}/connections/{name}/probe",
            axum::routing::post(routes::database_executions::probe::<B<S, C, P, X, E>>)
                .get(routes::database_executions::latest_probe::<B<S, C, P, X, E>>),
        )
        .layer(RequestBodyLimitLayer::new(2 * 1024 * 1024))
        .route_layer(shed())
        .route_layer(from_fn(routes::database_results::no_store))
        .with_state(state.clone());

    let database_results = if state.database_results().is_some() {
        Router::new()
            .route(
                "/namespaces/{namespace_id}/runs/{run_id}/database-results/{node_id}",
                get(routes::database_results::read::<B<S, C, P, X, E>>),
            )
            .layer(RequestBodyLimitLayer::new(0))
            .route_layer(shed())
            .route_layer(from_fn(routes::database_results::no_store))
            .with_state(state.clone())
    } else {
        Router::new()
    };

    let payload_disclosures = if state.payload_disclosures().is_some() {
        Router::new()
            .route(
                "/runs/{run_id}/payload-disclosures",
                axum::routing::post(
                    routes::payload_disclosure::disclose_payload::<B<S, C, P, X, E>>,
                ),
            )
            .layer(RequestBodyLimitLayer::new(
                routes::payload_disclosure::DISCLOSURE_MAX_BODY_BYTES,
            ))
            .route_layer(shed())
            .route_layer(from_fn(routes::payload_disclosure::no_store))
            .with_state(state.clone())
    } else {
        Router::new()
    };

    let payload_inspections = if state.payload_inspections().is_some() {
        Router::new()
            .route(
                "/runs/{run_id}/payload-inspections",
                axum::routing::post(
                    routes::payload_inspection::inspect_payload::<B<S, C, P, X, E>>,
                ),
            )
            .layer(RequestBodyLimitLayer::new(1024))
            .route_layer(shed())
            .with_state(state.clone())
    } else {
        Router::new()
    };

    let identity_routes = Router::new()
        .route("/auth/context", get(identity::auth_context))
        .route("/version", get(identity::platform_version::<S, C>))
        .route(
            "/workspaces",
            get(identity::list_workspaces::<S, C>).post(identity::create_workspace::<S, C>),
        )
        .route(
            "/workspaces/{workspace_id}",
            get(identity::get_workspace::<S, C>),
        )
        .route(
            "/workspaces/{workspace_id}/namespaces",
            axum::routing::post(identity::create_namespace::<S, C>),
        )
        .route("/namespaces", get(identity::list_namespaces::<S, C>))
        .layer(RequestBodyLimitLayer::new(limits.max_body_bytes))
        .route_layer(shed())
        .with_state(core.clone());

    // Approvals, the active version and promotion are served when the instance has the service.
    let versioning_routes = if state.publishing().is_some() {
        use axum::routing::{post, put};
        use routes::versioning as ver;
        Router::new()
            .route(
                "/namespaces/{namespace_id}/publication-policy",
                get(ver::get_policy::<B<S, C, P, X, E>>).put(ver::set_policy::<B<S, C, P, X, E>>),
            )
            .route(
                "/workflows/{workflow_id}/publication-requests",
                get(ver::list_requests::<B<S, C, P, X, E>>)
                    .post(ver::open_request::<B<S, C, P, X, E>>),
            )
            .route(
                "/publication-requests/{request_id}",
                get(ver::get_request::<B<S, C, P, X, E>>),
            )
            .route(
                "/publication-requests/{request_id}/approve",
                post(ver::approve_request::<B<S, C, P, X, E>>),
            )
            .route(
                "/publication-requests/{request_id}/reject",
                post(ver::reject_request::<B<S, C, P, X, E>>),
            )
            .route(
                "/publication-requests/{request_id}/withdraw",
                post(ver::withdraw_request::<B<S, C, P, X, E>>),
            )
            .route(
                "/publication-requests/{request_id}/publish",
                post(ver::publish_request::<B<S, C, P, X, E>>),
            )
            .route(
                "/workflows/{workflow_id}/activations",
                get(ver::list_activations::<B<S, C, P, X, E>>),
            )
            .route(
                "/workflows/{workflow_id}/active-version",
                put(ver::activate_version::<B<S, C, P, X, E>>),
            )
            .route(
                "/workflows/{workflow_id}/versions/{number}/promote",
                post(ver::promote_version::<B<S, C, P, X, E>>),
            )
    } else {
        Router::new()
    };

    let exec_routes = Router::new()
        .merge(versioning_routes)
        .route(
            "/namespaces/{namespace_id}",
            get(get_namespace_admitted::<S, C, P, X, E>),
        )
        .route(
            "/workflows",
            get(ex::list_workflows::<B<S, C, P, X, E>>)
                .post(ex::create_workflow::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}",
            get(ex::get_workflow::<B<S, C, P, X, E>>).put(ex::update_draft::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}/publish",
            axum::routing::post(ex::publish_workflow::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}/validate",
            axum::routing::post(ex::validate_workflow::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}/diff",
            get(ex::diff_workflow::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}/versions",
            get(ex::list_versions::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}/versions/{number}",
            get(ex::get_version::<B<S, C, P, X, E>>),
        )
        .route(
            "/workflows/{workflow_id}/versions/{number}/compensation-plans",
            get(ex::get_compensation_plans::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs",
            get(ex::list_runs::<B<S, C, P, X, E>>).post(ex::start_run::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/signal-with-start",
            axum::routing::post(ex::signal_with_start::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/update-with-start",
            axum::routing::post(ex::update_with_start::<B<S, C, P, X, E>>),
        )
        .route("/runs/{run_id}", get(ex::get_run::<B<S, C, P, X, E>>))
        .route(
            "/namespaces/{namespace_id}/business-ids/{business_id}",
            get(ex::get_business_binding::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/events",
            get(ex::run_journal::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/telemetry",
            get(ex::run_telemetry::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/attempts",
            get(ex::run_attempts::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/graph",
            get(ex::run_graph::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/graph/changes",
            get(ex::run_graph_changes::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/stream",
            get(ex::run_stream::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/operations",
            axum::routing::post(ex::operate_run::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/signals/{signal_name}",
            axum::routing::post(ex::signal_run::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/reset-points",
            get(resets::list_reset_points::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/reset-previews",
            axum::routing::post(resets::preview_reset::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/resets",
            get(resets::list_run_resets::<B<S, C, P, X, E>>)
                .post(resets::reset_run::<B<S, C, P, X, E>>),
        )
        .route(
            "/runs/{run_id}/resets/{reset_id}",
            get(resets::get_run_reset::<B<S, C, P, X, E>>),
        )
        .layer(RequestBodyLimitLayer::new(EXEC_MAX_BODY_BYTES))
        .route_layer(shed())
        .with_state(state);

    let extra_routes = extra(&slots, &limits, core.clone());
    let v1 = Router::new()
        .route("/health", get(health::health))
        .route("/ready", get(health::ready::<S, C>))
        .merge(identity_routes)
        .merge(payload_inspections)
        .merge(payload_disclosures)
        .merge(database_results)
        .merge(database_executions)
        .merge(exec_routes)
        .merge(extra_routes)
        .route_layer(serving())
        .route_layer(from_fn(context::record_route))
        .with_state(core);

    // The outer limit must admit the largest route; each route then enforces its own.
    let outer = HttpLimits {
        max_body_bytes: limits
            .max_body_bytes
            .max(EXEC_MAX_BODY_BYTES)
            .max(routes::runner::RUNNER_MAX_BODY_BYTES),
        ..limits
    };
    // Keep the protected fallback explicit: merging the upload router's default fallback must
    // not replace the error envelope, correlation headers and telemetry of unmatched routes.
    protect(
        Router::new()
            .nest("/v1", v1)
            .fallback(|| async { axum::http::StatusCode::NOT_FOUND }),
        outer,
    )
    .merge(uploads)
}

async fn get_namespace_admitted<S, C, P, X, E>(
    caller: extract::Caller,
    axum::extract::State(state): axum::extract::State<ExecState<S, C, P, X, E>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::Json<dto::NamespaceBody>, error::ApiError>
where
    S: IdentityStore + 'static,
    C: Clock + 'static,
    ExecState<S, C, P, X, E>: Exec,
{
    use sagat_application::api_admission::{ApiOperation, ApiTarget};
    use sagat_domain::identity::NamespaceId;

    let id = id
        .parse::<NamespaceId>()
        .map_err(|_| error::ApiError::not_found())?;
    admission::admit(
        &state,
        &caller,
        ApiOperation::NamespaceRead,
        ApiTarget::Namespace(id),
    )
    .await?;
    let namespace = state
        .core
        .identity
        .get_namespace(&caller.session.principal, id, &caller.ctx)
        .await?;
    Ok(axum::Json(dto::NamespaceBody::from(&namespace)))
}

/// Wraps a router with the protections every endpoint must have: panic containment, a request
/// timeout, a body-idle timeout, a body-size limit, and the request context that completes the
/// error envelope.
///
/// Layers added later run first, so the request context is outermost and also completes the error
/// envelope of timeouts, oversized bodies and panics produced below it.
pub fn protect(router: Router, limits: HttpLimits) -> Router {
    router
        .layer(CatchPanicLayer::new())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            limits.request_timeout,
        ))
        .layer(RequestBodyLimitLayer::new(limits.max_body_bytes))
        // A client that announces a body and then stalls (or trickles it) holds an in-flight slot
        // until the request timeout; this ends it after `body_idle_timeout` without a frame.
        .layer(RequestBodyTimeoutLayer::new(limits.body_idle_timeout))
        .layer(from_fn(context::request_context))
}
