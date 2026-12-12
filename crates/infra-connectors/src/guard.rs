//! The egress policy for brokers a library connects to by itself.
//!
//! An HTTP request goes through the guarded client, which checks every address it connects to. A
//! NATS, Kafka or Redis client library opens its own sockets, so the policy is applied before it
//! does: the broker's name must be allowed, and every address it resolves to must be one the policy
//! allows (loopback, link-local, metadata and the like never are).
//!
//! What the guard checked is what is dialled. [`BrokerGuard::resolve`] resolves a name once and
//! returns the addresses it checked; the NATS and Redis clients connect to exactly those addresses
//! (the host name is kept for TLS verification), so a second answer of the DNS cannot send them
//! elsewhere, and the NATS client ignores the servers a server advertises (`connect_urls`).
//!
//! The platform's own services (its broker, its database, its other stores, as far as the process
//! is configured with them: [`PlatformEndpoints`]) are refused whatever the policy of the namespace
//! says, by name and by address, for every broker kind. Addresses the process does not know (the
//! other members of the platform's NATS cluster, a pod address behind a service) are not covered:
//! the network of the engine must still be restricted.
//!
//! Limit (G76): Kafka. The bootstrap servers are checked here, platform addresses included, but
//! the Kafka library resolves their names again when it connects, and then connects to the brokers
//! the cluster advertises (its advertised listeners), which nobody checks. A tenant's Kafka cluster
//! can therefore lead the library to any address the engine can reach; the default policy of a
//! namespace, which allows nothing, and a restricted network of the engine are what stand in the way.

use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use sagat_application::clock::SystemClock;
use sagat_application::egress::{EgressService, EgressStore};
use sagat_domain::connectors::Server;
use sagat_domain::egress::Denial;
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
/// The most addresses kept for one name of the platform; past it the last answer replaces them.
const PLATFORM_ADDRESSES_PER_NAME: usize = 64;

/// The platform's own services, which no namespace may reach through a broker connection.
///
/// Built from the URLs the process is configured with (database, internal broker, object store,
/// telemetry collector). Literal addresses are kept as given; names are refused as names and their
/// addresses, looked up again at most every 30 seconds, are refused as addresses. An address once
/// known stays refused for the life of the process (bounded per name). A name that cannot be
/// resolved is still refused by name, with the addresses it last had.
#[derive(Clone, Default)]
pub struct PlatformEndpoints(Arc<Endpoints>);

#[derive(Default)]
struct Endpoints {
    /// Lower case, without a trailing dot.
    names: Vec<String>,
    addresses: Vec<IpAddr>,
    resolved: tokio::sync::Mutex<Resolved>,
}

#[derive(Default)]
struct Resolved {
    at: Option<tokio::time::Instant>,
    by_name: HashMap<String, Vec<IpAddr>>,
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
    /// accepted) and of the internal Redis transport, if one is configured.
    #[must_use]
    pub fn from_config<'a>(
        urls: impl IntoIterator<Item = &'a str>,
        redis: Option<&'a RedisConfig>,
    ) -> Self {
        let mut names = Vec::new();
        let mut addresses = Vec::new();
        for url in urls.into_iter().chain(redis.map(RedisConfig::url)) {
            for host in hosts_of(url) {
                match host.parse::<IpAddr>() {
                    Ok(address) => addresses.push(address.to_canonical()),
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
            resolved: tokio::sync::Mutex::default(),
        }))
    }

    /// Whether nothing is known of the platform (a guard built for a test).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.names.is_empty() && self.0.addresses.is_empty()
    }

    /// Whether `host` is one of the platform's names.
    fn names(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.0.names.contains(&host)
    }

    /// Every address known to be the platform's: the literal ones and those its names resolve to.
    async fn addresses(&self) -> Vec<IpAddr> {
        let mut known = self.0.addresses.clone();
        if self.0.names.is_empty() {
            return known;
        }
        let mut resolved = self.0.resolved.lock().await;
        if resolved
            .at
            .is_none_or(|at| at.elapsed() >= PLATFORM_REFRESH)
        {
            for name in &self.0.names {
                let found: Vec<IpAddr> = match tokio::net::lookup_host((name.as_str(), 0)).await {
                    Ok(found) => found.map(|a| a.ip().to_canonical()).collect(),
                    Err(_) => Vec::new(),
                };
                if found.is_empty() {
                    // The name itself is still refused; what it resolved to before stays refused.
                    tracing::warn!("a host of the platform's own services could not be resolved");
                    continue;
                }
                let entry = resolved.by_name.entry(name.clone()).or_default();
                if entry.len() + found.len() > PLATFORM_ADDRESSES_PER_NAME {
                    entry.clear();
                }
                for address in found {
                    if !entry.contains(&address) {
                        entry.push(address);
                    }
                }
            }
            resolved.at = Some(tokio::time::Instant::now());
        }
        known.extend(resolved.by_name.values().flatten().copied());
        known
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
        let addresses: Vec<_> = tokio::net::lookup_host((server.host(), server.port()))
            .await
            .map_err(|_| ResolveFailure::Network)?
            .collect();
        if addresses.is_empty() {
            return Err(ResolveFailure::Network);
        }
        let platform = self.platform.addresses().await;
        for address in &addresses {
            let denial = match policy.check_address(address.ip()) {
                Err(denial) => Some(denial),
                Ok(()) if platform.contains(&address.ip().to_canonical()) => {
                    Some(Denial::NotAllowlisted)
                }
                Ok(()) => None,
            };
            if let Some(denial) = denial {
                self.egress
                    .record_denial(tenant, namespace, &server.destination(), denial)
                    .await;
                return Err(ResolveFailure::Denied);
            }
        }
        Ok(addresses)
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
        pub policy: Option<StoredPolicy>,
        pub denials: Arc<Mutex<Vec<String>>>,
    }

    impl Store {
        pub fn allowing(rules: &[&str], ports: &[u16]) -> Self {
            Self {
                policy: Some(StoredPolicy {
                    rules: rules.iter().map(|r| (*r).to_owned()).collect(),
                    ports: ports.to_vec(),
                    allow_http: true,
                    updated_by: "test".to_owned(),
                    updated_at: time::OffsetDateTime::UNIX_EPOCH,
                }),
                denials: Arc::default(),
            }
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
            Ok(self.policy.clone())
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
