//! The NATS JetStream consumer (`FR-004-005`).
//!
//! A durable pull consumer with explicit acknowledgements: a message is acknowledged after the
//! event it became is in the inbox, and left to be delivered again (after a pause) otherwise. The
//! stream keeps the position, so the platform keeps none.

use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use async_nats::jetstream::{self, AckKind, consumer::AckPolicy, consumer::pull};
use async_nats::{ConnectOptions, ServerAddr};
use futures_util::StreamExt as _;
use sagat_application::connectors::{ConnectorRuntime, RawMessage};
use sagat_domain::connectors::{ConnectorSettings, Server};
use sagat_domain::identity::{NamespaceId, TenantId};
use tokio::sync::watch;

use crate::credentials::Credentials;
use crate::guard::{BrokerGuard, ResolveFailure};
use crate::ingest::{Ingest, Outcome, Pacer};

/// Why a consumer stopped reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stopped {
    /// It was told to.
    Asked,
    /// It failed, with a class of failure to show (never the broker's words).
    Failed(&'static str),
}

/// How long a message that could not be taken is left before the broker offers it again.
const RETRY: Duration = Duration::from_secs(5);
/// How long the server waits for an acknowledgement before it offers a message again.
const ACK_WAIT: Duration = Duration::from_secs(30);

/// Whether the credentials contain something that must not cross a connection nobody encrypts.
/// (A `.creds` file signs a challenge of the server and sends no secret.)
pub(crate) fn sends_a_secret(credentials: &Credentials) -> bool {
    credentials.text("creds").is_none()
        && (credentials.text("token").is_some()
            || (credentials.text("user").is_some() && credentials.text("password").is_some()))
}

pub(crate) fn options(credentials: &Credentials) -> Result<ConnectOptions, &'static str> {
    let options = ConnectOptions::new().name("sagat-octopus-orchestrator");
    if let Some(creds) = credentials.text("creds") {
        return options
            .credentials(creds)
            .map_err(|_| "the NATS credentials file is not valid");
    }
    if let Some(token) = credentials.text("token") {
        return Ok(options.token(token.to_owned()));
    }
    if let (Some(user), Some(password)) = (credentials.text("user"), credentials.text("password")) {
        return Ok(options.user_and_password(user.to_owned(), password.to_owned()));
    }
    Ok(options)
}

/// The servers of a connection with the addresses the guard checked for each.
pub(crate) type Checked = Vec<(Server, Vec<SocketAddr>)>;

/// Reconnection attempts of a consumer before it stops: about a second against an address that
/// refuses connections, up to about a minute against one that drops them (each attempt may wait
/// the library's five-second connection timeout). The library counts attempts since the last
/// connection that succeeded, so a server that keeps accepting and dropping is caught by
/// [`recheck`] instead.
const CONSUMER_RECONNECTS: usize = 10;

/// The most addresses of one server name that are dialled (a DNS answer cannot multiply sockets).
const ADDRESSES_PER_SERVER: usize = 8;

/// Resolves every server once, through the guard: what it returns is all the client may dial. A
/// server that is refused fails the connection; one whose name does not resolve is left out, as
/// long as another one resolved.
pub(crate) async fn check<G: BrokerGuard>(
    guard: &G,
    tenant: TenantId,
    namespace: NamespaceId,
    servers: &[Server],
) -> Result<Checked, ResolveFailure> {
    let mut checked = Vec::with_capacity(servers.len());
    for server in servers {
        match guard.resolve(tenant, namespace, server).await {
            Ok(addresses) => checked.push((server.clone(), addresses)),
            // A name that does not resolve is skipped, as the client skipped it before.
            Err(ResolveFailure::Network) => {}
            Err(ResolveFailure::Denied) => return Err(ResolveFailure::Denied),
        }
    }
    if checked.is_empty() {
        return Err(ResolveFailure::Network);
    }
    Ok(checked)
}

