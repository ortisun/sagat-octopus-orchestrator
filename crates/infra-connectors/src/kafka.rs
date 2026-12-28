//! The Kafka consumer (`FR-004-005`, US03).
//!
//! Kafka's own consumer groups are not used. The position of each partition is kept in the
//! platform's database and moves in the transaction that admits the message, so there is no commit
//! that can be lost between the message and its offset: the edge case "the offset commit is lost"
//! cannot arise, and a partition read from the offset the database holds delivers every message
//! exactly once to the inbox (and the inbox deduplicates by `topic/partition/offset` besides).
//! Replicas share the partitions through a lease on each, so one reads a partition at a time.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use rskafka::client::partition::{OffsetAt, PartitionClient, UnknownTopicHandling};
use rskafka::client::{ClientBuilder, Credentials as SaslCredentials, SaslConfig};
use sagat_application::connectors::{Checkpoint, ConnectorRuntime, RawMessage};
use sagat_domain::connectors::{ConnectorSettings, Server, StartFrom};
use tokio::sync::watch;

use crate::credentials::Credentials;
use crate::guard::BrokerGuard;
use crate::ingest::{Ingest, Outcome, Pacer};
use crate::nats::Stopped;
use crate::relay::{Owner, Refusal, relayed};

/// How long a lease on a partition lasts without being renewed.
const LEASE: Duration = Duration::from_secs(30);
/// The most partitions one connector reads. A topic with more is refused: every partition is a task,
/// a connection and a lease, on every replica, and the topic belongs to whoever runs the broker.
const MAX_PARTITIONS: usize = 256;

/// How long the leases on partitions last. A reader renews its lease at a third of it, between two
/// messages as well as between two fetches, so a long batch that is paced does not outlast it.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub lease: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self { lease: LEASE }
    }
}

/// Whether a topic has more partitions than a connector reads.
const fn too_many(partitions: usize) -> bool {
    partitions > MAX_PARTITIONS
}
/// How long a fetch waits for messages.
const FETCH_WAIT_MS: i32 = 500;
/// Fetch size: at least one byte, at most a megabyte, per request.
const FETCH_BYTES: std::ops::Range<i32> = 1..1_000_000;
/// How often the partitions of the topic are listed again.
const REFRESH: Duration = Duration::from_secs(30);
/// How long to wait before reading again after the tenant's backlog was full.
const BACKLOG_PAUSE: Duration = Duration::from_secs(5);

pub(crate) fn sasl(credentials: &Credentials) -> Result<Option<SaslConfig>, &'static str> {
    let (Some(user), Some(password)) = (credentials.text("username"), credentials.text("password"))
    else {
        return Ok(None);
    };
    let pair = SaslCredentials::new(user.to_owned(), password.to_owned());
    Ok(Some(
        match credentials.text("mechanism").unwrap_or("PLAIN") {
            "PLAIN" => SaslConfig::Plain(pair),
            "SCRAM-SHA-256" => SaslConfig::ScramSha256(pair),
            "SCRAM-SHA-512" => SaslConfig::ScramSha512(pair),
            _ => return Err("the Kafka SASL mechanism is not supported"),
        },
    ))
}

pub(crate) fn tls() -> Result<Arc<rustls::ClientConfig>, &'static str> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    #[expect(
        deprecated,
        reason = "Keep the ring provider selected for this transport"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| "invalid Kafka TLS protocol configuration")?;
    Ok(Arc::new(
        builder.with_root_certificates(roots).with_no_client_auth(),
    ))
}

/// Why a reader stops when the guard refused a broker the cluster sent it to (ADR-0157).
pub const ADVERTISED_BROKER_REFUSED: &str =
    "the egress policy of the namespace does not allow a broker the Kafka cluster advertises";
/// How long the partition readers that were told to stop are waited for, all together, before the
/// ones left are aborted. Every wait of a reader on the broker is raced against the stop, but rskafka
/// retries a lost connection with no end, and the supervisor gives the whole consumer 30 seconds.
const READER_WIND_DOWN: Duration = Duration::from_secs(10);

/// The partition readers of one consumer. A reader is a task of its own; it is aborted when it is
/// dropped, so no reader outlives the consumer and its relay, even when the consumer itself is
/// dropped (aborted by the supervisor) before it could wind them down.
#[derive(Default)]
struct Readers(BTreeMap<i32, Reader>);

