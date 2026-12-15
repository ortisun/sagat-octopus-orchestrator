//! The relay that every Kafka connection of a connector goes through (ADR-0157).
//!
//! rskafka opens its own sockets: to the bootstrap servers, then to every broker the cluster
//! advertises in its metadata. It has no hook to choose the address of a connection, but it can go
//! through a SOCKS5 proxy, to which it hands the broker's name as written and never an address it
//! resolved. The relay is that proxy, for one client: a listener on `127.0.0.1` that judges each
//! CONNECT with [`BrokerGuard::resolve`] and dials only the addresses the guard returned. A refused
//! broker is never dialled.
//!
//! The relay runs inside the future that uses the client ([`relayed`]), not as a task of its own:
//! when that future ends, the listener and every relayed connection end with it. TLS stays end to
//! end; the relay copies bytes and never reads them.
//!
//! A connection that is open is judged again every minute with [`BrokerGuard::admits`], on the
//! address it was dialled at and with no lookup, as a NATS consumer is: a policy that narrowed
//! closes it, and counts as a refusal. A connection that carried nothing for five minutes is closed;
//! the client opens a new one, which is judged as a new one.

use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use sagat_domain::connectors::Server;
use sagat_domain::identity::{NamespaceId, TenantId};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

use crate::guard::{BrokerGuard, ResolveFailure};

/// Most connections one relay carries at once. A cluster rarely has more brokers than this, and a
/// client keeps one connection to each; a connection past it waits until one ends.
pub(crate) const MAX_CONNECTIONS: usize = 64;
/// How long a client has to send its greeting and its request.
const HANDSHAKE: Duration = Duration::from_secs(10);
/// How long the dial of one CONNECT may take, over every address the guard returned. The guard's
/// own answer is not cut short: it may be writing the audit record of a refusal.
const DIAL: Duration = Duration::from_secs(10);
/// How long the relay waits after the system refused to accept a connection (out of descriptors,
/// for instance) before it accepts again.
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

/// How often an open connection is judged again, and how long it may carry nothing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Watch {
    pub recheck: Duration,
    pub idle: Duration,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            recheck: Duration::from_secs(60),
            idle: Duration::from_secs(300),
        }
    }
}

const VERSION: u8 = 0x05;
const NO_AUTHENTICATION: u8 = 0x00;
const NO_ACCEPTABLE_METHOD: u8 = 0xFF;
const CONNECT: u8 = 0x01;
const IPV4: u8 = 0x01;
const DOMAIN: u8 = 0x03;
const IPV6: u8 = 0x04;

/// The SOCKS5 replies the relay sends (RFC 1928, section 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Reply {
    Succeeded = 0x00,
    NotAllowed = 0x02,
    HostUnreachable = 0x04,
    CommandNotSupported = 0x07,
    AddressTypeNotSupported = 0x08,
}

/// The connector a relay serves: whose policy judges each broker, and whether its brokers are
/// reached with TLS (which the policy judges as `https`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Owner {
    pub tenant: TenantId,
    pub namespace: NamespaceId,
    pub tls: bool,
}

/// Tells the work that the guard refused a broker. rskafka retries a connection that failed with no
/// end, so a client sent to a refused broker would wait for ever: the work stops at the first
/// refusal instead. It can be cloned into the tasks of the work.
#[derive(Debug, Clone)]
pub(crate) struct Refusal(watch::Receiver<bool>);

impl Refusal {
    /// Returns once the guard refused a broker of this relay; until then it waits.
    pub(crate) async fn refused(&mut self) {
        if self.0.wait_for(|refused| *refused).await.is_err() {
            // The relay ended, so its work did as well: nothing is left to tell.
            std::future::pending::<()>().await;
        }
    }

    /// Whether the guard has refused a broker of this relay so far.
    #[cfg(test)]
    fn seen(&self) -> bool {
        *self.0.borrow()
    }

    /// `operation`, or `None` if the guard refuses a broker before it ends. A refusal wins over an
    /// operation that ends at the same moment.
    pub(crate) async fn unless<T>(&mut self, operation: impl Future<Output = T>) -> Option<T> {
        tokio::select! {
            biased;
            () = self.refused() => None,
            output = operation => Some(output),
        }
    }
}