/// The options and the server list that dial only the checked addresses: each address as a server
/// of its own (the host name kept for TLS verification), in the order given, and none of the
/// servers a server advertises.
pub(crate) fn pin(
    options: ConnectOptions,
    checked: &[(Server, Vec<SocketAddr>)],
) -> Result<(ConnectOptions, Vec<ServerAddr>), &'static str> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    #[expect(
        deprecated,
        reason = "Keep the ring provider selected for this transport"
    )]
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|_| "the TLS configuration cannot be built")?
    .dangerous()
    .with_custom_certificate_verifier(Arc::new(verifier(checked, roots)?))
    .with_no_client_auth();
    let options = options
        .ignore_discovered_servers()
        .retain_servers_order()
        .tls_client_config(tls);
    // A custom verifier otherwise requires TLS for the entire pool. Keep the scheme of
    // each pinned address. Both callers reject secret-bearing auth on a non-TLS address.
    let options = if checked.iter().any(|(server, _)| !server.tls()) {
        options.tls_optional()
    } else {
        options
    };
    let mut addresses: Vec<ServerAddr> = Vec::new();
    for (server, resolved) in checked {
        for address in resolved.iter().take(ADDRESSES_PER_SERVER) {
            let scheme = if server.tls() { "tls" } else { "nats" };
            let address: ServerAddr = format!("{scheme}://{address}")
                .parse()
                .map_err(|_| "a NATS server address is not valid")?;
            if !addresses.contains(&address) {
                addresses.push(address);
            }
        }
    }
    if addresses.is_empty() {
        return Err("the NATS servers have no address");
    }
    Ok((options, addresses))
}

/// The options of a consumer: a lost connection that cannot be had again within a few attempts
/// ends the consumer, so the supervisor starts it again, through the guard and its current policy.
pub(crate) fn consumer_options(options: ConnectOptions) -> ConnectOptions {
    options.max_reconnects(CONSUMER_RECONNECTS)
}

/// Counts the connections the client makes in `connected`, for [`recheck`]. A count, not a queue:
/// reconnections that come faster than they are checked collapse into one.
pub(crate) fn reconnections(
    options: ConnectOptions,
    connected: tokio::sync::watch::Sender<u64>,
) -> ConnectOptions {
    options.event_callback(move |event| {
        let connected = connected.clone();
        async move {
            if matches!(event, async_nats::Event::Connected) {
                connected.send_modify(|count| *count += 1);
            }
        }
    })
}

/// How often a consumer's servers are checked again while its connection lasts.
const RECHECK_EVERY: Duration = Duration::from_secs(60);
/// The least time between two checks of a consumer, however often it reconnects.
const RECHECK_GAP: Duration = Duration::from_secs(1);
/// How long the lookups of one check may take.
const RECHECK_LOOKUP_TIMEOUT: Duration = Duration::from_secs(5);

/// Resolves, with the reason, when the servers of a running consumer may no longer be read.
///
/// The consumer is checked again on its (re)connections, at most once a second, and every `every`:
/// the addresses it dialled (`dialled`, what [`check`] returned when it started) are judged again as
/// they are, with no lookup, against the current policy and the platform's addresses; then its
/// names are resolved again, and it stops when one is refused or a server that resolves no longer
/// resolves to every address of it that was dialled. A name that fails to resolve is not by itself
/// a reason to stop: its dialled addresses are what is judged.
pub(crate) async fn recheck<G: BrokerGuard>(
    guard: &G,
    tenant: TenantId,
    namespace: NamespaceId,
    servers: &[Server],
    dialled: &[(Server, Vec<SocketAddr>)],
    mut connected: tokio::sync::watch::Receiver<u64>,
    every: Duration,
) -> &'static str {
    const REFUSED: &str =
        "the egress policy of the namespace no longer allows a broker of the connector";
    let mut timer = tokio::time::interval_at(tokio::time::Instant::now() + every, every);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut client_gone = false;
    let mut last: Option<tokio::time::Instant> = None;
    loop {
        tokio::select! {
            _ = timer.tick() => {}
            changed = connected.changed(), if !client_gone => {
                if changed.is_err() {
                    // The client is gone: only the timer is left.
                    client_gone = true;
                    continue;
                }
            }
        }
        if let Some(at) = last {
            tokio::time::sleep_until(at + RECHECK_GAP).await;
        }
        // Whatever reconnected meanwhile is covered by this check.
        connected.borrow_and_update();
        last = Some(tokio::time::Instant::now());
        for (server, addresses) in dialled {
            let addresses = &addresses[..addresses.len().min(ADDRESSES_PER_SERVER)];
            if guard.admits(tenant, namespace, server, addresses).await
                == Err(ResolveFailure::Denied)
            {
                return REFUSED;
            }
        }
        match tokio::time::timeout(
            RECHECK_LOOKUP_TIMEOUT,
            check(guard, tenant, namespace, servers),
        )
        .await
        {
            Ok(Err(ResolveFailure::Denied)) => return REFUSED,
            // A lookup that fails or takes too long now is tried again at the next turn.
            Err(_) | Ok(Err(ResolveFailure::Network)) => {}
            Ok(Ok(now)) => {
                let moved = dialled.iter().any(|(server, before)| {
                    now.iter()
                        .find(|(again, _)| again == server)
                        .is_some_and(|(_, addresses)| {
                            before
                                .iter()
                                .take(ADDRESSES_PER_SERVER)
                                .any(|address| !addresses.contains(address))
                        })
                });
                if moved {
                    return "the NATS servers no longer resolve to the addresses that were dialled";
                }
            }
        }
    }
}

