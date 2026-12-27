//! Boots the real HTTP API (router, verifier, service, PostgreSQL store) on an ephemeral port,
//! wired to the fake OIDC provider. Tests talk to it with a plain HTTP client.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response};
use sagat_api_grpc::{BlobTransfer, GrpcConfig, WorkerGrpc, serve as serve_grpc, worker_service};
use sagat_api_http::{
    AppState, AuthConfig, ExecState, GovState, HttpJwksFetcher, HttpLimits, RateLimitConfig,
    ServerConfig, TokenVerifier, auth::install_crypto_provider,
    router_with_governance_and_approvals,
};
use sagat_application::bindings::BindingService;
use sagat_application::blobs::{BlobBackend, BlobLimits, BlobService};
use sagat_application::capabilities::{CapabilitySwitches, advertised_capabilities};
use sagat_application::clock::SystemClock;
use sagat_application::connectors::ConnectorService;
use sagat_application::definitions::{Applied, DefinitionService, Idempotency};
use sagat_application::egress::EgressService;
use sagat_application::entropy::SystemEntropy;
use sagat_application::error::StoreError;
use sagat_application::events::EventService;
use sagat_application::execution::{DefinitionCache, Engine};
use sagat_application::identity::{IdentityService, IdentityStore};
use sagat_application::outbound::OutboundService;
use sagat_application::payloads::PayloadInspectionService;
use sagat_application::quotas::QuotaService;
use sagat_application::runs::RunService;
use sagat_application::script_signing::Signer;
use sagat_application::scripts::{RunnerService, ScriptService};
use sagat_application::secrets::SecretService;
use sagat_application::worker::{WorkerService, WorkerSettings};
use sagat_domain::audit::AuditRecord;
use sagat_domain::identity::{
    Membership, Namespace, NamespaceId, Slug, Subject, Tenant, TenantId, Workspace, WorkspaceId,
};
use sagat_infra_blobstore::{BlobStoreConfig, PartSize, build_backend};
use sagat_infra_ir::{
    JsonDeclaredOperationEvaluator, JsonEvaluator, JsonIrCodec, JsonPayloadProjector,
};
use sagat_infra_postgres::PgBlobCatalog;
use sagat_infra_postgres::{
    PgApprovalProgressStore, PgDeclaredOperationStore, PgIdentityStore, PgPool, PgRunStore,
    PoolConfig, connect,
};
use serde_json::{Value, json};

use super::oidc::{AUDIENCE, ISSUER, TestIdp};
use super::{TestDb, migrated_db, provision};

pub struct TestApi {
    pub base: String,
    pub client: Client,
    pub idp: TestIdp,
    pub db: TestDb,
    pub store: PgIdentityStore,
    /// Provisioning handle that always runs as the database owner (the API may not be allowed to).
    pub owner_store: PgIdentityStore,
    pub execution_store: PgRunStore,
    /// The pool the API itself uses (`db.pool` is the tests' own administrative handle).
    pub api_pool: PgPool,
    /// The run store the API (and the gRPC worker service) use.
    pub executions: PgRunStore,
    /// `http://host:port` of the gRPC worker service.
    pub grpc_url: String,
    /// The withdrawals of undelivered leases of the worker API (feature 006): a test waits on them, never sleeps.
    pub worker_withdrawals: sagat_api_grpc::Withdrawals,
    /// The key ring the API seals secrets with and the worker service opens them with.
    pub keys: sagat_infra_secrets::SecretsConfig,
    pub blobs: Option<BlobService>,
    pub blob_backend: Option<Arc<dyn BlobBackend>>,
    /// The base64 material of key `k1`, so an engine started for this API can open its secrets.
    pub key_k1: String,
    /// The public half of the key that signs the artifacts this API builds.
    pub script_key: Vec<u8>,
    lookups: Arc<AtomicUsize>,
    pings: Arc<AtomicUsize>,
    /// Fully configured application for a second listener against the same durable stores.
    replica_app: axum::Router,
    /// The REST and gRPC servers, which have nothing to make them stop: they end with the API.
    servers: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for TestApi {
    /// A suite that boots platform after platform in one process (the SDK conformance suite) would otherwise
    /// keep every platform's servers, and the database pools they hold, until the process ends.
    fn drop(&mut self) {
        for server in &self.servers {
            server.abort();
        }
    }
}

/// The store the API uses, counting the authentication lookups (tenant by slug, membership) and the
/// readiness pings so tests can prove that a throttled request never reached the database and that
/// a flood of probes costs one ping. It can also make the ping slow.
#[derive(Clone)]
struct CountingStore {
    inner: PgIdentityStore,
    lookups: Arc<AtomicUsize>,
    pings: Arc<AtomicUsize>,
    ping_delay: Duration,
}

impl sagat_application::tenant_boundary::BoundaryAudit for CountingStore {
    async fn record_boundary_denial(
        &self,
        denial: &sagat_domain::audit::BoundaryDenial,
    ) -> Result<(), StoreError> {
        sagat_application::tenant_boundary::BoundaryAudit::record_boundary_denial(
            &self.inner,
            denial,
        )
        .await
    }
}

impl IdentityStore for CountingStore {
    async fn find_tenant_by_slug(&self, slug: &Slug) -> Result<Option<Tenant>, StoreError> {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        self.inner.find_tenant_by_slug(slug).await
    }