/// Starts a relay for `owner`, hands its address (`127.0.0.1:port`, for
/// `ClientBuilder::socks5_proxy`) and its [`Refusal`] to `work`, and serves it until `work` ends.
///
/// # Errors
/// When the listener cannot be bound.
pub(crate) async fn relayed<G, F, W, T>(guard: &G, owner: Owner, work: W) -> std::io::Result<T>
where
    G: BrokerGuard,
    W: FnOnce(String, Refusal) -> F,
    F: Future<Output = T>,
{
    relayed_with(guard, owner, Watch::default(), work).await
}

/// As [`relayed`], with how often open connections are judged again and how long they may idle.
pub(crate) async fn relayed_with<G, F, W, T>(
    guard: &G,
    owner: Owner,
    watching: Watch,
    work: W,
) -> std::io::Result<T>
where
    G: BrokerGuard,
    W: FnOnce(String, Refusal) -> F,
    F: Future<Output = T>,
{
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?.to_string();
    let (refused, refusal) = watch::channel(false);
    let mut connections = FuturesUnordered::new();
    let pause = tokio::time::sleep(Duration::ZERO);
    tokio::pin!(pause);
    let mut paused = false;
    let work = work(address, Refusal(refusal));
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            output = &mut work => {
                return Ok(output);
            }
            Some(()) = connections.next(), if !connections.is_empty() => {}
            () = &mut pause, if paused => paused = false,
            accepted = listener.accept(), if !paused && connections.len() < MAX_CONNECTIONS => {
                match accepted {
                    Ok((client, _)) => connections.push(serve(client, guard, owner, watching, &refused)),
                    Err(_) => {
                        pause.as_mut().reset(tokio::time::Instant::now() + ACCEPT_PAUSE);
                        paused = true;
                    }
                }
            }
        }
    }
}

/// One relayed connection: the handshake, the guard's verdict, the dial, then the bytes.
async fn serve<G: BrokerGuard>(
    mut client: TcpStream,
    guard: &G,
    owner: Owner,
    watching: Watch,
    refused: &watch::Sender<bool>,
) {
    let Ok(request) = tokio::time::timeout(HANDSHAKE, handshake(&mut client, owner.tls)).await
    else {
        return;
    };
    let server = match request {
        Ok(server) => server,
        Err(Some(reply)) => {
            let _ = answer(&mut client, reply).await;
            return;
        }
        Err(None) => return,
    };
    let checked = match guard.resolve(owner.tenant, owner.namespace, &server).await {
        Ok(addresses) => addresses,
        Err(ResolveFailure::Denied) => {
            refuse(refused, owner, "connect");
            let _ = answer(&mut client, Reply::NotAllowed).await;
            return;
        }
        Err(ResolveFailure::Network) => {
            let _ = answer(&mut client, Reply::HostUnreachable).await;
            return;
        }
    };
    let Ok(Some((broker, dialled))) = tokio::time::timeout(DIAL, dial(&checked)).await else {
        let _ = answer(&mut client, Reply::HostUnreachable).await;
        return;
    };
    if answer(&mut client, Reply::Succeeded).await.is_err() {
        return;
    }
    let carried = AtomicU64::new(0);
    let mut client = Counted {
        inner: client,
        carried: &carried,
    };
    let mut broker = Counted {
        inner: broker,
        carried: &carried,
    };
    let watched = async {
        let mut seen = 0;
        let mut quiet = Duration::ZERO;
        loop {
            tokio::time::sleep(watching.recheck).await;
            if guard
                .admits(owner.tenant, owner.namespace, &server, &[dialled])
                .await
                == Err(ResolveFailure::Denied)
            {
                refuse(refused, owner, "recheck");
                return;
            }
            let now = carried.load(Ordering::Relaxed);
            if now == seen {
                quiet += watching.recheck;
                if quiet >= watching.idle {
                    return;
                }
            } else {
                seen = now;
                quiet = Duration::ZERO;
            }
        }
    };
    tokio::select! {
        _ = tokio::io::copy_bidirectional(&mut client, &mut broker) => {}
        () = watched => {}
    }
}

/// Records a refusal and tells the work. `when` is `connect` for a broker refused when the client
/// asked for it, `recheck` for an open connection a narrowed policy closed.
fn refuse(refused: &watch::Sender<bool>, owner: Owner, when: &'static str) {
    refused.send_replace(true);
    metrics::counter!("connector_relay_refusals_total", "kind" => "KAFKA", "when" => when)
        .increment(1);
    tracing::warn!(
        tenant = %owner.tenant,
        namespace = %owner.namespace,
        "the egress policy refused a broker a Kafka client asked for"
    );
}