/// Verifies a server's certificate against the names the tenant configured for the address that
/// was dialled: the client connects to an address, and the certificate must still be valid for the
/// host name the guard resolved, not for the address.
#[derive(Debug)]
struct PinnedNames {
    names: HashMap<IpAddr, Vec<String>>,
    inner: Arc<rustls::client::WebPkiServerVerifier>,
}

impl rustls::client::danger::ServerCertVerifier for PinnedNames {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        intermediates: &[rustls::pki_types::CertificateDer<'_>],
        server_name: &rustls::pki_types::ServerName<'_>,
        ocsp_response: &[u8],
        now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        let rustls::pki_types::ServerName::IpAddress(dialled) = server_name else {
            // Only addresses are dialled; a name is verified as itself.
            return self.inner.verify_server_cert(
                end_entity,
                intermediates,
                server_name,
                ocsp_response,
                now,
            );
        };
        let mut refusal =
            rustls::Error::InvalidCertificate(rustls::CertificateError::NotValidForName);
        for name in self
            .names
            .get(&IpAddr::from(*dialled))
            .into_iter()
            .flatten()
        {
            let Ok(name) = rustls::pki_types::ServerName::try_from(name.as_str()) else {
                continue;
            };
            match self.inner.verify_server_cert(
                end_entity,
                intermediates,
                &name,
                ocsp_response,
                now,
            ) {
                Ok(verified) => return Ok(verified),
                Err(error) => refusal = error,
            }
        }
        Err(refusal)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

/// The verifier of a pinned connection, trusting `roots`.
fn verifier(
    checked: &[(Server, Vec<SocketAddr>)],
    roots: rustls::RootCertStore,
) -> Result<PinnedNames, &'static str> {
    #[expect(
        deprecated,
        reason = "Keep the ring provider selected for this transport"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let inner =
        rustls::client::WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .map_err(|_| "the TLS trust store cannot be used")?;
    let mut names: HashMap<IpAddr, Vec<String>> = HashMap::new();
    for (server, addresses) in checked {
        for address in addresses {
            let entry = names.entry(address.ip()).or_default();
            if !entry.iter().any(|name| name == server.host()) {
                entry.push(server.host().to_owned());
            }
        }
    }
    Ok(PinnedNames { names, inner })
}

/// Reads the stream until told to stop or until something fails.
pub async fn run<R: ConnectorRuntime, G: BrokerGuard>(
    ingest: Arc<Ingest<R>>,
    guard: &G,
    credentials: Credentials,
    mut stop: watch::Receiver<bool>,
) -> Stopped {
    let connector = ingest.connector();
    let ConnectorSettings::Nats {
        servers,
        stream,
        consumer,
        filter_subject,
    } = &connector.settings
    else {
        return Stopped::Failed("the connector is not a NATS connector");
    };
    if sends_a_secret(&credentials) && !servers.iter().all(sagat_domain::connectors::Server::tls) {
        return Stopped::Failed(
            "credentials are not sent to a server without TLS (use a tls:// address)",
        );
    }
    let options = match options(&credentials) {
        Ok(options) => options,
        Err(why) => return Stopped::Failed(why),
    };
    let checked = match check(guard, connector.tenant_id, connector.namespace_id, servers).await {
        Ok(checked) => checked,
        Err(ResolveFailure::Denied) => {
            return Stopped::Failed(
                "the egress policy of the namespace does not allow a broker of the connector",
            );
        }
        Err(ResolveFailure::Network) => {
            return Stopped::Failed("the NATS server names could not be resolved");
        }
    };
    let (connected_tx, connected) = tokio::sync::watch::channel(0);
    let options = reconnections(consumer_options(options), connected_tx);
    let (options, addresses) = match pin(options, &checked) {
        Ok(pinned) => pinned,
        Err(why) => return Stopped::Failed(why),
    };
    let rechecking = recheck(
        guard,
        connector.tenant_id,
        connector.namespace_id,
        servers,
        &checked,
        connected,
        RECHECK_EVERY,
    );
    tokio::pin!(rechecking);
    let Ok(client) = options.connect(addresses).await else {
        return Stopped::Failed("could not connect to the NATS servers");
    };
    let context = jetstream::new(client);
    let Ok(stream) = context.get_stream(stream.clone()).await else {
        return Stopped::Failed("the NATS stream does not exist or may not be read");
    };
    // What the server may have delivered and not heard back about is bounded by what this reader
    // can take in half of the time it has to answer, at its pace: messages prefetched faster than
    // they are taken would otherwise outlast the acknowledgement wait and be offered a second time.
    let in_flight = i64::from(connector.rate_per_second)
        .saturating_mul(ACK_WAIT.as_secs() as i64 / 2)
        .clamp(10, 1_000);
    let config = pull::Config {
        durable_name: Some(consumer.clone()),
        filter_subject: filter_subject.clone().unwrap_or_default(),
        ack_policy: AckPolicy::Explicit,
        ack_wait: ACK_WAIT,
        max_ack_pending: in_flight,
        ..pull::Config::default()
    };
    let Ok(consumer) = stream.get_or_create_consumer(consumer, config).await else {
        return Stopped::Failed("could not create the NATS consumer");
    };
    let Ok(mut messages) = consumer
        .stream()
        .max_messages_per_batch(usize::try_from(in_flight).unwrap_or(10))
        .messages()
        .await
    else {
        return Stopped::Failed("could not start reading the NATS consumer");
    };
    let mut pacer = Pacer::new(connector.rate_per_second);
    let stream_name = stream.cached_info().config.name.clone();
    loop {
        let next = tokio::select! {
            () = crate::supervisor::stopped(&mut stop) => {
                ingest.flush(true).await;
                return Stopped::Asked;
            }
            // Quiet: write down what has been read.
            () = tokio::time::sleep(Duration::from_secs(1)) => {
                ingest.flush(false).await;
                continue;
            }
            // The servers are no longer allowed (the policy narrowed, the name moved).
            why = &mut rechecking => {
                ingest.flush(true).await;
                return Stopped::Failed(why);
            }
            next = messages.next() => next,
        };
        let Some(Ok(message)) = next else {
            return Stopped::Failed("the NATS connection was lost");
        };
        pacer.wait().await;
        let sequence = message
            .info()
            .map(|i| i.stream_sequence)
            .unwrap_or_default();
        let position = format!("{stream_name}:{sequence}");
        let headers: BTreeMap<String, String> = message
            .headers
            .as_ref()
            .map(|h| {
                h.iter()
                    .filter_map(|(name, values)| {
                        values
                            .iter()
                            .next()
                            .map(|v| (name.to_string(), v.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The id the publisher gave the message, so a message published twice is one event.
        let fallback_id = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("nats-msg-id"))
            .map_or_else(|| position.clone(), |(_, v)| v.clone());
        let raw = RawMessage {
            position,
            fallback_id,
            headers,
            body: message.payload.to_vec(),
        };
        let outcome = ingest.ingest(&raw, None).await;
        let acknowledged = if outcome.done() {
            message.ack().await
        } else {
            message.ack_with(AckKind::Nak(Some(RETRY))).await
        };
        if acknowledged.is_err() {
            // The server did not hear: it offers the message again, and the inbox knows it.
            tracing::warn!(connector = %ingest.connector().id, "a NATS acknowledgement was not delivered");
        }
        if matches!(outcome, Outcome::Superseded) {
            return Stopped::Failed("another consumer reads this stream");
        }
    }
}

#[cfg(test)]
mod tests {
    use async_nats::{ClientError, Event};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};

    use super::*;
    use crate::guard::fakes;

    fn server(text: &str) -> Server {
        Server::parse(text).unwrap()
    }

    /// As [`signed_for`], with a certificate for the first name that expired in 2001.
    fn signed_with_expired(
        names: &[&str],
    ) -> (
        rustls::RootCertStore,
        Vec<rustls::pki_types::CertificateDer<'static>>,
        rustls::pki_types::CertificateDer<'static>,
    ) {
        let (ca, roots) = authority();
        let certificates = names.iter().map(|name| leaf(name, &ca, None)).collect();
        let expired = leaf(
            names[0],
            &ca,
            // 2000-01-01 to 2001-01-01.
            Some((
                time::OffsetDateTime::from_unix_timestamp(946_684_800).unwrap(),
                time::OffsetDateTime::from_unix_timestamp(978_307_200).unwrap(),
            )),
        );
        (roots, certificates, expired)
    }

    fn authority() -> (
        rcgen::CertifiedIssuer<'static, rcgen::KeyPair>,
        rustls::RootCertStore,
    ) {
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let ca = rcgen::CertifiedIssuer::self_signed(ca, ca_key).unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(ca.der().clone()).unwrap();
        (ca, roots)
    }

    fn leaf(
        name: &str,
        ca: &rcgen::Issuer<'_, rcgen::KeyPair>,
        validity: Option<(time::OffsetDateTime, time::OffsetDateTime)>,
    ) -> rustls::pki_types::CertificateDer<'static> {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec![name.to_owned()]).unwrap();
        if let Some((not_before, not_after)) = validity {
            params.not_before = not_before;
            params.not_after = not_after;
        }
        params.signed_by(&key, ca).unwrap().der().clone()
    }

    /// A certificate authority, and a certificate it signed for each of `names`.
    fn signed_for(
        names: &[&str],
    ) -> (
        rustls::RootCertStore,
        Vec<rustls::pki_types::CertificateDer<'static>>,
    ) {
        let (ca, roots) = authority();
        let certificates = names.iter().map(|name| leaf(name, &ca, None)).collect();
        (roots, certificates)
    }

    #[test]
    fn a_certificate_is_verified_against_the_name_and_not_the_address_dialled() {
        use rustls::client::danger::ServerCertVerifier as _;
        use rustls::pki_types::{ServerName, UnixTime};
        let (roots, certificates, expired) =
            signed_with_expired(&["broker.example.com", "other.example.com"]);
        let dialled: SocketAddr = "203.0.113.7:4222".parse().unwrap();
        let verifier = verifier(
            &[(server("tls://broker.example.com:4222"), vec![dialled])],
            roots,
        )
        .unwrap();
        // What the client asks about: the address it connected to.
        let address = ServerName::from(dialled.ip());
        let verify = |certificate, name: &ServerName<'_>| {
            verifier.verify_server_cert(certificate, &[], name, &[], UnixTime::now())
        };
        assert!(
            verify(&certificates[0], &address).is_ok(),
            "valid for the name the tenant configured"
        );
        // A certificate for another name, from the same authority, is refused.
        assert!(verify(&certificates[1], &address).is_err());
        // So is any certificate at an address the guard did not resolve the name to.
        let stranger = ServerName::from("198.51.100.1".parse::<IpAddr>().unwrap());
        assert!(verify(&certificates[0], &stranger).is_err());
        // A certificate for the right name from an authority nobody trusts is refused.
        let (_, foreign) = signed_for(&["broker.example.com"]);
        assert!(verify(&foreign[0], &address).is_err());
        // So is one for the right name, from the trusted authority, that has expired.
        assert!(verify(&expired, &address).is_err());
    }

    /// Plays a NATS server for one connection: says INFO (advertising `connect_urls`), waits for
    /// the client's PING and answers PONG.
    async fn handshake(socket: &mut TcpStream, connect_urls: &[String]) {
        let info = serde_json::json!({
            "server_id": "fake",
            "version": "2.10.0",
            "proto": 1,
            "max_payload": 1_048_576,
            "connect_urls": connect_urls,
        });
        socket
            .write_all(format!("INFO {info}\r\n").as_bytes())
            .await
            .unwrap();
        let mut seen = Vec::new();
        let mut buffer = [0_u8; 1024];
        while !String::from_utf8_lossy(&seen).contains("PING\r\n") {
            let read = socket.read(&mut buffer).await.unwrap();
            assert!(read > 0, "the client hung up during the handshake");
            seen.extend_from_slice(&buffer[..read]);
        }
        assert!(seen.starts_with(b"CONNECT "));
        socket.write_all(b"PONG\r\n").await.unwrap();
    }

    #[tokio::test]
    async fn the_client_dials_the_address_the_guard_checked_and_never_the_name_again() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        // The guard's one answer for a name no resolver knows: a second lookup would find nothing.
        let guard = fakes::Answering(vec![listener.local_addr().unwrap()]);
        let checked = check(
            &guard,
            TenantId::generate(),
            NamespaceId::generate(),
            &[server("nats.invalid:4222")],
        )
        .await
        .unwrap();
        let (options, addresses) = pin(ConnectOptions::new(), &checked).unwrap();
        let connecting = tokio::spawn(options.connect(addresses));
        tokio::select! {
            accepted = listener.accept() => { accepted.unwrap(); }
            result = connecting => panic!(
                "the client gave up without dialling the checked address: {:?}",
                result.map(|r| r.map(|_| ()))
            ),
        }
    }

    async fn expect_no_plaintext_connect(listener: &TcpListener) {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket
            .write_all(b"INFO {\"server_id\":\"plain\",\"proto\":1}\r\n")
            .await
            .unwrap();
        assert_eq!(socket.read(&mut [0]).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_mixed_pool_keeps_the_transport_of_each_address() {
        let secure = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let plain = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (options, addresses) = pin(
            ConnectOptions::new(),
            &[
                (
                    server("tls://secure.example.com:4222"),
                    vec![secure.local_addr().unwrap()],
                ),
                (
                    server("nats://plain.example.com:4222"),
                    vec![plain.local_addr().unwrap()],
                ),
            ],
        )
        .unwrap();
        let serving = async {
            expect_no_plaintext_connect(&secure).await;
            let (mut socket, _) = plain.accept().await.unwrap();
            handshake(&mut socket, &[]).await;
            socket
        };
        tokio::time::timeout(Duration::from_secs(10), async {
            let (_, connected) = tokio::join!(serving, options.connect(addresses));
            connected.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn a_tls_address_rejects_a_plain_server_before_sending_connect() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (options, addresses) = pin(
            ConnectOptions::new(),
            &[(
                server("tls://broker.example.com:4222"),
                vec![listener.local_addr().unwrap()],
            )],
        )
        .unwrap();
        let connecting = async {
            let result = options.connect(addresses).await;
            assert!(
                matches!(result, Err(error) if error.kind() == async_nats::ConnectErrorKind::Tls)
            );
        };
        tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(expect_no_plaintext_connect(&listener), connecting);
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn a_server_the_tenant_controls_cannot_send_the_client_to_another_one() {
        let first = TcpListener::bind("127.0.0.1:0").await.unwrap();
        // What the tenant's server advertises: the platform's broker, say.
        let advertised = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let advertised_url = advertised.local_addr().unwrap().to_string();
        let (events_tx, mut events) = tokio::sync::mpsc::unbounded_channel();
        let base = ConnectOptions::new()
            .max_reconnects(2)
            .reconnect_delay_callback(|_| Duration::ZERO)
            .event_callback(move |event| {
                let events_tx = events_tx.clone();
                async move {
                    let _ = events_tx.send(event);
                }
            });
        let (options, addresses) = pin(
            base,
            &[(
                server("nats.invalid:4222"),
                vec![first.local_addr().unwrap()],
            )],
        )
        .unwrap();
        let serving = tokio::spawn(async move {
            let (mut socket, _) = first.accept().await.unwrap();
            handshake(&mut socket, &[advertised_url]).await;
            // Nothing listens here any more: a reconnection has to go somewhere else or fail.
            drop(first);
            socket
        });
        let client = options.connect(addresses).await.unwrap();
        // The connection is lost; the client tries to connect again.
        drop(serving.await.unwrap());
        tokio::select! {
            _ = advertised.accept() => panic!("the client dialled a server another server advertised"),
            () = max_reconnects(&mut events) => {}
            () = tokio::time::sleep(Duration::from_secs(30)) => {
                panic!("the client neither gave up nor dialled the advertised server");
            }
        }
        drop(client);
    }

    /// Resolves when the client reports it gave up reconnecting.
    async fn max_reconnects(events: &mut tokio::sync::mpsc::UnboundedReceiver<Event>) {
        while let Some(event) = events.recv().await {
            if matches!(event, Event::ClientError(ClientError::MaxReconnects)) {
                return;
            }
        }
    }

    #[tokio::test]
    async fn an_unresolvable_server_is_skipped_but_a_refused_one_fails_the_connection() {
        let good: SocketAddr = "203.0.113.7:4222".parse().unwrap();
        let mut answers = std::collections::HashMap::new();
        answers.insert("good.example".to_owned(), Ok(vec![good]));
        answers.insert("gone.example".to_owned(), Err(ResolveFailure::Network));
        answers.insert("platform.example".to_owned(), Err(ResolveFailure::Denied));
        let guard = fakes::ByHost(answers);
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        let checked = check(
            &guard,
            tenant,
            namespace,
            &[server("gone.example:4222"), server("good.example:4222")],
        )
        .await
        .unwrap();
        assert_eq!(checked, vec![(server("good.example:4222"), vec![good])]);
        assert_eq!(
            check(&guard, tenant, namespace, &[server("gone.example:4222")]).await,
            Err(ResolveFailure::Network),
            "at least one server must resolve"
        );
        assert_eq!(
            check(
                &guard,
                tenant,
                namespace,
                &[server("good.example:4222"), server("platform.example:4222")]
            )
            .await,
            Err(ResolveFailure::Denied),
            "a refusal fails the connection whatever else resolved"
        );
    }

    /// A server that accepts, completes the handshake and hangs up, `times` times.
    fn flapping(listener: TcpListener, times: usize) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            for _ in 0..times {
                let (mut socket, _) = listener.accept().await.unwrap();
                handshake(&mut socket, &[]).await;
                drop(socket);
            }
        })
    }

    #[tokio::test]
    async fn a_server_that_keeps_dropping_the_connection_does_not_keep_a_consumer_unchecked() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dialled = listener.local_addr().unwrap();
        let servers = [server("nats.invalid:4222")];
        // The namespace's policy narrows after the consumer started: the next check refuses.
        let guard = fakes::Narrowing::new(vec![dialled]);
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        let checked = check(&guard, tenant, namespace, &servers).await.unwrap();
        let (connected_tx, connected) = tokio::sync::watch::channel(0);
        let (options, addresses) = pin(
            reconnections(consumer_options(ConnectOptions::new()), connected_tx),
            &checked,
        )
        .unwrap();
        // async-nats resets its count of attempts on every connection that succeeds, so a server
        // that accepts and hangs up again and again never makes it give up.
        let serving = flapping(listener, 20);
        let client = options.connect(addresses).await.unwrap();
        let rechecking = recheck(
            &guard,
            tenant,
            namespace,
            &servers,
            &checked,
            connected,
            Duration::from_secs(3600),
        );
        tokio::select! {
            why = rechecking => assert!(why.contains("no longer allows"), "{why}"),
            _ = serving => panic!("20 reconnections and the consumer was never checked again"),
        }
        drop(client);
    }

    #[tokio::test]
    async fn a_name_the_tenant_makes_unresolvable_does_not_switch_the_recheck_off() {
        // The consumer was pinned to 10.1.2.3 while the policy allowed 10.0.0.0/8.
        let store = crate::guard::fakes::Store::allowing(&["10.0.0.0/8", "nats.invalid"], &[4222]);
        let guard = crate::guard::PolicyGuard::new(
            store.clone(),
            crate::guard::PlatformEndpoints::default(),
        );
        let servers = [server("nats.invalid:4222")];
        let dialled = [(servers[0].clone(), vec!["10.1.2.3:4222".parse().unwrap()])];
        // Then the tenant's name stops resolving (it never resolves here), and the operator
        // removes the range.
        store
            .policy
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .rules
            .retain(|rule| rule != "10.0.0.0/8");
        let (connected_tx, connected) = tokio::sync::watch::channel(0);
        connected_tx.send_modify(|count| *count += 1);
        let why = tokio::time::timeout(
            Duration::from_secs(20),
            recheck(
                &guard,
                TenantId::generate(),
                NamespaceId::generate(),
                &servers,
                &dialled,
                connected,
                Duration::from_secs(3600),
            ),
        )
        .await
        .expect("the consumer kept reading from an address the policy no longer allows");
        assert!(why.contains("no longer allows"), "{why}");
    }

    #[tokio::test]
    async fn fast_reconnections_cause_a_bounded_number_of_checks() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dialled = listener.local_addr().unwrap();
        let servers = [server("nats.invalid:4222")];
        let guard = fakes::Counting {
            addresses: vec![dialled],
            calls: std::sync::atomic::AtomicUsize::new(0),
        };
        let (tenant, namespace) = (TenantId::generate(), NamespaceId::generate());
        let checked = check(&guard, tenant, namespace, &servers).await.unwrap();
        let (connected_tx, connected) = tokio::sync::watch::channel(0);
        let (options, addresses) = pin(
            reconnections(consumer_options(ConnectOptions::new()), connected_tx),
            &checked,
        )
        .unwrap();
        let serving = flapping(listener, 20);
        let client = options.connect(addresses).await.unwrap();
        let rechecking = recheck(
            &guard,
            tenant,
            namespace,
            &servers,
            &checked,
            connected,
            Duration::from_secs(3600),
        );
        tokio::pin!(rechecking);
        tokio::select! {
            why = &mut rechecking => panic!("the consumer stopped: {why}"),
            _ = serving => {}
        }
        // The flapping is over; a coalesced check may still be due within the minimum gap.
        tokio::select! {
            why = &mut rechecking => panic!("the consumer stopped: {why}"),
            () = tokio::time::sleep(Duration::from_millis(1_500)) => {}
        }
        let checks = guard.calls.load(std::sync::atomic::Ordering::SeqCst) - 1;
        assert!(checks <= 3, "{checks} checks for 20 reconnections");
        drop(client);
    }

    #[tokio::test]
    async fn a_consumer_whose_connection_cannot_be_had_again_gives_up() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (events_tx, mut events) = tokio::sync::mpsc::unbounded_channel();
        let base = ConnectOptions::new().event_callback(move |event| {
            let events_tx = events_tx.clone();
            async move {
                let _ = events_tx.send(event);
            }
        });
        let (options, addresses) = pin(
            consumer_options(base),
            &[(
                server("nats.invalid:4222"),
                vec![listener.local_addr().unwrap()],
            )],
        )
        .unwrap();
        let serving = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            handshake(&mut socket, &[]).await;
            // The server goes away: nothing listens at the checked address any more.
            drop(listener);
            socket
        });
        let client = options.connect(addresses).await.unwrap();
        drop(serving.await.unwrap());
        tokio::time::timeout(Duration::from_secs(30), max_reconnects(&mut events))
            .await
            .expect("the consumer kept reconnecting to the pinned address for ever");
        drop(client);
    }
}