/// A reader task, aborted when dropped.
struct Reader(tokio::task::JoinHandle<Stopped>);

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Readers {
    fn running(&self, partition: i32) -> bool {
        self.0
            .get(&partition)
            .is_some_and(|reader| !reader.0.is_finished())
    }

    fn start(&mut self, partition: i32, reader: impl Future<Output = Stopped> + Send + 'static) {
        self.0.insert(partition, Reader(tokio::spawn(reader)));
    }

    /// Waits up to `limit` for every reader to end, then aborts the ones left and waits for them.
    /// A reader that ended was already awaited (its result taken), and is never awaited again.
    async fn wind_down(mut self, limit: Duration) {
        let all = futures_util::future::join_all(self.0.values_mut().map(|reader| &mut reader.0));
        if tokio::time::timeout(limit, all).await.is_err() {
            for reader in self.0.values_mut() {
                if !reader.0.is_finished() {
                    reader.0.abort();
                    let _ = (&mut reader.0).await;
                }
            }
        }
    }
}

/// How a wait of the consumer on the broker ended.
enum Raced<T> {
    Done(T),
    Refused,
    Asked,
}

/// `operation`, unless the guard refuses a broker or the consumer is told to stop first.
async fn race<T>(
    refusal: &mut Refusal,
    stop: &mut watch::Receiver<bool>,
    operation: impl Future<Output = T>,
) -> Raced<T> {
    tokio::select! {
        biased;
        () = refusal.refused() => Raced::Refused,
        () = crate::supervisor::stopped(stop) => Raced::Asked,
        output = operation => Raced::Done(output),
    }
}

/// Reads the topic until told to stop or until something fails. Every connection to a broker,
/// the bootstrap servers and every broker the cluster advertises, is judged by `guard` first.
pub async fn run<R: ConnectorRuntime + 'static, G: BrokerGuard>(
    ingest: Arc<Ingest<R>>,
    runtime: Arc<R>,
    guard: &G,
    credentials: Credentials,
    holder: String,
    stop: watch::Receiver<bool>,
) -> Stopped {
    run_with(
        ingest,
        runtime,
        guard,
        credentials,
        holder,
        stop,
        Timing::default(),
    )
    .await
}

/// As [`run`], with the length of the leases given.
pub async fn run_with<R: ConnectorRuntime + 'static, G: BrokerGuard>(
    ingest: Arc<Ingest<R>>,
    runtime: Arc<R>,
    guard: &G,
    credentials: Credentials,
    holder: String,
    stop: watch::Receiver<bool>,
    timing: Timing,
) -> Stopped {
    let connector = ingest.connector();
    let ConnectorSettings::Kafka {
        servers,
        topic,
        start_from,
    } = &connector.settings
    else {
        return Stopped::Failed("the connector is not a Kafka connector");
    };
    let mut builder = ClientBuilder::new(servers.iter().map(|s| s.address()).collect());
    match sasl(&credentials) {
        Ok(Some(config)) => {
            // A password on a connection nobody encrypts is a password given to the network.
            if !servers.iter().all(Server::tls) {
                return Stopped::Failed(
                    "credentials are not sent to a broker without TLS (use a tls:// address)",
                );
            }
            builder = builder.sasl_config(config);
        }
        Ok(None) => {}
        Err(why) => return Stopped::Failed(why),
    }
    let tls = servers.iter().any(Server::tls);
    if tls {
        let config = match self::tls() {
            Ok(config) => config,
            Err(why) => return Stopped::Failed(why),
        };
        builder = builder.tls_config(config);
    }
    let owner = Owner {
        tenant: connector.tenant_id,
        namespace: connector.namespace_id,
        tls,
    };
    let reading = Reading {
        ingest: Arc::clone(&ingest),
        runtime,
        topic: topic.clone(),
        start_from: *start_from,
        holder,
        timing,
    };
    match relayed(guard, owner, |proxy, refusal| {
        reading.read(builder.socks5_proxy(proxy), refusal, stop)
    })
    .await
    {
        Ok(stopped) => stopped,
        Err(_) => Stopped::Failed("the relay of the Kafka connections could not start"),
    }
}