    async fn find_membership(
        &self,
        tenant: TenantId,
        subject: &Subject,
    ) -> Result<Option<Membership>, StoreError> {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        self.inner.find_membership(tenant, subject).await
    }

    async fn create_workspace(
        &self,
        workspace: &Workspace,
        audit: &AuditRecord,
    ) -> Result<(), StoreError> {
        self.inner.create_workspace(workspace, audit).await
    }

    async fn create_workspace_idempotent(
        &self,
        workspace: &Workspace,
        audit: &AuditRecord,
        idempotency: &Idempotency,
    ) -> Result<Applied<()>, StoreError> {
        self.inner
            .create_workspace_idempotent(workspace, audit, idempotency)
            .await
    }

    async fn get_workspace(
        &self,
        tenant: TenantId,
        id: WorkspaceId,
    ) -> Result<Option<Workspace>, StoreError> {
        self.inner.get_workspace(tenant, id).await
    }

    async fn list_workspaces(
        &self,
        tenant: TenantId,
        after: Option<WorkspaceId>,
        limit: u32,
    ) -> Result<Vec<Workspace>, StoreError> {
        self.inner.list_workspaces(tenant, after, limit).await
    }

    async fn create_namespace(
        &self,
        namespace: &Namespace,
        audit: &AuditRecord,
    ) -> Result<(), StoreError> {
        self.inner.create_namespace(namespace, audit).await
    }

    async fn create_namespace_idempotent(
        &self,
        namespace: &Namespace,
        audit: &AuditRecord,
        idempotency: &Idempotency,
    ) -> Result<Applied<()>, StoreError> {
        self.inner
            .create_namespace_idempotent(namespace, audit, idempotency)
            .await
    }

    async fn get_namespace(
        &self,
        tenant: TenantId,
        id: NamespaceId,
    ) -> Result<Option<Namespace>, StoreError> {
        self.inner.get_namespace(tenant, id).await
    }

    async fn list_namespaces(
        &self,
        tenant: TenantId,
        after: Option<NamespaceId>,
        limit: u32,
    ) -> Result<Vec<Namespace>, StoreError> {
        self.inner.list_namespaces(tenant, after, limit).await
    }

    async fn workspace_exists_outside(
        &self,
        tenant: TenantId,
        id: WorkspaceId,
    ) -> Result<bool, StoreError> {
        self.inner.workspace_exists_outside(tenant, id).await
    }

    async fn namespace_exists_outside(
        &self,
        tenant: TenantId,
        id: NamespaceId,
    ) -> Result<bool, StoreError> {
        self.inner.namespace_exists_outside(tenant, id).await
    }

    async fn record_denial(&self, audit: &AuditRecord) -> Result<(), StoreError> {
        self.inner.record_denial(audit).await
    }

    async fn record_permission_denial(&self, audit: &AuditRecord) -> Result<(), StoreError> {
        self.inner.record_permission_denial(audit).await
    }