/// The first of the checked addresses that answers, in their order, and that address.
async fn dial(checked: &[SocketAddr]) -> Option<(TcpStream, SocketAddr)> {
    for address in checked {
        if let Ok(stream) = TcpStream::connect(address).await {
            return Some((stream, *address));
        }
    }
    None
}

/// A stream that counts the bytes read from it, so an idle connection can be told apart.
struct Counted<'a> {
    inner: TcpStream,
    carried: &'a AtomicU64,
}

impl AsyncRead for Counted<'_> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(context, buffer);
        let read = buffer.filled().len().saturating_sub(before);
        if read > 0 {
            self.carried
                .fetch_add(u64::try_from(read).unwrap_or(u64::MAX), Ordering::Relaxed);
        }
        polled
    }
}

impl AsyncWrite for Counted<'_> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(context, buffer)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}

/// Reads the greeting and the request, and returns the broker asked for, judged as encrypted when
/// `tls`. `Err(Some(reply))` is a refusal to send before closing;
/// `Err(None)` closes at once (not SOCKS5, or a reply was already sent).
async fn handshake(client: &mut TcpStream, tls: bool) -> Result<Server, Option<Reply>> {
    let mut head = [0_u8; 2];
    client.read_exact(&mut head).await.map_err(|_| None)?;
    if head[0] != VERSION {
        return Err(None);
    }
    let mut methods = vec![0_u8; usize::from(head[1])];
    client.read_exact(&mut methods).await.map_err(|_| None)?;
    if !methods.contains(&NO_AUTHENTICATION) {
        let _ = client.write_all(&[VERSION, NO_ACCEPTABLE_METHOD]).await;
        return Err(None);
    }
    client
        .write_all(&[VERSION, NO_AUTHENTICATION])
        .await
        .map_err(|_| None)?;

    // The whole request is read before it is judged: closing a socket that still holds unread
    // bytes resets the connection, and the client may then lose the reply.
    let mut request = [0_u8; 4];
    client.read_exact(&mut request).await.map_err(|_| None)?;
    if request[0] != VERSION {
        return Err(None);
    }
    let host = match request[3] {
        IPV4 => {
            let mut octets = [0_u8; 4];
            client.read_exact(&mut octets).await.map_err(|_| None)?;
            Ipv4Addr::from(octets).to_string()
        }
        IPV6 => {
            let mut octets = [0_u8; 16];
            client.read_exact(&mut octets).await.map_err(|_| None)?;
            format!("[{}]", Ipv6Addr::from(octets))
        }
        DOMAIN => {
            let mut length = [0_u8; 1];
            client.read_exact(&mut length).await.map_err(|_| None)?;
            let mut name = vec![0_u8; usize::from(length[0])];
            client.read_exact(&mut name).await.map_err(|_| None)?;
            String::from_utf8(name).unwrap_or_default()
        }
        // Its length is unknown, so nothing more can be read: the reply may be lost.
        _ => return Err(Some(Reply::AddressTypeNotSupported)),
    };
    let mut port = [0_u8; 2];
    client.read_exact(&mut port).await.map_err(|_| None)?;
    let port = u16::from_be_bytes(port);
    if request[1] != CONNECT {
        return Err(Some(Reply::CommandNotSupported));
    }
    // A name is a host name or an IPv4 literal; a colon or a bracket would change what
    // `Server::parse` reads as the port, and an empty name is not valid UTF-8 or not a name.
    if host.is_empty() || (request[3] == DOMAIN && host.contains([':', '[', ']'])) {
        return Err(Some(Reply::AddressTypeNotSupported));
    }
    let scheme = if tls { "tls://" } else { "" };
    Server::parse(&format!("{scheme}{host}:{port}"))
        .map_err(|_| Some(Reply::AddressTypeNotSupported))
}