/// What a reader of the topic needs besides its client.
struct Reading<R> {
    ingest: Arc<Ingest<R>>,
    runtime: Arc<R>,
    topic: String,
    start_from: StartFrom,
    holder: String,
    timing: Timing,
}

impl<R: ConnectorRuntime + 'static> Reading<R> {
    /// Connects through the relay and reads every partition of the topic until told to stop, until
    /// something fails, or until the guard refuses a broker.
    async fn read(
        self,
        builder: ClientBuilder,
        mut refusal: Refusal,
        mut stop: watch::Receiver<bool>,
    ) -> Stopped {
        let client = match race(&mut refusal, &mut stop, builder.build()).await {
            Raced::Refused => return Stopped::Failed(ADVERTISED_BROKER_REFUSED),
            Raced::Asked => return Stopped::Asked,
            Raced::Done(Err(_)) => {
                return Stopped::Failed("could not connect to the Kafka brokers");
            }
            Raced::Done(Ok(client)) => Arc::new(client),
        };
        let mut readers = Readers::default();
        let (quit_tx, quit_rx) = watch::channel(false);
        let result = 'read: loop {
            // The partitions of the topic, listed again now and then: a partition added later is read.
            match race(&mut refusal, &mut stop, client.list_topics()).await {
                Raced::Refused => break Stopped::Failed(ADVERTISED_BROKER_REFUSED),
                Raced::Asked => break Stopped::Asked,
                Raced::Done(Ok(topics)) => {
                    let Some(found) = topics.iter().find(|t| t.name == self.topic) else {
                        break Stopped::Failed("the Kafka topic does not exist");
                    };
                    if too_many(found.partitions.len()) {
                        break Stopped::Failed(
                            "the Kafka topic has more partitions than a connector reads",
                        );
                    }
                    for partition in found.partitions.iter().copied() {
                        if readers.running(partition) {
                            continue;
                        }
                        let reader = race(
                            &mut refusal,
                            &mut stop,
                            client.partition_client(
                                self.topic.clone(),
                                partition,
                                UnknownTopicHandling::Retry,
                            ),
                        )
                        .await;
                        let reader = match reader {
                            Raced::Refused => {
                                break 'read Stopped::Failed(ADVERTISED_BROKER_REFUSED);
                            }
                            Raced::Asked => break 'read Stopped::Asked,
                            Raced::Done(Err(_)) => continue,
                            Raced::Done(Ok(reader)) => reader,
                        };
                        readers.start(
                            partition,
                            read_partition(
                                Arc::clone(&self.ingest),
                                Arc::clone(&self.runtime),
                                reader,
                                self.start_from,
                                self.holder.clone(),
                                quit_rx.clone(),
                                self.timing,
                            ),
                        );
                    }
                }
                Raced::Done(Err(_)) => break Stopped::Failed("could not list the Kafka topic"),
            }
            tokio::select! {
                () = crate::supervisor::stopped(&mut stop) => break Stopped::Asked,
                () = refusal.refused() => break Stopped::Failed(ADVERTISED_BROKER_REFUSED),
                () = tokio::time::sleep(REFRESH) => {}
            }
        };
        let _ = quit_tx.send(true);
        readers.wind_down(READER_WIND_DOWN).await;
        self.ingest.flush(true).await;
        result
    }
}