    async fn ping(&self) -> Result<(), StoreError> {
        self.pings.fetch_add(1, Ordering::SeqCst);
        if !self.ping_delay.is_zero() {
            tokio::time::sleep(self.ping_delay).await;
        }
        self.inner.ping().await
    }
}

/// Settings tests may tighten before the API starts.
pub struct Options {
    pub redis_callbacks: bool,
    pub secret_provider: Option<Arc<dyn sagat_application::secret_provider::SecretProvider>>,
    pub http_tls: Option<sagat_api_http::HttpTlsConfig>,
    pub http_tls_ca: Option<Vec<u8>>,
    pub webhook_oidc_profiles: Vec<sagat_api_http::auth::WebhookOidcConfig>,
    pub auth: Box<dyn FnOnce(&mut AuthConfig)>,
    /// Install a fixture observer after routing is configured and before the listener starts.
    pub observe_http: Option<Box<dyn FnOnce(axum::Router) -> axum::Router>>,
    pub limits: HttpLimits,
    /// Server-side cap per statement for the API's database pool.
    pub statement_timeout: Duration,
    /// Connection-level limits of the HTTP server.
    pub server: ServerConfig,
    /// Connect the API as the least-privilege runtime role instead of the database owner.
    pub runtime_role: bool,
    /// Per-tenant request budget.
    pub rate_limit: RateLimitConfig,
    /// Per-subject request budget, charged before the database is queried. Generous by default
    /// because most tests make many calls as one subject; the tests about it set their own.
    pub subject_rate_limit: RateLimitConfig,
    /// Makes every readiness ping take at least this long (simulates a slow or hanging database).
    pub ping_delay: Duration,
    /// Lease and session timings of the worker protocol.
    pub worker: WorkerSettings,
    pub wake_registry: Option<Arc<sagat_application::worker::wake::WakeRegistry>>,
    pub wake_sink: Option<Arc<dyn sagat_application::worker::wake::WakeSink>>,
    pub blobs: Option<BlobLimits>,
    /// Storage shared with another process when a test starts an execution engine separately.
    /// Blob-enabled tests use the in-process memory backend unless they opt in here.
    pub blob_store: Option<BlobStoreConfig>,
    pub blob_backend: Option<Arc<dyn BlobBackend>>,
    pub blob_transfer: BlobTransfer,
    pub grpc: GrpcConfig,
    /// The most any script may be given.
    pub script_ceiling: sagat_domain::scripts::Policy,
    /// Limits and pace of the server-sent streams; the defaults when `None`.
    pub streams: Option<sagat_api_http::streams::StreamLimits>,
    /// Serve the Studio from this directory under `/studio/` (D143).
    pub studio: Option<sagat_api_http::studio::StudioConfig>,
    /// Let a reset deliver signals and Updates again (`SAGAT_RESET_REAPPLY_ENABLED`, feature 018). ON BY DEFAULT
    /// HERE, unlike in production (where it is off unless the operator sets it), so that the suites can exercise
    /// the reapply; the gate is what a test of the refusal turns off. That the production default is off is
    /// proved by `reapply::the_service_the_control_plane_builds_refuses_the_reapply_unless_the_operator_set_it`,
    /// which builds the service from the real configuration.
    pub reset_reapply: bool,
    /// Let a reset cancel an open source and wait for it (`SAGAT_RESET_CANCEL_SOURCE_ENABLED`, feature 018). ON BY
    /// DEFAULT HERE, unlike in production (where it is off unless the operator sets it), so that the suites can
    /// exercise it; the gate is what a test of the refusal turns off. That the production default is off is proved by
    /// `cancel_source::the_service_the_control_plane_builds_refuses_the_cancel_of_a_source_unless_the_operator_set_it`.
    pub reset_cancel_source: bool,
    /// The gate of the instance-capability registry (`FR-018-052`): while it is closed every call but `/v1/health` is
    /// `503 BINARY_CAPABILITY_MISSING`. `None` is a process with no registry, which serves.
    pub serving_gate: Option<Arc<sagat_application::instances::ServingGate>>,

    /// The lake is on: Iceberg writes are published, admitted and leased, and the worker service completes them (feature 035).
    pub lake: bool,
    /// How the run service treats an input its version refuses (design 043): `enforce`, as production does by default; a
    /// suite that needs a run admitted before 0.3.0 (an input its schema refuses) serves in `report`.
    pub run_input_validation: sagat_application::run_input::InputValidationMode,
    /// A `forEach` may be published with `operators` (`SAGAT_COLLECTION_OPERATORS_ENABLED`, design 042). Off, as in
    /// production, unless a test turns it on.
    pub collection_operators: bool,
    /// The gate whose kept requirements decide whether undelivered leases are withdrawn (feature 006, decision D006-004).
    /// `None`, as a process with no registry: never.
    pub lease_withdrawal: Option<Arc<sagat_application::instances::ServingGate>>,
    /// A barrier after each run's transaction of a claim committed leases (decisions D006-008 and D006-035).
    pub delivery_probe: Option<sagat_api_grpc::DeliveryProbe>,
    /// A barrier just before a run's transaction that leased commits (decisions D006-008 and D006-092).
    pub commit_probe: Option<sagat_api_grpc::DeliveryProbe>,
    pub park_probe: Option<sagat_api_grpc::DeliveryProbe>,
    /// `SAGAT_LEASE_WITHDRAWAL`: whether the worker API writes new withdrawals (decision D006-032). On by default.
    pub new_withdrawals: bool,
    /// The ceiling hand-backs are judged by; this build's own by default (ADR-0099 decision 9). A test of the honoured
    /// hand-back raises it to 8 with the stored minor of its session.
    pub hand_back_ceiling: u32,
    /// `SAGAT_STEP_LOGS_ENABLED` (design 041, P2; off by default, as in production): copied into `worker`'s
    /// `step_logs_enabled`, which the registration policy reads, and given to the ingest, so that the two cannot
    /// disagree.
    pub step_logs_enabled: bool,
    /// Whether the worker API offers protocol 1.7 (step logs). No production build does until the carry of a final
    /// report is read (`sagat_application::worker::PROTOCOL_MINOR`); the step-log suites turn it on with
    /// [`Options::step_logs`].
    pub step_log_protocol: bool,
    /// `SAGAT_STEP_LOGS_TENANT_CALLS` (design 041, P3): the batches of one tenant at once; the engine's default (7),
    /// at most `grpc.max_log_calls`, as the engine caps it.
    pub step_log_tenant_calls: usize,
    /// Whether the worker API serves `AppendStepLogs` at all; off, it answers `UNIMPLEMENTED`, as an instance built
    /// without the ingest does.
    pub step_logs_served: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            redis_callbacks: false,
            secret_provider: None,
            http_tls: None,
            http_tls_ca: None,
            webhook_oidc_profiles: Vec::new(),
            auth: Box::new(|_| {}),
            observe_http: None,
            limits: HttpLimits::default(),
            // Generous: the suites also run on loaded machines, and the tests about timeouts set their own.
            statement_timeout: Duration::from_secs(10),
            server: ServerConfig::default(),
            // `SAGAT_TEST_AS_RUNTIME_ROLE=1` connects the API of every test as the runtime role.
            runtime_role: super::as_runtime_role(),
            rate_limit: RateLimitConfig::default(),
            subject_rate_limit: RateLimitConfig {
                per_second: 1000.0,
                burst: 2000.0,
            },
            ping_delay: Duration::ZERO,
            worker: WorkerSettings::default(),
            blobs: None,
            blob_store: None,
            blob_backend: None,
            blob_transfer: BlobTransfer::default(),
            grpc: GrpcConfig::default(),
            script_ceiling: sagat_domain::scripts::Policy::default(),
            streams: None,
            studio: None,
            reset_reapply: true,
            reset_cancel_source: true,
            serving_gate: None,

