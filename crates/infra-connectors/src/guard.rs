//! The egress policy for brokers a library connects to by itself.
//!
//! An HTTP request goes through the guarded client, which checks every address it connects to. A
//! NATS, Kafka or Redis client library opens its own sockets, so the policy is applied before it
//! does: the broker's name must be allowed, and every address it resolves to must be one the policy
//! allows (loopback, link-local, metadata and the like never are).
//!
//! What the guard checked is what is dialled. [`BrokerGuard::resolve`] resolves a name once and
//! returns the addresses it checked; the NATS and Redis clients connect to exactly those addresses,
//! so a second answer of the DNS cannot send them elsewhere, and the NATS client ignores the servers
//! a server advertises (`connect_urls`). The NATS certificate is verified against the configured
//! host name, but async-nats takes the TLS server name from the address it dials, so no SNI is sent:
//! a tenant NATS endpoint that routes by SNI cannot be reached. async-nats also still loads the
//! operating system's trust store on every TLS connection and fails it if that load reports an
//! error, although the store is no longer trusted (the Mozilla roots compiled in are).
//!
//! The platform's own services (its broker, its database, its secret and object stores, its
//! telemetry collector, as far as the process is configured with them: [`PlatformEndpoints`]) are
//! refused whatever the policy of the namespace says: by name, by literal address, and by every
//! address their names last resolved to. Until every one of those names has resolved, a destination
//! address that is not public is refused as a retryable failure, since it may be the platform's.
//! Addresses the process does not know (the other members of the platform's NATS cluster, a pod
//! address behind a service) are not covered: the network of the engine must still be restricted.
//!
//! The Kafka library connects to the bootstrap servers and then to every broker the cluster
//! advertises. Each of those connections goes through the relay of its client (`relay.rs`,
//! ADR-0157), which judges the host asked for with [`BrokerGuard::resolve`] and dials only the
//! addresses it returned; an open connection is judged again every minute with
//! [`BrokerGuard::admits`]; at the first refusal the client is no longer used.
//!
//! The lookup of a broker's name is bounded to 10 seconds, after the name was judged (so a refusal
//! by name and its audit record are never cut); a slower answer is a retryable network failure. It
//! applies to every broker kind.
//!
//! Limits (G76):
//! - SQS. A destination's queue host is checked here by name, then the guarded HTTP client resolves
//!   it again under the namespace policy only, which does not know the platform's addresses; an SQS
//!   connector never comes here at all. Webhooks are the same: the HTTP client alone decides.
//! - A running NATS consumer is checked again on its reconnections (at most once a second) and every
//!   minute: the addresses it dialled are judged again as they are ([`BrokerGuard::admits`], no
//!   lookup), then its names are resolved again. It stops when one is refused or its names moved; a
//!   name that stops resolving is not by itself a reason. Between two checks a narrowed policy is
//!   not yet applied.

use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use sagat_application::clock::SystemClock;
use sagat_application::egress::{EgressService, EgressStore};
use sagat_domain::connectors::Server;
use sagat_domain::egress::{Denial, unwrap_embedded};
use sagat_domain::identity::{NamespaceId, TenantId};

use crate::redis::RedisConfig;

/// Resolution preserves the difference between a policy refusal and unavailable infrastructure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolveFailure {
    Denied,
    Network,
}

/// Decides whether a connector may connect to its brokers.
pub trait BrokerGuard: Send + Sync {
    /// Returns the exact checked addresses for a client that supports DNS pinning.
    /// Custom guards fail closed unless they explicitly implement this capability.
    fn resolve(
        &self,
        _tenant: TenantId,
        _namespace: NamespaceId,
        _server: &Server,
    ) -> impl Future<Output = Result<Vec<SocketAddr>, ResolveFailure>> + Send {
        async { Err(ResolveFailure::Denied) }
    }

    /// Whether `addresses`, dialled earlier for `server`, may still be connected to: judged as they
    /// are, with no lookup (a tenant's DNS cannot make the answer fail). Custom guards fail closed
    /// unless they implement it.
    fn admits(
        &self,
        _tenant: TenantId,
        _namespace: NamespaceId,
        _server: &Server,
        _addresses: &[SocketAddr],
    ) -> impl Future<Output = Result<(), ResolveFailure>> + Send {
        async { Err(ResolveFailure::Denied) }
    }

    /// `true` when every one of `servers` may be connected to by `namespace`.
    fn permits(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        servers: &[Server],
    ) -> impl Future<Output = bool> + Send;
}

/// How long the resolved addresses of the platform's own names are used before they are looked up
/// again.
const PLATFORM_REFRESH: Duration = Duration::from_secs(30);
/// How long the lookup of a broker's name may take before it counts as a network failure.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);
/// How long one lookup of a platform name may take.
const PLATFORM_LOOKUP_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a check waits for the first refresh to end: longer than one lookup, so a check made at
/// startup normally has the whole answer.
const PLATFORM_FIRST_WAIT: Duration = Duration::from_secs(3);
/// How long after an incomplete refresh the platform's names are looked up again.
const PLATFORM_RETRY: Duration = Duration::from_secs(1);