async fn answer(client: &mut TcpStream, reply: Reply) -> std::io::Result<()> {
    // The bound address is not used by a CONNECT client: an unspecified IPv4 address.
    client
        .write_all(&[VERSION, reply as u8, 0x00, IPV4, 0, 0, 0, 0, 0, 0])
        .await
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_socks5::{Error as SocksError, UnsuccessfulReply};
    use sagat_domain::identity::{NamespaceId, TenantId};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    use super::*;
    use crate::guard::fakes::{Answering, ByHost, Narrowing, Store};
    use crate::guard::{PlatformEndpoints, PolicyGuard};

    fn owner() -> Owner {
        Owner {
            tenant: TenantId::generate(),
            namespace: NamespaceId::generate(),
            tls: false,
        }
    }

    /// A broker that echoes what it reads and counts the connections it accepted.
    async fn echo() -> (SocketAddr, Arc<AtomicUsize>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("bind");
        let address = listener.local_addr().expect("address");
        let accepted = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&accepted);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                count.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let (mut reader, mut writer) = stream.split();
                    let _ = tokio::io::copy(&mut reader, &mut writer).await;
                });
            }
        });
        (address, accepted)
    }

    async fn through(proxy: &str, host: &str, port: u16) -> Result<TcpStream, SocksError> {
        let mut stream = TcpStream::connect(proxy).await.expect("the relay listens");
        async_socks5::connect(&mut stream, (host, port), None).await?;
        Ok(stream)
    }

    async fn round_trip(stream: &mut TcpStream) {
        stream.write_all(b"ping").await.expect("write");
        let mut back = [0_u8; 4];
        stream.read_exact(&mut back).await.expect("read");
        assert_eq!(&back, b"ping");
    }

    #[tokio::test]
    async fn a_broker_the_guard_refuses_is_never_dialled() {
        let (broker, accepted) = echo().await;
        let guard = ByHost(HashMap::from([(
            "kafka.advertised.example".to_owned(),
            Err(ResolveFailure::Denied),
        )]));
        let (output, refused) = relayed(&guard, owner(), |proxy, refusal| async move {
            let output = through(&proxy, "kafka.advertised.example", broker.port()).await;
            (output, refusal.seen())
        })
        .await
        .expect("relay");
        assert!(
            matches!(
                output,
                Err(SocksError::Response(
                    UnsuccessfulReply::ConnectionNotAllowedByRules
                ))
            ),
            "{output:?}"
        );
        assert!(refused, "the refusal is told to the work");
        assert_eq!(accepted.load(Ordering::SeqCst), 0, "nothing was dialled");
    }

    /// rskafka would retry the refused connection with no end; the work hears of the refusal and
    /// stops waiting at once.
    #[tokio::test]
    async fn the_work_hears_of_a_refusal_while_it_waits() {
        let guard = ByHost(HashMap::from([(
            "kafka.advertised.example".to_owned(),
            Err(ResolveFailure::Denied),
        )]));
        let waited = tokio::time::timeout(
            Duration::from_secs(5),
            relayed(&guard, owner(), |proxy, mut refusal| async move {
                let asked = tokio::spawn(async move {
                    let _ = through(&proxy, "kafka.advertised.example", 9092).await;
                });
                let waited = refusal.unless(std::future::pending::<()>()).await;
                let _ = asked.await;
                waited
            }),
        )
        .await
        .expect("the work did not wait for ever")
        .expect("relay");
        assert_eq!(waited, None);
    }

    #[tokio::test]
    async fn a_name_is_dialled_at_the_address_the_guard_checked_and_never_looked_up_again() {
        let (broker, accepted) = echo().await;
        // `.invalid` never resolves (RFC 6761): a connection can only come from the guard's answer.
        let guard = Answering(vec![broker]);
        let refused = relayed(&guard, owner(), |proxy, refusal| async move {
            let mut stream = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed");
            round_trip(&mut stream).await;
            refusal.seen()
        })
        .await
        .expect("relay");
        assert!(!refused);
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_checked_addresses_are_tried_in_order_until_one_answers() {
        let (broker, accepted) = echo().await;
        let closed = {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                .await
                .expect("bind");
            listener.local_addr().expect("address")
        };
        let guard = Answering(vec![closed, broker]);
        relayed(&guard, owner(), |proxy, _| async move {
            let mut stream = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed");
            round_trip(&mut stream).await;
        })
        .await
        .expect("relay");
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_network_failure_is_host_unreachable_and_not_a_refusal() {
        let guard = ByHost(HashMap::new());
        let (output, refused) = relayed(&guard, owner(), |proxy, refusal| async move {
            let output = through(&proxy, "kafka.example", 9092).await;
            (output, refusal.seen())
        })
        .await
        .expect("relay");
        assert!(
            matches!(
                output,
                Err(SocksError::Response(UnsuccessfulReply::HostUnreachable))
            ),
            "{output:?}"
        );
        assert!(!refused);
    }

    /// Sends `bytes` raw and returns what the relay answered before it closed.
    async fn raw(proxy: &str, bytes: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect(proxy).await.expect("the relay listens");
        stream.write_all(bytes).await.expect("write");
        let mut answer = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
        answer
    }

    #[tokio::test]
    async fn only_a_connect_without_authentication_to_a_plain_name_is_served() {
        let (broker, accepted) = echo().await;
        let guard = Answering(vec![broker]);
        relayed(&guard, owner(), |proxy, _| async move {
            // Username and password only: no acceptable method.
            assert_eq!(raw(&proxy, &[5, 1, 2]).await, [5, 0xFF]);
            // BIND instead of CONNECT.
            let mut bind = vec![5, 1, 0, 5, 2, 0, IPV4, 127, 0, 0, 1];
            bind.extend_from_slice(&9092_u16.to_be_bytes());
            assert_eq!(
                raw(&proxy, &bind).await,
                [5, 0, 5, 0x07, 0, IPV4, 0, 0, 0, 0, 0, 0]
            );
            // A name with a colon, which would move the port.
            let name = b"kafka.example:1";
            let mut colon = vec![
                5,
                1,
                0,
                5,
                1,
                0,
                DOMAIN,
                u8::try_from(name.len()).expect("short"),
            ];
            colon.extend_from_slice(name);
            colon.extend_from_slice(&9092_u16.to_be_bytes());
            assert_eq!(
                raw(&proxy, &colon).await,
                [5, 0, 5, 0x08, 0, IPV4, 0, 0, 0, 0, 0, 0]
            );
        })
        .await
        .expect("relay");
        assert_eq!(accepted.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_relay_carries_at_most_its_bound_of_connections_at_once() {
        let (broker, _) = echo().await;
        let guard = Answering(vec![broker]);
        relayed(&guard, owner(), |proxy, _| async move {
            let mut open = Vec::new();
            for _ in 0..MAX_CONNECTIONS {
                let mut stream = through(&proxy, "kafka.invalid", 9092)
                    .await
                    .expect("relayed");
                round_trip(&mut stream).await;
                open.push(stream);
            }
            // The next connection is not served while the bound is reached.
            let mut waiting = TcpStream::connect(&proxy)
                .await
                .expect("queued by the system");
            waiting.write_all(&[5, 1, 0]).await.expect("greeting");
            let mut choice = [0_u8; 2];
            assert!(
                tokio::time::timeout(Duration::from_millis(300), waiting.read_exact(&mut choice))
                    .await
                    .is_err(),
                "a connection past the bound was served"
            );
            // One ends: the waiting one is served.
            drop(open.pop());
            tokio::time::timeout(Duration::from_secs(5), waiting.read_exact(&mut choice))
                .await
                .expect("served once a connection ended")
                .expect("read");
            assert_eq!(choice, [5, 0]);
        })
        .await
        .expect("relay");
    }

    #[tokio::test]
    async fn the_relay_and_its_connections_end_with_its_work() {
        let (broker, _) = echo().await;
        let guard = Answering(vec![broker]);
        let relayed = relayed(&guard, owner(), |proxy, _| async move {
            let mut stream = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed");
            round_trip(&mut stream).await;
            (proxy, stream)
        })
        .await
        .expect("relay");
        let (proxy, mut stream) = relayed;
        assert!(
            TcpStream::connect(&proxy).await.is_err(),
            "the listener is closed"
        );
        let mut rest = Vec::new();
        let read = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut rest))
            .await
            .expect("the relayed connection is closed, not left open");
        assert!(read.is_err() || rest.is_empty());
    }

    /// The relay with the real guard: a broker the cluster advertises at one of the platform's own
    /// addresses, or at a loopback address, is refused although the namespace's policy allows the
    /// network, and the refusal is audited in the namespace.
    #[tokio::test]
    async fn the_platform_guard_refuses_its_own_addresses_and_loopback_through_the_relay() {
        let store = Store::allowing(&["10.0.0.0/8", "127.0.0.0/8"], &[4222, 9092]);
        let guard = PolicyGuard::new(
            store.clone(),
            PlatformEndpoints::from_config(["nats://10.1.2.3:4222"], None),
        );
        let (platform, loopback) = relayed(&guard, owner(), |proxy, _| async move {
            (
                through(&proxy, "10.1.2.3", 4222).await,
                through(&proxy, "127.0.0.1", 9092).await,
            )
        })
        .await
        .expect("relay");
        for (what, output) in [("platform", platform), ("loopback", loopback)] {
            assert!(
                matches!(
                    output,
                    Err(SocksError::Response(
                        UnsuccessfulReply::ConnectionNotAllowedByRules
                    ))
                ),
                "{what}: {output:?}"
            );
        }
        assert_eq!(
            store.denials.lock().unwrap().len(),
            2,
            "each refusal is audited"
        );
    }

    /// A connection that is open is judged again; a policy that narrowed closes it and the work
    /// hears of it.
    #[tokio::test]
    async fn an_open_connection_is_closed_when_the_policy_narrows() {
        let (broker, _) = echo().await;
        let guard = Narrowing::new(vec![broker]);
        let watching = Watch {
            recheck: Duration::from_millis(100),
            idle: Duration::from_secs(60),
        };
        let closed = relayed_with(&guard, owner(), watching, |proxy, mut refusal| async move {
            let mut stream = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed while the policy allowed it");
            round_trip(&mut stream).await;
            tokio::time::timeout(Duration::from_secs(5), refusal.refused())
                .await
                .expect("the narrowed policy is a refusal");
            let mut rest = Vec::new();
            tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut rest))
                .await
                .is_ok()
        })
        .await
        .expect("relay");
        assert!(closed, "the relayed connection was closed");
    }

    #[tokio::test]
    async fn a_connection_that_carries_nothing_is_closed_and_one_that_carries_stays() {
        let (broker, _) = echo().await;
        let guard = Answering(vec![broker]);
        let watching = Watch {
            recheck: Duration::from_millis(50),
            idle: Duration::from_millis(200),
        };
        relayed_with(&guard, owner(), watching, |proxy, _| async move {
            let mut busy = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed");
            let mut quiet = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed");
            // The busy one carries bytes for longer than the idle limit and stays open.
            for _ in 0..12 {
                round_trip(&mut busy).await;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            round_trip(&mut busy).await;
            // The quiet one was closed.
            let mut rest = Vec::new();
            tokio::time::timeout(Duration::from_secs(5), quiet.read_to_end(&mut rest))
                .await
                .expect("the idle connection was closed")
                .ok();
            assert!(rest.is_empty());
        })
        .await
        .expect("relay");
    }

    #[tokio::test]
    async fn an_ipv6_literal_is_judged_as_that_address_and_a_bracketed_name_is_refused() {
        let (broker, accepted) = echo().await;
        let guard = ByHost(HashMap::from([("::1".to_owned(), Ok(vec![broker]))]));
        relayed(&guard, owner(), |proxy, _| async move {
            let mut stream = TcpStream::connect(&proxy).await.expect("the relay listens");
            let mut request = vec![5, 1, 0, 5, 1, 0, IPV6];
            request.extend_from_slice(&Ipv6Addr::LOCALHOST.octets());
            request.extend_from_slice(&9092_u16.to_be_bytes());
            stream.write_all(&request).await.expect("write");
            let mut answer = [0_u8; 12];
            stream.read_exact(&mut answer).await.expect("read");
            assert_eq!(answer, [5, 0, 5, 0, 0, IPV4, 0, 0, 0, 0, 0, 0]);
            round_trip(&mut stream).await;

            let name = b"[::1]";
            let mut bracketed = vec![
                5,
                1,
                0,
                5,
                1,
                0,
                DOMAIN,
                u8::try_from(name.len()).expect("short"),
            ];
            bracketed.extend_from_slice(name);
            bracketed.extend_from_slice(&9092_u16.to_be_bytes());
            assert_eq!(
                raw(&proxy, &bracketed).await,
                [5, 0, 5, 0x08, 0, IPV4, 0, 0, 0, 0, 0, 0]
            );
        })
        .await
        .expect("relay");
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
    }

    /// The relay reads none of what it carries: every byte value crosses it unchanged both ways, as
    /// a TLS record must.
    #[tokio::test]
    async fn every_byte_crosses_the_relay_unchanged() {
        let (broker, _) = echo().await;
        let guard = Answering(vec![broker]);
        relayed(&guard, owner(), |proxy, _| async move {
            let mut stream = through(&proxy, "kafka.invalid", 9092)
                .await
                .expect("relayed");
            let sent: Vec<u8> = (0..=255_u8).cycle().take(64 * 1024).collect();
            stream.write_all(&sent).await.expect("write");
            let mut back = vec![0_u8; sent.len()];
            stream.read_exact(&mut back).await.expect("read");
            assert_eq!(back, sent);
        })
        .await
        .expect("relay");
    }
}