            lake: false,
            run_input_validation: sagat_application::run_input::InputValidationMode::Enforce,
            collection_operators: false,
            lease_withdrawal: None,
            delivery_probe: None,
            commit_probe: None,
            park_probe: None,
            wake_registry: None,
            wake_sink: None,
            new_withdrawals: true,
            hand_back_ceiling: sagat_application::worker::PROTOCOL_MINOR,
            step_logs_enabled: false,
            step_log_protocol: false,
            step_log_tenant_calls: sagat_api_grpc::DEFAULT_STEP_LOG_TENANT_CALLS,
            step_logs_served: true,
        }
    }
}

impl Options {
    /// The defaults with step logs as a build that reads the carry will serve them: protocol 1.7 offered and capture
    /// on. Only the step-log suites use it.
    #[must_use]
    pub fn step_logs() -> Self {
        Self {
            step_logs_enabled: true,
            step_log_protocol: true,
            ..Self::default()
        }
    }
}

pub async fn start() -> TestApi {
    start_with(Options::default()).await
}

pub async fn start_with(options: Options) -> TestApi {
    install_crypto_provider();
    let db = migrated_db().await;
    start_on_ready_db(db, options, None).await
}

/// Starts the real API against a caller-owned, already migrated test database.
pub async fn start_on_db(db: TestDb, options: Options) -> TestApi {
    install_crypto_provider();
    start_on_ready_db(db, options, None).await
}

/// Starts the real API against a caller-owned, already migrated test database and uses the
/// caller's exact pool for identity, execution, REST and gRPC stores.
///
/// The caller owns the pool configuration and lifecycle. In particular, `options.statement_timeout`
/// is not applied to a supplied pool.
pub async fn start_on_db_with_pool(db: TestDb, options: Options, api_pool: PgPool) -> TestApi {
    install_crypto_provider();
    start_on_ready_db(db, options, Some(api_pool)).await
}