/// Reads one partition: takes its lease, starts where the database says, and moves the position
/// with every message.
async fn read_partition<R: ConnectorRuntime>(
    ingest: Arc<Ingest<R>>,
    runtime: Arc<R>,
    reader: PartitionClient,
    start_from: StartFrom,
    holder: String,
    mut quit: watch::Receiver<bool>,
    timing: Timing,
) -> Stopped {
    let lease = timing.lease;
    let connector = ingest.connector();
    let stream = format!("{}/{}", reader.topic(), reader.partition());
    let mut pacer = Pacer::new(connector.rate_per_second);
    // Where the database says this partition is (what a move of it must start from), and where this
    // reader reads next. They differ only until the first message after a reset.
    let mut stored: Option<i64> = None;
    let mut cursor: Option<i64> = None;
    let mut last_lease = tokio::time::Instant::now() - lease;
    loop {
        if *quit.borrow() {
            return Stopped::Asked;
        }
        // Only the holder of the lease reads the partition.
        if last_lease.elapsed() >= lease / 3 {
            match runtime.lease(connector.id, &stream, &holder, lease).await {
                Ok(true) => last_lease = tokio::time::Instant::now(),
                Ok(false) => {
                    tokio::select! {
                        () = crate::supervisor::stopped(&mut quit) => return Stopped::Asked,
                        () = tokio::time::sleep(Duration::from_secs(5)) => {}
                    }
                    cursor = None;
                    stored = None;
                    continue;
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            }
        }
        let position = match cursor {
            Some(position) => position,
            None => {
                stored = runtime
                    .checkpoint(connector.id, &stream)
                    .await
                    .ok()
                    .flatten();
                let position = match stored {
                    Some(offset) => offset,
                    None => {
                        let at = match start_from {
                            StartFrom::Earliest => OffsetAt::Earliest,
                            StartFrom::Latest => OffsetAt::Latest,
                        };
                        let offset = tokio::select! {
                            () = crate::supervisor::stopped(&mut quit) => return Stopped::Asked,
                            offset = reader.get_offset(at) => offset,
                        };
                        match offset {
                            Ok(offset) => offset,
                            Err(_) => return Stopped::Failed("could not read the Kafka offsets"),
                        }
                    }
                };
                cursor = Some(position);
                position
            }
        };
        let fetched = tokio::select! {
            () = crate::supervisor::stopped(&mut quit) => return Stopped::Asked,
            fetched = reader.fetch_records(position, FETCH_BYTES, FETCH_WAIT_MS) => fetched,
        };
        // What has been read is written down about once a second, even when the topic is quiet.
        ingest.flush(false).await;
        let records = match fetched {
            Ok((records, _watermark)) => records,
            Err(rskafka::client::error::Error::ServerError {
                protocol_error: rskafka::client::error::ProtocolError::OffsetOutOfRange,
                ..
            }) => {
                // Retention removed what this reader had not read yet: continue from what is left,
                // and say so, because messages were lost to the broker's retention and not to us.
                tracing::warn!(connector = %connector.id, stream, "the Kafka offset is out of range; starting from the earliest");
                metrics::counter!("connector_offset_resets_total", "kind" => "KAFKA").increment(1);
                let earliest = tokio::select! {
                    () = crate::supervisor::stopped(&mut quit) => return Stopped::Asked,
                    offset = reader.get_offset(OffsetAt::Earliest) => offset,
                };
                match earliest {
                    Ok(offset) => {
                        cursor = Some(offset);
                        continue;
                    }
                    Err(_) => return Stopped::Failed("could not read the Kafka offsets"),
                }
            }
            Err(_) => return Stopped::Failed("could not read the Kafka topic"),
        };
        for record in records {
            if record.offset < position {
                continue;
            }
            pacer.wait().await;
            // A batch that is paced can take longer than a lease: it is renewed between messages,
            // and a reader that can no longer renew it stops and starts over from the database.
            if last_lease.elapsed() >= lease / 3 {
                match runtime.lease(connector.id, &stream, &holder, lease).await {
                    Ok(true) => last_lease = tokio::time::Instant::now(),
                    Ok(false) => {
                        cursor = None;
                        stored = None;
                        break;
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        break;
                    }
                }
            }
            let id = format!(
                "{}/{}/{}",
                reader.topic(),
                reader.partition(),
                record.offset
            );
            let headers = record
                .record
                .headers
                .iter()
                .map(|(k, v)| (k.clone(), String::from_utf8_lossy(v).into_owned()))
                .collect();
            let raw = RawMessage {
                position: id.clone(),
                fallback_id: id,
                headers,
                body: record.record.value.clone().unwrap_or_default(),
            };
            let next = Checkpoint {
                stream: stream.clone(),
                next_offset: record.offset + 1,
            };
            // The first message after the position is first read has no stored row to move from.
            let from = stored.unwrap_or(position);
            match ingest.ingest(&raw, Some((&next, from))).await {
                Outcome::Admitted | Outcome::Duplicate | Outcome::SetAside(_) => {
                    stored = Some(next.next_offset);
                    cursor = Some(next.next_offset);
                }
                Outcome::Backlogged => {
                    // Leave the rest with Kafka and look again later: nothing is lost.
                    tokio::select! {
                        () = crate::supervisor::stopped(&mut quit) => return Stopped::Asked,
                        () = tokio::time::sleep(BACKLOG_PAUSE) => {}
                    }
                    break;
                }
                Outcome::Superseded => {
                    // Another reader moved this partition (our lease ran out): start over from
                    // wherever the database says it is.
                    cursor = None;
                    stored = None;
                    break;
                }
                Outcome::Failed => {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A task that never ends and says when it was dropped (aborted).
    fn stuck(dropped: Arc<std::sync::atomic::AtomicBool>) -> impl Future<Output = Stopped> {
        struct Flag(Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Flag {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        // Held by the future itself, so it is dropped with it whether or not it was ever polled.
        let flag = Flag(dropped);
        async move {
            let _flag = flag;
            std::future::pending::<Stopped>().await
        }
    }

    #[tokio::test]
    async fn readers_that_do_not_stop_are_aborted_after_one_bound_for_all_of_them() {
        let flags: Vec<_> = (0..4)
            .map(|_| Arc::new(std::sync::atomic::AtomicBool::new(false)))
            .collect();
        let mut readers = Readers::default();
        for (partition, flag) in (0..).zip(&flags) {
            readers.start(partition, stuck(Arc::clone(flag)));
        }
        let started = std::time::Instant::now();
        readers.wind_down(Duration::from_millis(200)).await;
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "one bound for all, not one per reader"
        );
        assert!(
            flags
                .iter()
                .all(|flag| flag.load(std::sync::atomic::Ordering::SeqCst))
        );
    }

    /// A reader that already ended and one that does not stop: the wind-down aborts the second and
    /// does not wait on the first a second time (which would panic).
    #[tokio::test]
    async fn a_wind_down_over_ended_and_stuck_readers_aborts_the_stuck_ones_only() {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut readers = Readers::default();
        readers.start(0, async {
            Stopped::Failed("could not read the Kafka offsets")
        });
        readers.start(1, stuck(Arc::clone(&flag)));
        tokio::time::timeout(Duration::from_secs(5), async {
            while !readers.0[&0].0.is_finished() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the first reader ended");
        readers.wind_down(Duration::from_millis(200)).await;
        assert!(flag.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test]
    async fn readers_are_aborted_when_the_consumer_is_dropped_before_its_wind_down() {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut readers = Readers::default();
        readers.start(0, stuck(Arc::clone(&flag)));
        drop(readers);
        tokio::time::timeout(Duration::from_secs(2), async {
            while !flag.load(std::sync::atomic::Ordering::SeqCst) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the reader task was aborted, not left running");
    }

    #[tokio::test]
    async fn a_wait_on_the_broker_ends_when_the_consumer_is_told_to_stop_or_a_broker_is_refused() {
        let guard = crate::guard::fakes::ByHost(std::collections::HashMap::from([(
            "kafka.advertised.example".to_owned(),
            Err(crate::guard::ResolveFailure::Denied),
        )]));
        let owner = Owner {
            tenant: sagat_domain::identity::TenantId::generate(),
            namespace: sagat_domain::identity::NamespaceId::generate(),
            tls: false,
        };
        let (asked, refused) = relayed(&guard, owner, |proxy, mut refusal| async move {
            // Told to stop while a broker call waits for ever.
            let (quit, mut stop) = watch::channel(false);
            let _ = quit.send(true);
            let asked = race(&mut refusal, &mut stop, std::future::pending::<()>()).await;
            // A broker refused while a broker call waits for ever, with no stop asked.
            let (_quit, mut stop) = watch::channel(false);
            let mut socket = tokio::net::TcpStream::connect(&proxy).await.expect("relay");
            let _ =
                async_socks5::connect(&mut socket, ("kafka.advertised.example", 9092), None).await;
            let refused = race(&mut refusal, &mut stop, std::future::pending::<()>()).await;
            (asked, refused)
        })
        .await
        .expect("relay");
        assert!(matches!(asked, Raced::Asked));
        assert!(matches!(refused, Raced::Refused));
    }

    #[test]
    fn a_topic_is_read_up_to_a_number_of_partitions_and_no_further() {
        assert!(!too_many(1));
        assert!(!too_many(MAX_PARTITIONS));
        assert!(too_many(MAX_PARTITIONS + 1));
    }
}