/// Looks a platform name up; an empty answer is a failure.
type Lookup =
    Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = Vec<IpAddr>> + Send>> + Send + Sync>;

fn system_lookup() -> Lookup {
    Arc::new(|name: String| {
        Box::pin(async move {
            tokio::net::lookup_host((name.as_str(), 0))
                .await
                .map(|found| found.map(|a| a.ip()).collect())
                .unwrap_or_default()
        })
    })
}

/// The platform's own services, which no namespace may reach through a broker connection.
///
/// Built from the URLs the process is configured with (database, internal broker, secret store,
/// object store, telemetry collector). Literal addresses, names, and every address a name resolves
/// to are refused. Names are looked up again every 30 seconds by a task of its own, which no check
/// waits on beyond the first refresh and which publishes each name's answer as it arrives; each
/// answer replaces the name's previous one, and a name that fails keeps its last answer. Until
/// every name has had an answer, a destination address that is not public may be the platform's
/// and is refused as a retryable failure, and the lookups are tried again within a second.
#[derive(Clone)]
pub struct PlatformEndpoints(Arc<Endpoints>);

struct Endpoints {
    /// Lower case, without a trailing dot.
    names: Vec<String>,
    /// As the policy judges them: an IPv4 address carried in an IPv6 one is that IPv4 address.
    addresses: Vec<IpAddr>,
    resolved: std::sync::Mutex<Resolved>,
    /// Counts the refreshes that have finished.
    refreshed: tokio::sync::watch::Sender<u64>,
    lookup: Lookup,
    /// How long a check waits for the very first answer (each lookup is bounded on its own).
    first_wait: Duration,
    /// How long a complete answer is used before the names are looked up again.
    refresh_every: Duration,
    /// How long after an incomplete refresh the names are looked up again.
    retry: Duration,
    /// When a check last said it waits for the platform's addresses (said at most once a minute).
    warned: std::sync::Mutex<Option<tokio::time::Instant>>,
}

/// What a check knows of the platform's addresses.
struct Platform {
    addresses: Vec<IpAddr>,
    /// Whether every platform name has an answer. Until then a destination that is not public may
    /// be one of the platform's and is not dialled.
    complete: bool,
}

impl Platform {
    fn contains(&self, address: IpAddr) -> bool {
        self.addresses.contains(&unwrap_embedded(address))
    }
}

#[derive(Default)]
struct Resolved {
    /// When the last refresh ended, and whether every name answered in it.
    ended: Option<(tokio::time::Instant, bool)>,
    refreshing: bool,
    /// The last answer of every name that has answered.
    by_name: HashMap<String, Vec<IpAddr>>,
}

impl Default for PlatformEndpoints {
    fn default() -> Self {
        Self::build(std::iter::empty(), system_lookup(), PLATFORM_FIRST_WAIT)
    }
}

impl std::fmt::Debug for PlatformEndpoints {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Names and addresses of the platform are not shown.
        f.debug_struct("PlatformEndpoints")
            .field("names", &self.0.names.len())
            .field("addresses", &self.0.addresses.len())
            .finish()
    }
}