async fn start_on_ready_db(db: TestDb, options: Options, supplied_pool: Option<PgPool>) -> TestApi {
    let idp = TestIdp::start().await;

    let mut auth = AuthConfig::new(ISSUER, AUDIENCE, idp.jwks_url());
    auth.allow_insecure_jwks_http = true;
    (options.auth)(&mut auth);

    let api_pool = if let Some(pool) = supplied_pool {
        pool
    } else {
        let api_url = if options.runtime_role {
            db.url_for(super::RUNTIME_ROLE, super::RUNTIME_ROLE_PASSWORD)
        } else {
            db.url.clone()
        };
        let mut pool_config = PoolConfig::new(api_url);
        pool_config.max_connections = 8;
        pool_config.acquire_timeout = Duration::from_secs(5);
        pool_config.statement_timeout = options.statement_timeout;
        connect(&pool_config).await.expect("api pool")
    };
    let store = PgIdentityStore::new(api_pool.clone());
    let fetcher = HttpJwksFetcher::new(&auth).expect("fetcher");
    let verifier = TokenVerifier::new(Arc::new(fetcher), &auth);
    let lookups = Arc::new(AtomicUsize::new(0));
    let pings = Arc::new(AtomicUsize::new(0));
    let service = IdentityService::new(
        CountingStore {
            inner: store.clone(),
            lookups: Arc::clone(&lookups),
            pings: Arc::clone(&pings),
            ping_delay: options.ping_delay,
        },
        SystemClock,
    );
    let mut state = AppState::with_rate_limit(service, verifier, options.rate_limit)
        .expect("valid budget")
        .with_capabilities(advertised_capabilities(&CapabilitySwitches {
            collection_operators: options.collection_operators,
            reset_reapply: sagat_infra_ir::reset_reapply_enabled(),
        }))
        .with_subject_rate_limit(options.subject_rate_limit)
        .expect("valid subject budget");
    if let Some(gate) = &options.serving_gate {
        state = state.with_serving_gate(Arc::clone(gate));
    }
    state.tenant_concurrency = Arc::new(sagat_api_http::TenantConcurrency::new(
        options.limits.max_in_flight_per_tenant,
    ));
    let cache = DefinitionCache::new(Arc::new(JsonIrCodec), 64);
    let mut executions = PgRunStore::new(api_pool.clone(), cache.clone())
        .with_scoped_worker_protocol()
        .with_lake_enabled(options.lake);
    let registry = options
        .worker
        .wake
        .then(|| options.wake_registry.clone().unwrap_or_default());
    if let Some(registry) = &registry {
        executions = executions.with_wake_sink(options.wake_sink.clone().unwrap_or_else(|| {
            Arc::new(sagat_application::worker::wake::CommitWake {
                registry: Arc::clone(registry),
                publisher: None,
            })
        }));
    }
    let key_k1 = sagat_infra_secrets::generate_key().expect("a key");
    let keys =
        sagat_infra_secrets::SecretsConfig::parse(&format!("k1:{key_k1}")).expect("a key ring");
    let signer =
        Signer::from_pkcs8(&Signer::generate_pkcs8().expect("a signing key")).expect("a signer");
    let script_key = signer.public_key();
    // Keep the decision timestamps of skipped actions on the same clock as run admission.
    let schedule_clock = sagat_infra_postgres::DatabaseClock::new(api_pool.clone(), SystemClock);
    schedule_clock
        .sync()
        .await
        .expect("synchronize the schedule clock");
    let mut governance = GovState::new(
        state.clone(),
        sagat_application::api_admission::ApiAdmissionService::new(executions.clone(), SystemClock),
        QuotaService::new(executions.clone(), SystemClock),
        BindingService::new(executions.clone(), SystemClock),
        EgressService::new(executions.clone(), SystemClock),
        sagat_application::reveal_grants::RevealGrantService::new(executions.clone(), SystemClock),
    )
    .with_event_payloads(Arc::new(
        sagat_application::event_payloads::EventPayloadService::new(
            executions.clone(),
            SystemClock,
            sagat_infra_ir::JsonPayloadProjector,
        ),
    ))
    .with_operations(sagat_application::operations::OperationsService::new(
        executions.clone(),
        SystemClock,
        "docs/runbooks/alerts.md",
    ))
    .with_schedules(Arc::new(sagat_application::schedule_api::ScheduleApi::new(
        sagat_application::schedules::ScheduleService::new(
            sagat_infra_postgres::PgScheduleStore::new(api_pool.clone()),
            sagat_infra_ir::schedule_calendar::SpecCalendar,
            schedule_clock.clone(),
            sagat_domain::schedules::Ceilings::default(),
        )
        .with_run_inputs(
            sagat_infra_schema::run_input::RunInputValidator::gate(
                sagat_application::run_input::InputValidationMode::Enforce,
            ),
            cache.clone(),
        ),
        sagat_application::schedule_firing::ScheduleFiring::new(
            sagat_infra_postgres::PgScheduleStore::new(api_pool.clone()),
            sagat_infra_ir::schedule_calendar::SpecCalendar,
            schedule_clock,
            sagat_infra_postgres::PgIdentityStore::new(api_pool.clone()),
            sagat_application::runs::RunService::new(
                executions.clone(),
                SystemClock,
                Engine::new(JsonEvaluator),
                cache.clone(),
            )
            .with_run_inputs(sagat_infra_schema::run_input::RunInputValidator::gate(
                sagat_application::run_input::InputValidationMode::Enforce,
            )),
            sagat_domain::schedules::Ceilings::default(),
        ),
    )))
    .with_schedule_input_disclosures(Arc::new(
        sagat_application::schedule_disclosure::ScheduleInputDisclosureService::new(
            sagat_infra_postgres::PgScheduleStore::new(api_pool.clone()),
            SystemClock,
            sagat_infra_schema::classification::Classifier::default(),
            sagat_infra_ir::JsonPayloadProjector,
        ),
    ))
    .with_batches(Arc::new(sagat_application::batch::BatchService::new(
        sagat_infra_postgres::PgBatchStore::new(api_pool.clone()),
        SystemClock,
    )))
    .with_secrets(SecretService::new(
        executions.clone(),
        SystemClock,
        keys.cipher(),
    ))
    .with_events(
        EventService::new(
            executions.clone(),
            SystemClock,
            keys.cipher(),
            Arc::new(JsonEvaluator),
        )
        .with_identities(Arc::new(
            sagat_api_http::auth::WebhookOidcVerifiers::new(&options.webhook_oidc_profiles, true)
                .expect("webhook profiles"),
        )),
    )
    .with_outbound(
        OutboundService::new(
            executions.clone(),
            SystemClock,
            EgressService::new(executions.clone(), SystemClock),
        )
        .with_redis_callbacks(options.redis_callbacks),
    )
    .with_connectors(ConnectorService::new(
        executions.clone(),
        SystemClock,
        EgressService::new(executions.clone(), SystemClock),
        Arc::new(JsonEvaluator),
    ))
    .with_scripts(
        ScriptService::new(
            executions.clone(),
            SystemClock,
            sagat_infra_schema::Schemas,
            options.script_ceiling,
        ),
        RunnerService::new(
            executions.clone(),
            SystemClock,
            SystemEntropy,
            signer,
            sagat_infra_schema::bundle::Bundles,
            options.script_ceiling,
        ),
    );
    governance = governance.with_connections(
        sagat_application::database::ConnectionService::new(executions.clone(), SystemClock)
            .with_lake_enabled(options.lake),
    );
    if let Some(provider) = &options.secret_provider {
        governance = governance.with_managed_secrets(
            sagat_application::managed_secrets::ManagedSecretService::new(
                executions.clone(),
                SystemClock,
                provider.clone(),
                sagat_domain::secrets::SecretValue::new(vec![43; 32]).expect("fixture intent key"),
            )
            .expect("fixture managed secret service")
            .with_legacy_cipher(keys.cipher()),
        );
    }
    let blob_backend = options.blobs.as_ref().map(|_| {
        if let Some(backend) = &options.blob_backend {
            return backend.clone();
        }
        let store = options
            .blob_store
            .as_ref()
            .unwrap_or(&BlobStoreConfig::Memory);
        build_backend(store, PartSize::default()).expect("a blob store")
    });
    let blobs = options
        .blobs
        .zip(blob_backend.clone())
        .map(|(limits, backend)| {
            BlobService::new(
                Arc::new(PgBlobCatalog::new(api_pool.clone())),
                backend,
                limits,
            )
        });
    let mut runs = RunService::new(
        executions.clone(),
        SystemClock,
        Engine::new(JsonEvaluator),
        cache,
    )
    .with_run_inputs(sagat_infra_schema::run_input::RunInputValidator::gate(
        options.run_input_validation,
    ))
    .with_declared_updates(Arc::new(sagat_infra_ir::JsonDeclaredOperationEvaluator))
    .with_reset_reapply(options.reset_reapply)
    .with_reset_cancel_source(options.reset_cancel_source)
    .with_lake_probes(Arc::new(sagat_infra_ir::JsonLakeProbeCodec));
    if let Some(blobs) = &blobs {
        runs = runs.with_input_blobs(blobs.clone());
    }
    let mut exec = ExecState::new(
        state,
        sagat_application::api_admission::ApiAdmissionService::new(executions.clone(), SystemClock),
        DefinitionService::new(executions.clone(), SystemClock, JsonIrCodec)
            .with_lake_enabled(options.lake)
            .with_collection_operators_enabled(options.collection_operators),
        runs,
    )
    .with_blob_transfer(sagat_api_http::HttpBlobTransfer {
        max_concurrent: options.blob_transfer.max_concurrent,
        timeout: options.blob_transfer.timeout,
    })
    .with_publishing(
        sagat_application::publishing::PublishingService::new(
            executions.clone(),
            SystemClock,
            JsonIrCodec,
        )
        .with_collection_operators_enabled(options.collection_operators),
    )
    .with_database_results(Arc::new(
        sagat_application::database_results::DatabaseResultService::new(
            executions.clone(),
            SystemClock,
            sagat_infra_ir::JsonDatabaseResultValidator,
            blobs.clone(),
        ),
    ))
    .with_payload_disclosures(Arc::new(
        sagat_application::payload_disclosure::PayloadDisclosureService::new(
            executions.clone(),
            SystemClock,
            sagat_infra_schema::classification::Classifier::default(),
            sagat_infra_ir::JsonPayloadProjector,
        ),
    ))
    .with_payload_inspections(Arc::new(PayloadInspectionService::new(
        executions.clone(),
        SystemClock,
        JsonPayloadProjector,
    )));
    if let Some(limits) = options.streams {
        exec = exec.with_stream_limits(limits);
    }
    // The worker protocol shares the REST API's identity, budgets and database.
    let worker_settings = WorkerSettings {
        step_logs_enabled: options.step_logs_enabled,
        ..options.worker
    };
    let mut workers = WorkerService::new(
        executions.clone(),
        SystemClock,
        Engine::new(JsonEvaluator),
        SystemEntropy,
        worker_settings,
    )
    .with_vault(keys.cipher())
    .with_database_content(
        Arc::new(sagat_infra_secrets::database::JsonDatabaseCredentials),
        Arc::new(sagat_infra_ir::JsonDatabaseResultValidator),
    )
    .with_lake_receipts(Arc::new(sagat_infra_ir::JsonLakeReceiptCodec))
    .with_lake_probes(Arc::new(sagat_infra_ir::JsonLakeProbeCodec));
    if let Some(registry) = registry {
        workers = workers.with_wake_registry(registry);
    }
    if let Some(provider) = &options.secret_provider {
        workers = workers.with_secret_provider(provider.clone());
    }
    if let Some(gate) = &options.lease_withdrawal {
        workers = workers.with_lease_withdrawal(Arc::clone(gate));
    }
    // the process's gate decides the capability use cases too (decision D006-100), as the engine wires it
    if let Some(gate) = &options.serving_gate {
        workers = workers.with_capability_gate(Arc::clone(gate));
    }
    workers = workers
        .with_new_withdrawals(options.new_withdrawals)
        .with_hand_back_ceiling(options.hand_back_ceiling);
    if options.step_log_protocol {
        workers = workers.with_step_log_protocol();
    }
    let mut grpc = WorkerGrpc::new(exec.clone(), workers);
    if let Some(probe) = &options.park_probe {
        grpc = grpc.with_park_probe(Arc::clone(probe));
    }
    if let Some(probe) = &options.delivery_probe {
        grpc = grpc.with_delivery_probe(Arc::clone(probe));
    }
    if let Some(probe) = &options.commit_probe {
        grpc = grpc.with_commit_probe(Arc::clone(probe));
    }
    let worker_withdrawals = grpc.withdrawals();
    if let Some(gate) = &options.serving_gate {
        grpc = grpc.with_serving_gate(Arc::clone(gate));
    }
    if let Some(blobs) = &blobs {
        grpc = grpc.with_blobs(blobs.clone(), options.blob_transfer);
    }
    // Design 041, protocol 1.7: the ingest on the API's pool, as the execution engine builds it.
    if options.step_logs_served {
        grpc = grpc
            .with_step_logs(
                Arc::new(sagat_application::step_logs::StepLogIngest::new(
                    sagat_infra_postgres::PgStepLogStore::new(api_pool.clone()),
                    SystemClock,
                    options.step_logs_enabled,
                )),
                options
                    .step_log_tenant_calls
                    .min(options.grpc.max_log_calls.max(1)),
                sagat_api_grpc::StepLogBudgets {
                    subject: options.subject_rate_limit,
                    tenant: options.rate_limit,
                },
            )
            .expect("usable step-log budgets");
    }
    let grpc_config = options.grpc;
    let grpc_listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind grpc");
    let grpc_addr = grpc_listener.local_addr().expect("grpc addr");
    let grpc_server = tokio::spawn(async move {
        let _ = serve_grpc(
            grpc_listener,
            worker_service(grpc),
            grpc_config,
            std::future::pending(),
        )
        .await;
    });
    let mut app = router_with_governance_and_approvals(
        exec,
        governance,
        sagat_application::api_admission::ApiAdmissionService::new(executions.clone(), SystemClock),
        PgApprovalProgressStore::new(api_pool.clone()),
        sagat_application::api_admission::ApiAdmissionService::new(executions.clone(), SystemClock),
        PgDeclaredOperationStore::new(api_pool.clone()),
        JsonDeclaredOperationEvaluator,
        SystemClock,
        options.limits,
    );
    if let Some(studio) = options.studio {
        app = app.merge(sagat_api_http::studio::studio_router(studio).expect("a Studio build"));
    }
    if let Some(observe) = options.observe_http {
        app = observe(app);
    }
    let replica_app = app.clone();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind api");
    let addr = listener.local_addr().expect("addr");
    let server = options.server;
    // The server closes a connection that sends no request head for `header_read_timeout`, idle keep-alive ones included.
    // A client that keeps an idle connection longer sends its next request into the close and gets `IncompleteMessage`
    // (it failed a request after a long wait on a held gate), so the client forgets an idle connection after half of it.
    let idle_limit = server.header_read_timeout / 2;
    let https = options.http_tls.is_some();
    let http_server = tokio::spawn(async move {
        if let Some(tls) = options.http_tls {
            let _ =
                sagat_api_http::serve_tls(listener, app, server, tls, std::future::pending()).await;
        } else {
            let _ = sagat_api_http::serve(listener, app, server, std::future::pending()).await;
        }
    });

    let mut client = Client::builder()
        .timeout(Duration::from_secs(10))
        .pool_idle_timeout(idle_limit);
    if let Some(root) = options.http_tls_ca {
        client = client
            .add_root_certificate(reqwest::Certificate::from_pem(&root).expect("HTTP TLS root"));
    }
    let client = client.build().expect("client");
    let owner_store = PgIdentityStore::new(db.pool.clone());
    TestApi {
        base: if https {
            format!("https://localhost:{}/v1", addr.port())
        } else {
            format!("http://{addr}/v1")
        },
        client,
        idp,
        db,
        store,
        owner_store,
        execution_store: executions.clone(),
        api_pool,
        executions,
        grpc_url: format!("http://{grpc_addr}"),
        worker_withdrawals,
        keys,
        blobs,
        blob_backend,
        key_k1,
        script_key,
        lookups,
        pings,
        replica_app,
        servers: vec![grpc_server, http_server],
    }
}

impl TestApi {
    /// Tenant and membership lookups the API has made so far while authenticating requests.
    pub fn authentication_lookups(&self) -> usize {
        self.lookups.load(Ordering::SeqCst)
    }

    /// Readiness pings that reached the store so far.
    pub fn pings(&self) -> usize {
        self.pings.load(Ordering::SeqCst)
    }

    /// Starts another HTTP listener with the same configured services and database-backed
    /// admission. The returned base includes `/v1`.
    pub async fn start_http_replica(&mut self) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind API replica");
        let address = listener.local_addr().expect("API replica address");
        let app = self.replica_app.clone();
        self.servers.push(tokio::spawn(async move {
            let _ = sagat_api_http::serve(
                listener,
                app,
                ServerConfig::default(),
                std::future::pending(),
            )
            .await;
        }));
        format!("http://{address}/v1")
    }

    /// Creates a tenant and its first admin directly in the database.
    pub async fn tenant(&self, slug: &str, admin: &str) -> sagat_domain::identity::TenantId {
        provision(&self.owner_store, slug, admin).await.0.id()
    }

    /// `http://host:port`, where the API (`/v1`) and the Studio (`/studio/`) are served.
    pub fn origin(&self) -> &str {
        self.base.strip_suffix("/v1").unwrap_or(&self.base)
    }

    pub fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.client.request(method, format!("{}{path}", self.base))
    }

    /// A request authenticated as `subject` of `tenant` with a freshly signed token.
    pub fn as_user(
        &self,
        method: Method,
        path: &str,
        subject: &str,
        tenant: &str,
    ) -> RequestBuilder {
        let token = self.idp.token(subject, tenant).build();
        self.request(method, path).bearer_auth(token)
    }

    pub async fn get_as(&self, path: &str, subject: &str, tenant: &str) -> Response {
        self.as_user(Method::GET, path, subject, tenant)
            .send()
            .await
            .expect("send")
    }

    pub async fn post_as(&self, path: &str, subject: &str, tenant: &str, body: &Value) -> Response {
        self.as_user(Method::POST, path, subject, tenant)
            .json(body)
            .send()
            .await
            .expect("send")
    }

    /// Creates a workspace as an admin and returns its id.
    pub async fn create_workspace(&self, admin: &str, tenant: &str, slug: &str) -> String {
        let response = self
            .post_as("/workspaces", admin, tenant, &json!({ "slug": slug }))
            .await;
        assert_eq!(response.status(), 201, "create workspace");
        response.json::<Value>().await.expect("json")["id"]
            .as_str()
            .expect("id")
            .to_owned()
    }

    /// Creates a namespace as an admin and returns its id.
    pub async fn create_namespace(
        &self,
        admin: &str,
        tenant: &str,
        workspace_id: &str,
        slug: &str,
        environment: &str,
    ) -> String {
        let response = self
            .post_as(
                &format!("/workspaces/{workspace_id}/namespaces"),
                admin,
                tenant,
                &json!({ "slug": slug, "environment": environment }),
            )
            .await;
        assert_eq!(response.status(), 201, "create namespace");
        response.json::<Value>().await.expect("json")["id"]
            .as_str()
            .expect("id")
            .to_owned()
    }
}

/// Parses a response body as JSON.
pub async fn json_of(response: Response) -> Value {
    if response.status() == reqwest::StatusCode::NO_CONTENT {
        return Value::Null;
    }
    response.json::<Value>().await.expect("json body")
}