impl PlatformEndpoints {
    /// The hosts of `urls` (any scheme, credentials and paths ignored, comma-separated host lists
    /// and a `host` or `hostaddr` query parameter accepted) and of the internal Redis transport, if
    /// one is configured.
    #[must_use]
    pub fn from_config<'a>(
        urls: impl IntoIterator<Item = &'a str>,
        redis: Option<&'a RedisConfig>,
    ) -> Self {
        Self::build(
            urls.into_iter().chain(redis.map(RedisConfig::url)),
            system_lookup(),
            PLATFORM_FIRST_WAIT,
        )
    }

    fn build<'a>(
        urls: impl Iterator<Item = &'a str>,
        lookup: Lookup,
        first_wait: Duration,
    ) -> Self {
        let mut names = Vec::new();
        let mut addresses = Vec::new();
        for url in urls {
            for host in hosts_of(url) {
                match host.parse::<IpAddr>() {
                    Ok(address) => addresses.push(unwrap_embedded(address)),
                    Err(_) => names.push(host),
                }
            }
        }
        names.sort();
        names.dedup();
        addresses.sort();
        addresses.dedup();
        Self(Arc::new(Endpoints {
            names,
            addresses,
            resolved: std::sync::Mutex::default(),
            refreshed: tokio::sync::watch::Sender::new(0),
            lookup,
            first_wait,
            refresh_every: PLATFORM_REFRESH,
            retry: PLATFORM_RETRY,
            warned: std::sync::Mutex::new(None),
        }))
    }

    /// Whether nothing is known of the platform (a guard built for a test).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.names.is_empty() && self.0.addresses.is_empty()
    }

    /// Whether `host` (a name or an address literal) is one the process was configured with.
    #[must_use]
    pub fn knows(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        match host.parse::<IpAddr>() {
            Ok(address) => self.0.addresses.contains(&unwrap_embedded(address)),
            Err(_) => self.0.names.contains(&host),
        }
    }

    /// Says, at most once a minute, that destinations that are not public wait for the platform's
    /// own addresses.
    fn warn_waiting(&self) {
        let mut warned = self
            .0
            .warned
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if warned.is_none_or(|at| at.elapsed() >= Duration::from_secs(60)) {
            *warned = Some(tokio::time::Instant::now());
            tracing::warn!(
                "destinations that are not public wait until the platform's own addresses are known"
            );
        }
    }

    /// Whether `host` is one of the platform's names.
    fn names(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.0.names.contains(&host)
    }

    /// What is known of the platform's addresses now. A refresh that is due starts in a task of
    /// its own, which a cancelled check does not stop; only the very first one is waited for, and
    /// at most for the first wait.
    async fn view(&self) -> Platform {
        let mut addresses = self.0.addresses.clone();
        if self.0.names.is_empty() {
            return Platform {
                addresses,
                complete: true,
            };
        }
        let never_ended = {
            let mut resolved = lock(&self.0.resolved);
            let due = resolved.ended.is_none_or(|(at, complete)| {
                at.elapsed()
                    >= if complete {
                        self.0.refresh_every
                    } else {
                        self.0.retry
                    }
            });
            if due && !resolved.refreshing {
                resolved.refreshing = true;
                tokio::spawn(refresh(Arc::clone(&self.0)));
            }
            resolved.ended.is_none()
        };
        if never_ended {
            let mut refreshed = self.0.refreshed.subscribe();
            let _ = tokio::time::timeout(self.0.first_wait, refreshed.wait_for(|count| *count > 0))
                .await;
        }
        let resolved = lock(&self.0.resolved);
        addresses.extend(resolved.by_name.values().flatten().copied());
        Platform {
            addresses,
            complete: self
                .0
                .names
                .iter()
                .all(|name| resolved.by_name.contains_key(name)),
        }
    }
}

fn lock(resolved: &std::sync::Mutex<Resolved>) -> std::sync::MutexGuard<'_, Resolved> {
    resolved
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Ends a refresh however it ends (a lookup that panics included), so refreshes go on.
struct Ending {
    endpoints: Arc<Endpoints>,
    complete: bool,
}

impl Drop for Ending {
    fn drop(&mut self) {
        {
            let mut resolved = lock(&self.endpoints.resolved);
            resolved.refreshing = false;
            resolved.ended = Some((tokio::time::Instant::now(), self.complete));
        }
        self.endpoints.refreshed.send_modify(|count| *count += 1);
    }
}

/// Looks every platform name up, each bounded by its own timeout, and publishes each answer as it
/// arrives, replacing the name's previous one.
async fn refresh(endpoints: Arc<Endpoints>) {
    use futures_util::StreamExt as _;
    let mut ending = Ending {
        endpoints: Arc::clone(&endpoints),
        complete: false,
    };
    let mut answers: futures_util::stream::FuturesUnordered<_> = endpoints
        .names
        .iter()
        .map(|name| {
            let lookup = (endpoints.lookup)(name.clone());
            async move {
                let found = tokio::time::timeout(PLATFORM_LOOKUP_TIMEOUT, lookup)
                    .await
                    .unwrap_or_default();
                (name.clone(), found)
            }
        })
        .collect();
    let mut every_name = true;
    let mut unresolved: u32 = 0;
    while let Some((name, found)) = answers.next().await {
        if found.is_empty() {
            // The name itself is still refused; its last answer stays refused.
            // The configured host is named for the operator; it never reaches a tenant or the audit.
            tracing::warn!(host = %name, "a host of the platform's own services could not be resolved");
            unresolved += 1;
            every_name = false;
            continue;
        }
        let mut found: Vec<IpAddr> = found.into_iter().map(unwrap_embedded).collect();
        found.sort();
        found.dedup();
        lock(&endpoints.resolved).by_name.insert(name, found);
    }
    metrics::gauge!("connector_guard_platform_hosts_unresolved").set(f64::from(unresolved));
    ending.complete = every_name;
}

#[cfg(test)]
impl PlatformEndpoints {
    /// As [`PlatformEndpoints::from_config`], with the lookup of names and the first wait chosen.
    pub(crate) fn with_lookup<F>(urls: &[&str], lookup: F, first_wait: Duration) -> Self
    where
        F: Fn(String) -> Pin<Box<dyn Future<Output = Vec<IpAddr>> + Send>> + Send + Sync + 'static,
    {
        Self::build(urls.iter().copied(), Arc::new(lookup), first_wait)
    }

    /// Looks the names up again after `every`, complete or not.
    pub(crate) fn refreshing_every(mut self, every: Duration) -> Self {
        let endpoints = Arc::get_mut(&mut self.0).unwrap();
        endpoints.refresh_every = every;
        endpoints.retry = every;
        self
    }
}

/// The hosts named by a URL or a comma-separated list of them, in lower case, without brackets,
/// ports, credentials or paths. Tolerant on purpose: what cannot be read names no host.
fn hosts_of(url: &str) -> Vec<String> {
    let mut hosts = Vec::new();
    for piece in url.split(',') {
        let rest = piece.trim();
        let rest = rest.split_once("://").map_or(rest, |(_, rest)| rest);
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let authority = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        let host = if let Some(bracketed) = authority.strip_prefix('[') {
            bracketed.split(']').next().unwrap_or_default()
        } else {
            match authority.rsplit_once(':') {
                Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
                _ => authority,
            }
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if !host.is_empty() {
            hosts.push(host);
        }
        // libpq's `host` and `hostaddr` parameters (a directory is a Unix socket, not a host).
        if let Some((_, query)) = rest.split_once('?') {
            for (key, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
                if matches!(key, "host" | "hostaddr")
                    && !value.starts_with('/')
                    && !value.is_empty()
                {
                    hosts.push(value.trim_end_matches('.').to_ascii_lowercase());
                }
            }
        }
    }
    hosts
}

/// The guard of the platform: the namespace's egress policy, on the name and on every address, and
/// never one of the platform's own services.
pub struct PolicyGuard<S> {
    egress: EgressService<S, SystemClock>,
    platform: PlatformEndpoints,
}

impl<S: EgressStore> PolicyGuard<S> {
    /// `platform` is what the process knows of the platform's own services; every connection to
    /// them is refused, whatever the policy of the namespace says.
    #[must_use]
    pub fn new(store: S, platform: PlatformEndpoints) -> Self {
        if platform.is_empty() {
            tracing::warn!(
                "the broker guard knows none of the platform's own services; only the namespace policies apply"
            );
        }
        Self {
            egress: EgressService::new(store, SystemClock),
            platform,
        }
    }
}

impl<S: EgressStore> BrokerGuard for PolicyGuard<S> {
    async fn permits(&self, tenant: TenantId, namespace: NamespaceId, servers: &[Server]) -> bool {
        for server in servers {
            if self.resolve(tenant, namespace, server).await.is_err() {
                return false;
            }
        }
        true
    }

    async fn resolve(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        server: &Server,
    ) -> Result<Vec<SocketAddr>, ResolveFailure> {
        let policy = self.name_allowed(tenant, namespace, server).await?;
        // The name was judged (and a refusal audited) above; only the tenant's DNS is bounded here.
        let addresses: Vec<_> = tokio::time::timeout(
            LOOKUP_TIMEOUT,
            tokio::net::lookup_host((server.host(), server.port())),
        )
        .await
        .map_err(|_| ResolveFailure::Network)?
        .map_err(|_| ResolveFailure::Network)?
        .collect();
        if addresses.is_empty() {
            return Err(ResolveFailure::Network);
        }
        let platform = self.platform.view().await;
        self.addresses_allowed(tenant, namespace, server, &policy, &addresses, &platform)
            .await?;
        // While the platform's own addresses are not all known, an address that is not public may
        // be one of them: the connection waits for them (a retryable failure).
        if !platform.complete
            && addresses
                .iter()
                .any(|a| sagat_domain::egress::classify(unwrap_embedded(a.ip())).is_some())
        {
            self.platform.warn_waiting();
            return Err(ResolveFailure::Network);
        }
        Ok(addresses)
    }

    async fn admits(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        server: &Server,
        addresses: &[SocketAddr],
    ) -> Result<(), ResolveFailure> {
        let policy = self.name_allowed(tenant, namespace, server).await?;
        let platform = self.platform.view().await;
        self.addresses_allowed(tenant, namespace, server, &policy, addresses, &platform)
            .await
    }
}

impl<S: EgressStore> PolicyGuard<S> {
    /// The namespace's policy, once it allows the server's name, port and scheme and the name is
    /// not one of the platform's.
    async fn name_allowed(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        server: &Server,
    ) -> Result<sagat_domain::egress::EgressPolicy, ResolveFailure> {
        let policy = self
            .egress
            .policy_for(tenant, namespace)
            .await
            .map_err(|_| ResolveFailure::Network)?;
        if let Err(denial) = policy.check_destination(&server.destination()) {
            self.egress
                .record_denial(tenant, namespace, &server.destination(), denial)
                .await;
            return Err(ResolveFailure::Denied);
        }
        // The platform's own services are on no allowlist, whatever the policy says.
        if self.platform.names(server.host()) {
            self.egress
                .record_denial(
                    tenant,
                    namespace,
                    &server.destination(),
                    Denial::NotAllowlisted,
                )
                .await;
            return Err(ResolveFailure::Denied);
        }
        Ok(policy)
    }

    /// Refuses, with an audit record, the first address the policy does not allow or that is the
    /// platform's.
    async fn addresses_allowed(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        server: &Server,
        policy: &sagat_domain::egress::EgressPolicy,
        addresses: &[SocketAddr],
        platform: &Platform,
    ) -> Result<(), ResolveFailure> {
        for address in addresses {
            let denial = match policy.check_address(address.ip()) {
                Err(denial) => Some(denial),
                Ok(()) if platform.contains(address.ip()) => Some(Denial::NotAllowlisted),
                Ok(()) => None,
            };
            if let Some(denial) = denial {
                self.egress
                    .record_denial(tenant, namespace, &server.destination(), denial)
                    .await;
                return Err(ResolveFailure::Denied);
            }
        }
        Ok(())
    }
}

/// A guard that permits everything: for tests that reach brokers on this machine, which no policy
/// can allow. It exists only when the crate is built with the `unguarded-for-tests` feature, which
/// no binary of the platform enables.
#[cfg(feature = "unguarded-for-tests")]
#[derive(Debug, Clone, Copy, Default)]
pub struct Unguarded;

#[cfg(feature = "unguarded-for-tests")]
impl BrokerGuard for Unguarded {
    async fn resolve(
        &self,
        _: TenantId,
        _: NamespaceId,
        server: &Server,
    ) -> Result<Vec<SocketAddr>, ResolveFailure> {
        tokio::net::lookup_host((server.host(), server.port()))
            .await
            .map(Iterator::collect)
            .map_err(|_| ResolveFailure::Network)
    }

    async fn admits(
        &self,
        _: TenantId,
        _: NamespaceId,
        _: &Server,
        _: &[SocketAddr],
    ) -> Result<(), ResolveFailure> {
        Ok(())
    }

    async fn permits(&self, _: TenantId, _: NamespaceId, _: &[Server]) -> bool {
        true
    }
}

/// Fakes shared by the unit tests of the crate: a store that holds one egress policy, and a guard
/// that answers every name with chosen addresses.
#[cfg(test)]
pub(crate) mod fakes {
    use std::net::SocketAddr;
    use std::sync::{Arc, Mutex};

    use sagat_application::egress::{EgressStore, StoredPolicy};
    use sagat_application::error::StoreError;
    use sagat_domain::audit::AuditRecord;
    use sagat_domain::connectors::Server;
    use sagat_domain::identity::{NamespaceId, TenantId};

    use super::{BrokerGuard, ResolveFailure};

    /// One policy for every namespace; the refusals it was told about, by code.
    #[derive(Clone, Default)]
    pub struct Store {
        /// Shared, so a test can change the policy under a running guard.
        pub policy: Arc<Mutex<Option<StoredPolicy>>>,
        pub denials: Arc<Mutex<Vec<String>>>,
    }

    impl Store {
        pub fn allowing(rules: &[&str], ports: &[u16]) -> Self {
            Self {
                policy: Arc::new(Mutex::new(Some(StoredPolicy {
                    rules: rules.iter().map(|r| (*r).to_owned()).collect(),
                    ports: ports.to_vec(),
                    allow_http: true,
                    updated_by: "test".to_owned(),
                    updated_at: time::OffsetDateTime::UNIX_EPOCH,
                }))),
                denials: Arc::default(),
            }
        }
    }

    impl sagat_application::tenant_boundary::BoundaryAudit for Store {
        async fn record_boundary_denial(
            &self,
            denial: &sagat_domain::audit::BoundaryDenial,
        ) -> Result<(), StoreError> {
            sagat_application::authz::NamespaceDirectory::record_denial(
                self,
                denial.tenant_record(),
            )
            .await
        }
    }

    impl sagat_application::authz::NamespaceDirectory for Store {
        async fn namespace_exists(&self, _: TenantId, _: NamespaceId) -> Result<bool, StoreError> {
            Ok(true)
        }
        async fn namespace_exists_outside(
            &self,
            _: TenantId,
            _: NamespaceId,
        ) -> Result<bool, StoreError> {
            Ok(false)
        }
        async fn record_denial(&self, audit: &AuditRecord) -> Result<(), StoreError> {
            self.denials.lock().unwrap().push(format!("{audit:?}"));
            Ok(())
        }
    }

    impl EgressStore for Store {
        async fn egress_policy(
            &self,
            _: TenantId,
            _: NamespaceId,
        ) -> Result<Option<StoredPolicy>, StoreError> {
            Ok(self.policy.lock().unwrap().clone())
        }
        async fn put_egress_policy(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &StoredPolicy,
            _: &AuditRecord,
        ) -> Result<(), StoreError> {
            Ok(())
        }
        async fn delete_egress_policy(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &AuditRecord,
        ) -> Result<bool, StoreError> {
            Ok(false)
        }
    }

    /// Answers each server by its host: the addresses given, or the failure given.
    #[derive(Clone, Default)]
    pub struct ByHost(
        pub std::collections::HashMap<String, Result<Vec<SocketAddr>, ResolveFailure>>,
    );

    impl BrokerGuard for ByHost {
        async fn resolve(
            &self,
            _: TenantId,
            _: NamespaceId,
            server: &Server,
        ) -> Result<Vec<SocketAddr>, ResolveFailure> {
            self.0
                .get(server.host())
                .cloned()
                .unwrap_or(Err(ResolveFailure::Network))
        }

        async fn admits(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
            _: &[SocketAddr],
        ) -> Result<(), ResolveFailure> {
            Ok(())
        }

        async fn permits(&self, _: TenantId, _: NamespaceId, _: &[Server]) -> bool {
            true
        }
    }

    /// Answers every resolution with `addresses` and counts them.
    pub struct Counting {
        pub addresses: Vec<SocketAddr>,
        pub calls: std::sync::atomic::AtomicUsize,
    }

    impl BrokerGuard for Counting {
        async fn resolve(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
        ) -> Result<Vec<SocketAddr>, ResolveFailure> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(self.addresses.clone())
        }

        async fn admits(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
            _: &[SocketAddr],
        ) -> Result<(), ResolveFailure> {
            Ok(())
        }

        async fn permits(&self, _: TenantId, _: NamespaceId, _: &[Server]) -> bool {
            true
        }
    }

    /// Answers the first resolution with `addresses` and refuses every later one: a policy that
    /// narrowed after the connection was made.
    pub struct Narrowing {
        addresses: Vec<SocketAddr>,
        calls: std::sync::atomic::AtomicUsize,
    }

    impl Narrowing {
        pub fn new(addresses: Vec<SocketAddr>) -> Self {
            Self {
                addresses,
                calls: std::sync::atomic::AtomicUsize::new(0),
            }
        }
    }

    impl BrokerGuard for Narrowing {
        async fn resolve(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
        ) -> Result<Vec<SocketAddr>, ResolveFailure> {
            if self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                Ok(self.addresses.clone())
            } else {
                Err(ResolveFailure::Denied)
            }
        }

        async fn admits(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
            _: &[SocketAddr],
        ) -> Result<(), ResolveFailure> {
            Err(ResolveFailure::Denied)
        }

        async fn permits(&self, _: TenantId, _: NamespaceId, _: &[Server]) -> bool {
            false
        }
    }

    /// Answers every server with `addresses`, as a DNS answer the attacker chose would, and
    /// permits everything: what is dialled must come from `resolve`, never from a second lookup.
    #[derive(Clone)]
    pub struct Answering(pub Vec<SocketAddr>);

    impl BrokerGuard for Answering {
        async fn resolve(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
        ) -> Result<Vec<SocketAddr>, ResolveFailure> {
            Ok(self.0.clone())
        }

        async fn admits(
            &self,
            _: TenantId,
            _: NamespaceId,
            _: &Server,
            _: &[SocketAddr],
        ) -> Result<(), ResolveFailure> {
            Ok(())
        }

        async fn permits(&self, _: TenantId, _: NamespaceId, _: &[Server]) -> bool {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(text: &str) -> Server {
        Server::parse(text).unwrap()
    }

    fn guard(store: &fakes::Store, platform: &[&str]) -> PolicyGuard<fakes::Store> {
        PolicyGuard::new(
            store.clone(),
            PlatformEndpoints::from_config(platform.iter().copied(), None),
        )
    }

    #[test]
    fn the_hosts_of_the_platform_are_read_from_its_urls() {
        assert_eq!(
            hosts_of(
                "postgres://sagat:p%40ss@DB-1.internal:5432,db-2.internal:5433/sagat?sslmode=require"
            ),
            ["db-1.internal", "db-2.internal"]
        );
        assert_eq!(
            hosts_of("nats://user:pw@nats-a:4222, tls://nats-b.:4222"),
            ["nats-a", "nats-b"]
        );
        assert_eq!(hosts_of("rediss://:secret@[fd00::7]:6380/0"), ["fd00::7"]);
        assert_eq!(hosts_of("https://minio.internal:9000"), ["minio.internal"]);
        assert_eq!(hosts_of("10.1.2.3"), ["10.1.2.3"]);
        assert!(hosts_of("").is_empty());
    }

    #[tokio::test]
    async fn a_platform_address_is_refused_even_when_the_policy_allows_it() {
        // The namespace allows the private network the platform's broker lives in.
        let store = fakes::Store::allowing(&["10.0.0.0/8"], &[4222, 6222]);
        let open = guard(&store, &[]);
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        // Control: without the platform's endpoints the policy alone lets it through.
        assert!(
            open.resolve(tenant, namespace, &server("10.1.2.3:4222"))
                .await
                .is_ok()
        );
        let guarded = guard(&store, &["nats://10.1.2.3:4222"]);
        assert_eq!(
            guarded
                .resolve(tenant, namespace, &server("10.1.2.3:4222"))
                .await,
            Err(ResolveFailure::Denied)
        );
        // On any port of that address, and through `permits`, which the Kafka paths use.
        assert_eq!(
            guarded
                .resolve(tenant, namespace, &server("10.1.2.3:6222"))
                .await,
            Err(ResolveFailure::Denied)
        );
        assert!(
            !guarded
                .permits(
                    tenant,
                    namespace,
                    &[server("10.9.9.9:4222"), server("kafka://10.1.2.3:4222")]
                )
                .await
        );
        // Another address of the same network is still the namespace's to reach.
        assert!(
            guarded
                .resolve(tenant, namespace, &server("10.9.9.9:4222"))
                .await
                .is_ok()
        );
        assert!(
            !store.denials.lock().unwrap().is_empty(),
            "the refusal is audited"
        );
    }

    #[test]
    fn a_database_host_given_as_a_query_parameter_is_a_platform_host() {
        assert_eq!(
            hosts_of("postgres:///sagat?host=db.internal&sslmode=require"),
            ["db.internal"]
        );
        assert_eq!(
            hosts_of("postgresql://u@/sagat?hostaddr=10.1.2.3&host=/var/run/postgresql"),
            ["10.1.2.3"]
        );
    }

    #[tokio::test]
    async fn a_platform_address_is_refused_in_its_nat64_and_6to4_forms() {
        // The platform's broker is at 10.1.2.3; the namespace allows the network it lives in.
        let store = fakes::Store::allowing(&["10.0.0.0/8"], &[4222]);
        let guarded = guard(&store, &["nats://10.1.2.3:4222"]);
        for disguised in ["[64:ff9b::a01:203]:4222", "[2002:a01:203::1]:4222"] {
            assert_eq!(
                guarded
                    .resolve(
                        TenantId::generate(),
                        NamespaceId::generate(),
                        &server(disguised)
                    )
                    .await,
                Err(ResolveFailure::Denied),
                "{disguised}"
            );
        }
    }

    fn answering(
        found: Vec<IpAddr>,
        gate: Arc<tokio::sync::Semaphore>,
    ) -> impl Fn(String) -> Pin<Box<dyn Future<Output = Vec<IpAddr>> + Send>> + Send + Sync + 'static
    {
        move |_| {
            let (found, gate) = (found.clone(), Arc::clone(&gate));
            Box::pin(async move {
                let _held = gate.acquire().await;
                found
            })
        }
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[tokio::test]
    async fn a_slow_or_cancelled_refresh_holds_no_check_and_its_answer_is_kept() {
        // The resolver answers only when the test lets it.
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let endpoints = PlatformEndpoints::with_lookup(
            &["https://store.internal:9000"],
            answering(vec![ip("10.7.7.7")], Arc::clone(&gate)),
            Duration::from_millis(50),
        );
        let mut refreshed = endpoints.0.refreshed.subscribe();
        // A publish whose deadline passes while the platform's names are looked up.
        assert!(
            tokio::time::timeout(Duration::from_millis(10), endpoints.view())
                .await
                .is_err()
        );
        // The next check is not held behind that lookup: it goes on with what is known.
        let known = tokio::time::timeout(Duration::from_secs(5), endpoints.view())
            .await
            .expect("a check waited for a lookup that does not answer");
        assert!(!known.contains(ip("10.7.7.7")));
        assert!(!known.complete);
        // The lookup carries on, and its answer is kept.
        gate.add_permits(1);
        tokio::time::timeout(Duration::from_secs(5), refreshed.wait_for(|n| *n > 0))
            .await
            .expect("the refresh never finished")
            .unwrap();
        let known = endpoints.view().await;
        assert!(known.contains(ip("10.7.7.7")) && known.complete);
    }

    /// A lookup that answers each call with the next of `answers` (the last one again and again),
    /// and counts its calls; one that panics when the answer is `None`.
    fn sequence(
        answers: Vec<Option<Vec<IpAddr>>>,
        calls: Arc<std::sync::atomic::AtomicUsize>,
    ) -> impl Fn(String) -> Pin<Box<dyn Future<Output = Vec<IpAddr>> + Send>> + Send + Sync + 'static
    {
        move |_| {
            let call = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let answer = answers[call.min(answers.len() - 1)].clone();
            Box::pin(async move { answer.expect("a lookup that fails badly") })
        }
    }

    #[tokio::test]
    async fn every_address_a_platform_name_resolves_to_is_refused_until_it_no_longer_does() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        // A load balancer in front of the platform's broker, with a public address that later moves.
        let endpoints = PlatformEndpoints::with_lookup(
            &["nats://broker.platform.example:4222"],
            sequence(
                vec![Some(vec![ip("8.8.8.8")]), Some(vec![ip("9.9.9.9")])],
                Arc::clone(&calls),
            ),
            Duration::from_secs(5),
        )
        .refreshing_every(Duration::ZERO);
        let store = fakes::Store::allowing(&["8.8.8.8/32", "9.9.9.9/32"], &[4222]);
        let guarded = PolicyGuard::new(store, endpoints.clone());
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        assert_eq!(
            guarded
                .resolve(tenant, namespace, &server("8.8.8.8:4222"))
                .await,
            Err(ResolveFailure::Denied),
            "a public address of a platform name is the platform's"
        );
        // The next refresh no longer answers it: it is replaced, not kept for ever.
        let mut refreshed = endpoints.0.refreshed.subscribe();
        let seen = *refreshed.borrow_and_update();
        let _ = endpoints.view().await;
        tokio::time::timeout(
            Duration::from_secs(5),
            refreshed.wait_for(|count| *count > seen),
        )
        .await
        .expect("the second refresh never finished")
        .unwrap();
        let now = endpoints.0.resolved.lock().unwrap().by_name.clone();
        assert_eq!(
            now.values().flatten().copied().collect::<Vec<_>>(),
            vec![ip("9.9.9.9")]
        );
    }

    #[tokio::test]
    async fn a_check_before_the_platforms_first_answer_refuses_a_private_destination_only() {
        // The platform's names do not answer within the first wait.
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let endpoints = PlatformEndpoints::with_lookup(
            &["nats://nats.platform.internal:4222"],
            answering(vec![ip("10.7.7.7")], gate),
            Duration::from_millis(50),
        );
        let store = fakes::Store::allowing(&["10.0.0.0/8", "8.8.8.8/32"], &[4222]);
        let guarded = PolicyGuard::new(store, endpoints);
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        // 10.9.9.9 may be the platform's broker: nobody knows yet. Retry later.
        assert_eq!(
            guarded
                .resolve(tenant, namespace, &server("10.9.9.9:4222"))
                .await,
            Err(ResolveFailure::Network)
        );
        assert!(
            guarded
                .resolve(tenant, namespace, &server("8.8.8.8:4222"))
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn a_failed_first_refresh_keeps_refusing_private_destinations() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        // The first lookup panics (the refresh must still be tried again), the others find nothing.
        let endpoints = PlatformEndpoints::with_lookup(
            &["nats://nats.platform.internal:4222"],
            sequence(vec![None, Some(Vec::new())], Arc::clone(&calls)),
            Duration::from_secs(5),
        )
        .refreshing_every(Duration::ZERO);
        let mut refreshed = endpoints.0.refreshed.subscribe();
        let store = fakes::Store::allowing(&["10.0.0.0/8"], &[4222]);
        let guarded = PolicyGuard::new(store, endpoints);
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        for _ in 0..3 {
            assert_eq!(
                guarded
                    .resolve(tenant, namespace, &server("10.9.9.9:4222"))
                    .await,
                Err(ResolveFailure::Network)
            );
        }
        // The refresh after the one that panicked ends too.
        tokio::time::timeout(
            Duration::from_secs(5),
            refreshed.wait_for(|count| *count >= 2),
        )
        .await
        .expect("a refresh that panicked stopped the refreshes")
        .unwrap();
        assert!(calls.load(std::sync::atomic::Ordering::SeqCst) >= 2);
    }

    #[tokio::test]
    async fn a_platform_address_is_refused_in_its_ipv6_mapped_form() {
        let store = fakes::Store::allowing(&["10.0.0.0/8", "::ffff:10.0.0.0/104"], &[4222]);
        let guarded = guard(&store, &["postgres://u@10.1.2.3:5432/db"]);
        assert_eq!(
            guarded
                .resolve(
                    TenantId::generate(),
                    NamespaceId::generate(),
                    &server("[::ffff:10.1.2.3]:4222")
                )
                .await,
            Err(ResolveFailure::Denied)
        );
    }

    #[tokio::test]
    async fn a_platform_name_is_refused_before_it_is_resolved() {
        // The namespace allows the very name the platform's broker is configured with.
        let store = fakes::Store::allowing(&["nats.sagat.svc"], &[4222]);
        let guarded = guard(&store, &["nats://NATS.sagat.svc.:4222"]);
        assert_eq!(
            guarded
                .resolve(
                    TenantId::generate(),
                    NamespaceId::generate(),
                    &server("tls://nats.sagat.svc:4222")
                )
                .await,
            Err(ResolveFailure::Denied)
        );
    }
}
