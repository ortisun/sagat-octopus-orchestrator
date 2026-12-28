//! NATS JetStream adapter of the outbox's [`EventPublisher`].
//!
//! NATS carries hints and events, never the only copy of anything: PostgreSQL stays the authority
//! (ADR-0002), so a lost, duplicated or late message costs latency, not correctness. The adapter
//! therefore does three things only: keep the stream in place, publish with a stable
//! `Nats-Msg-Id` so the server drops the duplicates an at-least-once outbox produces, and map every
//! failure to "unavailable, retry" or "rejected".

use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use async_nats::jetstream::{self, stream};
use async_nats::{ConnectErrorKind, ConnectOptions, HeaderMap};
use futures_util::StreamExt;
use sagat_application::maintenance::{EventPublisher, PublishError};
use sagat_application::worker::wake::{RemoteWake, WakeKey, WakePublisher, WakeRegistry};
use sagat_domain::identity::{NamespaceId, TenantId};
use tokio::sync::OnceCell;
use tracing::Instrument;

/// Subjects of the stream: everything the platform publishes lives under this prefix.
pub const SUBJECT_FILTER: &str = "sagat.v1.>";

/// Core NATS subject used only for best-effort worker wakes. JetStream never stores it.
pub const WAKE_SUBJECT_FILTER: &str = "sagat.wake.v1.>";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const INITIAL_RECONNECT_BACKOFF: Duration = Duration::from_secs(1);
const MAX_RECONNECT_BACKOFF: Duration = Duration::from_secs(300);

/// How to reach NATS and how the stream is kept.
#[derive(Clone)]
pub struct NatsConfig {
    /// `nats://host:port`. May carry credentials, so it is never logged or put in `Debug`.
    pub url: String,
    /// Name of the JetStream stream that holds the platform's subjects.
    pub stream: String,
    /// Path to a `.creds` file (JWT and NKey seed), when the server requires authentication.
    pub credentials_file: Option<String>,
    /// Refuse to connect without TLS.
    pub require_tls: bool,
    /// How long a message is kept for consumers that were away.
    pub max_age: Duration,
    /// Window in which the server drops a message id it has already seen.
    pub duplicate_window: Duration,
    /// Copies of the stream in a cluster (1 for a single node).
    pub replicas: usize,
    /// How long to wait for the server's acknowledgement of one message.
    pub ack_timeout: Duration,
}

impl NatsConfig {
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            stream: "SAGAT".to_owned(),
            credentials_file: None,
            require_tls: false,
            max_age: Duration::from_secs(3600),
            duplicate_window: Duration::from_secs(120),
            replicas: 1,
            ack_timeout: Duration::from_secs(5),
        }
    }
}

impl std::fmt::Debug for NatsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NatsConfig")
            .field("url", &"<redacted>")
            .field("stream", &self.stream)
            .field("credentials_file", &self.credentials_file.is_some())
            .field("require_tls", &self.require_tls)
            .finish_non_exhaustive()
    }
}

/// Why the adapter could not be set up.
#[derive(Debug, thiserror::Error)]
pub enum NatsError {
    /// The URL or credentials are unusable; never contains them.
    #[error("invalid NATS configuration: {0}")]
    Config(&'static str),
    #[error("could not connect to NATS")]
    Connect,
}

/// A JetStream publisher. Cloning is cheap and shares the connection.
#[derive(Clone)]
pub struct NatsPublisher {
    jetstream: jetstream::Context,
    config: NatsConfig,
    stream_ready: std::sync::Arc<OnceCell<()>>,
}

impl std::fmt::Debug for NatsPublisher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NatsPublisher")
            .field("stream", &self.config.stream)
            .finish_non_exhaustive()
    }
}

impl NatsPublisher {
    /// Connects without waiting: the client keeps retrying in the background, so the engine starts
    /// (and keeps accumulating its outbox) while NATS is down. The stream is created on first use.
    ///
    /// # Errors
    /// [`NatsError`] for an unusable configuration.
    pub async fn connect(config: NatsConfig) -> Result<Self, NatsError> {
        if config.url.trim().is_empty() {
            return Err(NatsError::Config("the URL is empty"));
        }
        if config.stream.is_empty()
            || !config
                .stream
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        {
            return Err(NatsError::Config("the stream name is invalid"));
        }
        let mut options = ConnectOptions::new()
            .retry_on_initial_connect()
            .connection_timeout(Duration::from_secs(5))
            .name("sagat-execution-engine")
            .require_tls(config.require_tls)
            .event_callback(|event| async move {
                // Events carry no addresses or credentials.
                tracing::debug!(event = %event, "NATS connection event");
            });
        if let Some(path) = &config.credentials_file {
            options = options
                .credentials_file(path)
                .await
                .map_err(|_| NatsError::Config("the credentials file cannot be read"))?;
        }
        let client = options
            .connect(config.url.as_str())
            .await
            .map_err(|_| NatsError::Connect)?;
        Ok(Self {
            jetstream: jetstream::ContextBuilder::new()
                .timeout(config.ack_timeout)
                .build(client),
            config,
            stream_ready: std::sync::Arc::new(OnceCell::new()),
        })
    }

    /// Creates the stream if it is missing (idempotent). Called before the first publish.
    async fn ensure_stream(&self) -> Result<(), PublishError> {
        self.stream_ready
            .get_or_try_init(|| async {
                self.jetstream
                    .get_or_create_stream(stream::Config {
                        name: self.config.stream.clone(),
                        subjects: vec![SUBJECT_FILTER.to_owned()],
                        retention: stream::RetentionPolicy::Limits,
                        storage: stream::StorageType::File,
                        max_age: self.config.max_age,
                        duplicate_window: self.config.duplicate_window,
                        num_replicas: self.config.replicas,
                        ..Default::default()
                    })
                    .await
                    .map(|_| ())
                    .map_err(|error| {
                        tracing::warn!(%error, "could not ensure the JetStream stream");
                        PublishError::Unavailable
                    })
            })
            .await
            .copied()
    }

    /// The stream, for consumers (tests, tooling).
    ///
    /// # Errors
    /// [`PublishError::Unavailable`] when NATS cannot be reached.
    pub async fn stream(&self) -> Result<jetstream::stream::Stream, PublishError> {
        self.ensure_stream().await?;
        self.jetstream
            .get_stream(&self.config.stream)
            .await
            .map_err(|_| PublishError::Unavailable)
    }
}

impl EventPublisher for NatsPublisher {
    async fn publish(
        &self,
        subject: &str,
        message_id: &str,
        payload: &[u8],
    ) -> Result<(), PublishError> {
        if !subject.starts_with("sagat.v1.") {
            return Err(PublishError::Rejected(
                "the subject is outside the platform's",
            ));
        }
        let mut headers = HeaderMap::new();
        headers.insert("Nats-Msg-Id", message_id);
        // One bound for everything the call may wait on (creating the stream included), so an
        // unreachable broker costs one acknowledgement timeout, not several.
        let attempt = async {
            self.ensure_stream().await?;
            let ack = self
                .jetstream
                .publish_with_headers(subject.to_owned(), headers, payload.to_vec().into())
                .await
                .map_err(|error| {
                    tracing::debug!(%error, "JetStream publish failed");
                    PublishError::Unavailable
                })?;
            ack.await.map_err(|error| {
                tracing::debug!(%error, "JetStream did not acknowledge");
                PublishError::Unavailable
            })
        };
        match tokio::time::timeout(self.config.ack_timeout, attempt).await {
            Ok(Ok(_ack)) => Ok(()),
            Ok(Err(error)) => Err(error),
            Err(_) => {
                tracing::debug!("JetStream publish timed out");
                Err(PublishError::Unavailable)
            }
        }
    }
}

/// Authentication for the wake-only Core NATS connection.
///
/// Production uses a credentials file. Development Compose may use its dedicated user and
/// password without putting either value in a URL.
#[derive(Clone)]
pub enum NatsWakeAuth {
    CredentialsFile(String),
    UserPassword { username: String, password: String },
}

impl std::fmt::Debug for NatsWakeAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CredentialsFile(_) => f.write_str("CredentialsFile(<redacted>)"),
            Self::UserPassword { .. } => f.write_str("UserPassword(<redacted>)"),
        }
    }
}

/// Settings for the unstored wake channel.
#[derive(Clone)]
pub struct NatsWakeConfig {
    /// NATS server URL without embedded credentials.
    pub url: String,
    pub auth: NatsWakeAuth,
    /// The publishing process identifier carried as the exact 16-byte payload.
    pub instance_id: [u8; 16],
    /// Maximum number of commits waiting for the background publisher.
    pub queue_capacity: usize,
    /// Refuse a connection whose TLS policy cannot be met.
    pub require_tls: bool,
    /// Verify that an anonymous peer is refused before enabling the transport.
    /// The development profile is the only caller that may turn this off.
    pub verify_anonymous_auth: bool,
}

impl NatsWakeConfig {
    #[must_use]
    pub fn new(url: impl Into<String>, auth: NatsWakeAuth, instance_id: [u8; 16]) -> Self {
        Self {
            url: url.into(),
            auth,
            instance_id,
            queue_capacity: 1_024,
            require_tls: false,
            verify_anonymous_auth: true,
        }
    }

    fn validate(&self) -> Result<(), NatsError> {
        let url = self.url.trim();
        if url.is_empty() {
            return Err(NatsError::Config("the wake URL is empty"));
        }
        if url.contains('@') {
            return Err(NatsError::Config(
                "credentials are not allowed in the wake URL",
            ));
        }
        if self.queue_capacity == 0 {
            return Err(NatsError::Config("the wake queue capacity is zero"));
        }
        match &self.auth {
            NatsWakeAuth::CredentialsFile(path) if path.trim().is_empty() => {
                Err(NatsError::Config("the wake credentials path is empty"))
            }
            NatsWakeAuth::UserPassword { username, password }
                if username.is_empty() || password.is_empty() =>
            {
                Err(NatsError::Config("the wake user or password is empty"))
            }
            _ => Ok(()),
        }
    }
}

impl std::fmt::Debug for NatsWakeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NatsWakeConfig")
            .field("url", &"<redacted>")
            .field("auth", &self.auth)
            .field("instance_id", &"<redacted>")
            .field("queue_capacity", &self.queue_capacity)
            .field("require_tls", &self.require_tls)
            .field("verify_anonymous_auth", &self.verify_anonymous_auth)
            .finish()
    }
}

/// A bounded, best-effort Core NATS publisher and optional subscriber.
pub struct NatsWake {
    outbound: tokio::sync::mpsc::Sender<WakeKey>,
    stop: tokio::sync::watch::Sender<bool>,
    ready: tokio::sync::watch::Receiver<bool>,
    task: tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl std::fmt::Debug for NatsWake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NatsWake").finish_non_exhaustive()
    }
}

impl NatsWake {
    /// Starts the reconnecting transport in the current Tokio runtime and returns immediately.
    /// Broker unavailability leaves the process local-only and never delays a commit.
    ///
    /// `subscribe` is false for the control plane's publish-only credential.
    ///
    /// # Errors
    /// Returns [`NatsError::Config`] before spawning for an unsafe or incomplete setting.
    pub fn connect(
        config: NatsWakeConfig,
        registry: Arc<WakeRegistry>,
        subscribe: bool,
    ) -> Result<Arc<Self>, NatsError> {
        config.validate()?;
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| NatsError::Config("the wake transport needs a Tokio runtime"))?;
        let (outbound, receiver) = tokio::sync::mpsc::channel(config.queue_capacity);
        let (stop, stop_receiver) = tokio::sync::watch::channel(false);
        let (ready_sender, ready) = tokio::sync::watch::channel(false);
        let task = runtime.spawn(run_wake_transport(
            config,
            registry,
            subscribe,
            receiver,
            stop_receiver,
            ready_sender,
        ));
        Ok(Arc::new(Self {
            outbound,
            stop,
            ready,
            task: tokio::sync::Mutex::new(Some(task)),
        }))
    }

    /// Whether the authenticated publisher is active and, when requested, the subscription has
    /// been flushed to the broker.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        *self.ready.borrow()
    }

    /// Waits for the first active transport. Returns false when shutdown wins the wait.
    /// Callers that need a deadline wrap this future in their own bounded stage.
    pub async fn wait_until_ready(&self) -> bool {
        let mut ready = self.ready.clone();
        loop {
            if *ready.borrow_and_update() {
                return true;
            }
            if ready.changed().await.is_err() {
                return false;
            }
        }
    }

    /// Stops reconnecting, flushes an open publisher within a fixed bound, and joins the task.
    pub async fn shutdown(&self) {
        let _ = self.stop.send(true);
        if let Some(mut task) = self.task.lock().await.take()
            && tokio::time::timeout(SHUTDOWN_TIMEOUT, &mut task)
                .await
                .is_err()
        {
            tracing::warn!("NATS wake transport did not stop within its bound");
            task.abort();
            let _ = task.await;
        }
    }
}

impl Drop for NatsWake {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

impl WakePublisher for NatsWake {
    fn publish(&self, key: &WakeKey) {
        if self.outbound.try_send(key.clone()).is_err() {
            metrics::counter!("worker_wake_messages_total", "outcome" => "dropped").increment(1);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum WakeMessageOutcome {
    Received,
    RateLimited,
    AbsentKey,
    Own,
    Malformed,
}

impl WakeMessageOutcome {
    const fn label(&self) -> &'static str {
        match self {
            Self::Received => "received",
            Self::RateLimited => "rate_limited",
            Self::AbsentKey => "absent_key",
            Self::Own => "own",
            Self::Malformed => "malformed",
        }
    }
}

struct WakeSubject {
    tenant_id: TenantId,
    namespace_id: NamespaceId,
    activity_token: [u8; 16],
}

fn wake_subject(key: &WakeKey) -> String {
    let token = key.activity_token();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(32);
    for byte in token {
        encoded.push(char::from(HEX[usize::from(byte >> 4)]));
        encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    format!(
        "sagat.wake.v1.{}.{}.{}",
        key.tenant_id, key.namespace_id, encoded
    )
}

fn parse_wake_subject(subject: &str) -> Option<WakeSubject> {
    let mut parts = subject.split('.');
    if parts.next() != Some("sagat") || parts.next() != Some("wake") || parts.next() != Some("v1") {
        return None;
    }
    let tenant_id = TenantId::from_str(parts.next()?).ok()?;
    let namespace_id = NamespaceId::from_str(parts.next()?).ok()?;
    let encoded = parts.next()?;
    if parts.next().is_some()
        || encoded.len() != 32
        || !encoded
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return None;
    }
    let mut activity_token = [0_u8; 16];
    for (position, byte) in activity_token.iter_mut().enumerate() {
        let start = position * 2;
        *byte = u8::from_str_radix(&encoded[start..start + 2], 16).ok()?;
    }
    Some(WakeSubject {
        tenant_id,
        namespace_id,
        activity_token,
    })
}

mod wake_credentials;
use wake_credentials::wake_permissions;

#[derive(Default)]
struct WakeIngress {
    window: Option<tokio::time::Instant>,
    consumed: u32,
}

impl WakeIngress {
    fn admit(&mut self) -> bool {
        let now = tokio::time::Instant::now();
        if self
            .window
            .is_none_or(|start| now.duration_since(start) >= Duration::from_secs(1))
        {
            self.window = Some(now);
            self.consumed = 0;
        }
        if self.consumed >= 4096 {
            return false;
        }
        self.consumed += 1;
        true
    }
}

fn classify_wake(
    subject: &str,
    payload: &[u8],
    instance_id: [u8; 16],
    remote: impl FnOnce(TenantId, NamespaceId, [u8; 16]) -> RemoteWake,
) -> WakeMessageOutcome {
    if payload.len() != 16 || subject.len() != "sagat.wake.v1.".len() + 36 + 1 + 36 + 1 + 32 {
        return WakeMessageOutcome::Malformed;
    }
    let Some(subject) = parse_wake_subject(subject) else {
        return WakeMessageOutcome::Malformed;
    };
    if payload == instance_id {
        return WakeMessageOutcome::Own;
    }
    match remote(
        subject.tenant_id,
        subject.namespace_id,
        subject.activity_token,
    ) {
        RemoteWake::Absent => WakeMessageOutcome::AbsentKey,
        RemoteWake::Limited => WakeMessageOutcome::RateLimited,
        RemoteWake::Accepted => WakeMessageOutcome::Received,
    }
}

async fn run_wake_transport(
    config: NatsWakeConfig,
    registry: Arc<WakeRegistry>,
    subscribe: bool,
    mut outbound: tokio::sync::mpsc::Receiver<WakeKey>,
    mut stop: tokio::sync::watch::Receiver<bool>,
    ready: tokio::sync::watch::Sender<bool>,
) {
    let mut backoff = INITIAL_RECONNECT_BACKOFF;
    let mut reported_local_only = false;
    loop {
        if stop_requested(&stop) {
            return;
        }
        match establish_wake_connections(&config, subscribe).await {
            Ok(mut connections) => {
                backoff = INITIAL_RECONNECT_BACKOFF;
                ready.send_replace(true);
                metrics::counter!("worker_wake_transport_total", "outcome" => "check_passed")
                    .increment(1);
                if run_connected(
                    &config,
                    &registry,
                    &mut connections,
                    &mut outbound,
                    &mut stop,
                )
                .await
                {
                    ready.send_replace(false);
                    shutdown_connections(&connections).await;
                    return;
                }
                ready.send_replace(false);
                shutdown_connections(&connections).await;
            }
            Err(()) => {
                ready.send_replace(false);
                metrics::counter!("worker_wake_transport_total", "outcome" => "check_failed")
                    .increment(1);
                if !reported_local_only {
                    reported_local_only = true;
                    metrics::counter!("worker_wake_transport_total", "outcome" => "local_only")
                        .increment(1);
                    tracing::warn!("NATS wake transport is local-only; the broker check failed");
                }
                while outbound.try_recv().is_ok() {
                    metrics::counter!("worker_wake_messages_total", "outcome" => "dropped")
                        .increment(1);
                }
            }
        }
        if !wait_for_retry(
            tokio::time::Instant::now() + backoff,
            &mut outbound,
            &mut stop,
        )
        .await
        {
            return;
        }
        backoff = backoff.saturating_mul(2).min(MAX_RECONNECT_BACKOFF);
    }
}

async fn wait_for_retry(
    deadline: tokio::time::Instant,
    outbound: &mut tokio::sync::mpsc::Receiver<WakeKey>,
    stop: &mut tokio::sync::watch::Receiver<bool>,
) -> bool {
    loop {
        tokio::select! {
            result = stop.changed() => {
                if result.is_err() || stop_requested(stop) {
                    return false;
                }
            }
            () = tokio::time::sleep_until(deadline) => return true,
            key = outbound.recv() => {
                if key.is_none() {
                    return false;
                }
                metrics::counter!("worker_wake_messages_total", "outcome" => "dropped")
                    .increment(1);
            }
        }
    }
}

struct WakeConnections {
    publisher: async_nats::Client,
    subscriber: Option<(async_nats::Client, async_nats::Subscriber)>,
    disconnected: tokio::sync::mpsc::Receiver<()>,
}

async fn establish_wake_connections(
    config: &NatsWakeConfig,
    subscribe: bool,
) -> Result<WakeConnections, ()> {
    if config.verify_anonymous_auth && !anonymous_is_refused(config).await {
        return Err(());
    }
    let credentials = match &config.auth {
        NatsWakeAuth::CredentialsFile(path) => {
            use tokio::io::AsyncReadExt;
            let file = tokio::fs::File::open(path).await.map_err(|_| ())?;
            let mut content = String::new();
            file.take(65537)
                .read_to_string(&mut content)
                .await
                .map_err(|_| ())?;
            if content.len() > 65536 || !wake_permissions(&content, subscribe) {
                return Err(());
            }
            Some(content)
        }
        NatsWakeAuth::UserPassword { .. } => None,
    };
    let (disconnected_sender, disconnected) = tokio::sync::mpsc::channel(1);
    let publisher = connect_wake_client(
        config,
        credentials.as_deref(),
        "sagat-wake-publisher",
        disconnected_sender.clone(),
    )
    .await?;
    let subscriber = if subscribe {
        let client = connect_wake_client(
            config,
            credentials.as_deref(),
            "sagat-wake-subscriber",
            disconnected_sender,
        )
        .await?;
        let subscriber = client
            .subscribe(WAKE_SUBJECT_FILTER)
            .await
            .map_err(|_| ())?;
        tokio::time::timeout(CONNECT_TIMEOUT, client.flush())
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        Some((client, subscriber))
    } else {
        None
    };
    Ok(WakeConnections {
        publisher,
        subscriber,
        disconnected,
    })
}

async fn anonymous_is_refused(config: &NatsWakeConfig) -> bool {
    let attempt = ConnectOptions::new()
        .connection_timeout(CONNECT_TIMEOUT)
        .require_tls(config.require_tls)
        .name("sagat-wake-auth-check")
        .connect(config.url.as_str());
    match tokio::time::timeout(CONNECT_TIMEOUT, attempt).await {
        Ok(Err(error)) => matches!(error.kind(), ConnectErrorKind::AuthorizationViolation),
        Ok(Ok(client)) => {
            let _ = client.drain().await;
            false
        }
        Err(_) => false,
    }
}

async fn connect_wake_client(
    config: &NatsWakeConfig,
    credentials: Option<&str>,
    name: &'static str,
    disconnected: tokio::sync::mpsc::Sender<()>,
) -> Result<async_nats::Client, ()> {
    let options = ConnectOptions::new()
        .connection_timeout(CONNECT_TIMEOUT)
        .require_tls(config.require_tls)
        .name(name)
        .subscription_capacity(64)
        .max_reconnects(1)
        .event_callback(move |event| {
            let disconnected = disconnected.clone();
            async move {
                if matches!(
                    event,
                    async_nats::Event::Disconnected
                        | async_nats::Event::Closed
                        | async_nats::Event::SlowConsumer(_)
                ) {
                    let _ = disconnected.try_send(());
                }
            }
        });
    let options = match &config.auth {
        NatsWakeAuth::CredentialsFile(_) => options
            .credentials(credentials.ok_or(())?)
            .map_err(|_| ())?,
        NatsWakeAuth::UserPassword { username, password } => {
            options.user_and_password(username.clone(), password.clone())
        }
    };
    tokio::time::timeout(CONNECT_TIMEOUT, options.connect(config.url.as_str()))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}

async fn run_connected(
    config: &NatsWakeConfig,
    registry: &WakeRegistry,
    connections: &mut WakeConnections,
    outbound: &mut tokio::sync::mpsc::Receiver<WakeKey>,
    stop: &mut tokio::sync::watch::Receiver<bool>,
) -> bool {
    if let Some((_client, subscriber)) = connections.subscriber.as_mut() {
        let mut ingress = WakeIngress::default();
        loop {
            tokio::select! {
                result = stop.changed() => {
                    return result.is_err() || stop_requested(stop);
                }
                key = outbound.recv() => {
                    let Some(key) = key else { return true; };
                    publish_wake(config, &connections.publisher, &key).await;
                }
                disconnected = connections.disconnected.recv() => {
                    let _ = disconnected;
                    return false;
                }
                message = subscriber.next() => {
                    let Some(message) = message else { return false; };
                    if !ingress.admit() {
                        metrics::counter!("worker_wake_messages_total", "outcome" => "rate_limited").increment(1);
                        // Close the subscription and wait out the reconnect backoff. Continuing
                        // to drain the queue here would do work for every excess message.
                        return false;
                    }
                    let span = tracing::info_span!("nats_wake_receive",
                        trace_id = %sagat_telemetry::TraceId::generate(), otel.kind = "consumer");
                    let _guard = span.enter();
                    let outcome = classify_wake(
                        message.subject.as_str(),
                        &message.payload,
                        config.instance_id,
                        |tenant_id, namespace_id, activity_token| {
                            registry.remote(tenant_id, namespace_id, activity_token)
                        },
                    );
                    metrics::counter!(
                        "worker_wake_messages_total",
                        "outcome" => outcome.label()
                    )
                    .increment(1);
                }
            }
        }
    }
    loop {
        tokio::select! {
            result = stop.changed() => {
                return result.is_err() || stop_requested(stop);
            }
            key = outbound.recv() => {
                let Some(key) = key else { return true; };
                publish_wake(config, &connections.publisher, &key).await;
            }
            disconnected = connections.disconnected.recv() => {
                let _ = disconnected;
                return false;
            }
        }
    }
}

async fn publish_wake(config: &NatsWakeConfig, publisher: &async_nats::Client, key: &WakeKey) {
    if publisher.connection_state() != async_nats::connection::State::Connected {
        metrics::counter!("worker_wake_messages_total", "outcome" => "dropped").increment(1);
        return;
    }
    let span = tracing::info_span!("nats_wake_publish",
        trace_id = %sagat_telemetry::TraceId::generate(), otel.kind = "producer");
    match publisher
        .publish(wake_subject(key), config.instance_id.to_vec().into())
        .instrument(span)
        .await
    {
        Ok(()) => {
            metrics::counter!("worker_wake_messages_total", "outcome" => "published").increment(1)
        }
        Err(_) => {
            metrics::counter!("worker_wake_messages_total", "outcome" => "dropped").increment(1)
        }
    }
}

async fn shutdown_connections(connections: &WakeConnections) {
    let shutdown = async {
        let _ = connections.publisher.flush().await;
        let _ = connections.publisher.drain().await;
        if let Some((subscriber, _)) = &connections.subscriber {
            let _ = subscriber.drain().await;
        }
    };
    let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, shutdown).await;
}

fn stop_requested(stop: &tokio::sync::watch::Receiver<bool>) -> bool {
    *stop.borrow()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sagat_application::worker::wake::RemoteWake;
    use sagat_domain::identity::{NamespaceId, TenantId};
    use std::str::FromStr;

    #[test]
    fn the_configuration_never_prints_the_url_or_the_credentials_path() {
        let sensitive = "x".repeat(16);
        let mut config = NatsConfig::new(format!("nats://user:{sensitive}@nats.internal:4222"));
        config.credentials_file = Some(format!("/etc/nats/{sensitive}.creds"));
        let shown = format!("{config:?}");
        assert!(
            !shown.contains(&sensitive) && !shown.contains("nats.internal"),
            "{shown}"
        );
    }

    #[tokio::test]
    async fn an_unusable_configuration_is_refused_before_connecting() {
        assert!(matches!(
            NatsPublisher::connect(NatsConfig::new("  ")).await,
            Err(NatsError::Config(_))
        ));
        let mut bad_stream = NatsConfig::new("nats://127.0.0.1:1");
        bad_stream.stream = "has space".to_owned();
        assert!(matches!(
            NatsPublisher::connect(bad_stream).await,
            Err(NatsError::Config(_))
        ));
        let mut no_file = NatsConfig::new("nats://127.0.0.1:1");
        no_file.credentials_file = Some("/definitely/not/here.creds".to_owned());
        assert!(matches!(
            NatsPublisher::connect(no_file).await,
            Err(NatsError::Config(_))
        ));
    }

    fn wake_key() -> WakeKey {
        WakeKey {
            tenant_id: TenantId::from_str("018d6c76-e7d7-7aa2-9407-0a2ef39a7b11").expect("tenant"),
            namespace_id: NamespaceId::from_str("018d6c76-e7d7-7aa2-9407-0a2ef39a7b12")
                .expect("namespace"),
            activity: "charge.card".to_owned(),
        }
    }

    #[test]
    fn the_wake_subject_round_trips_and_stays_outside_jetstream() {
        let key = wake_key();
        let subject = wake_subject(&key);
        assert!(subject.starts_with("sagat.wake.v1."));
        assert!(!subject.starts_with("sagat.v1."));
        let parsed = parse_wake_subject(&subject).expect("valid wake subject");
        assert_eq!(parsed.tenant_id, key.tenant_id);
        assert_eq!(parsed.namespace_id, key.namespace_id);
        assert_eq!(parsed.activity_token, key.activity_token());

        for malformed in [
            "sagat.wake.v1",
            "sagat.wake.v1.not-a-uuid.018d6c76-e7d7-7aa2-9407-0a2ef39a7b12.00000000000000000000000000000000",
            "sagat.wake.v1.018d6c76-e7d7-7aa2-9407-0a2ef39a7b11.018d6c76-e7d7-7aa2-9407-0a2ef39a7b12.0000000000000000000000000000000",
            "sagat.wake.v1.018d6c76-e7d7-7aa2-9407-0a2ef39a7b11.018d6c76-e7d7-7aa2-9407-0a2ef39a7b12.0000000000000000000000000000000G",
            "sagat.wake.v1.018d6c76-e7d7-7aa2-9407-0a2ef39a7b11.018d6c76-e7d7-7aa2-9407-0a2ef39a7b12.00000000000000000000000000000000.extra",
        ] {
            assert!(parse_wake_subject(malformed).is_none(), "{malformed}");
        }
    }

    #[test]
    fn only_the_exact_wake_role_is_accepted_even_if_another_file_is_copied() {
        use base64::Engine as _;
        use serde_json::json;
        let credentials = |claims| {
            let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .encode(json!({"nats":claims}).to_string());
            format!(
                "-----BEGIN NATS USER JWT-----\nheader.{payload}.signature\n------END NATS USER JWT------\n"
            )
        };
        let allow = json!({"allow":[WAKE_SUBJECT_FILTER]});
        let engine = json!({"type":"user","pub":allow,"sub":allow,"payload":16});
        let plane = json!({"type":"user","pub":allow,"sub":{"deny":[">"]},"payload":16});
        assert!(!wake_permissions(
            &credentials(json!({"type":"user","pub":allow,"sub":allow})),
            true
        ));
        assert!(wake_permissions(&credentials(engine.clone()), true));
        assert!(wake_permissions(&credentials(plane.clone()), false));
        assert!(!wake_permissions(&credentials(engine.clone()), false));
        assert!(!wake_permissions(&credentials(plane), true));
        for (field, value) in [
            ("pub", json!({"allow":["sagat.v1.>"]})),
            ("pub", json!({"allow":[WAKE_SUBJECT_FILTER, ">"]})),
            ("sub", json!({})),
            ("resp", json!({"max":1})),
            ("bearer_token", json!(true)),
            ("payload", json!(-1)),
            ("payload", json!(17)),
        ] {
            let mut broad = engine.clone();
            broad[field] = value;
            assert!(!wake_permissions(&credentials(broad), true));
        }
        assert!(!wake_permissions("invalid", true));
    }

    #[tokio::test(start_paused = true)]
    async fn malformed_and_absent_key_floods_share_one_ingress_budget() {
        let mut ingress = WakeIngress::default();
        let valid = wake_subject(&wake_key());
        for i in 0..4096 {
            assert!(ingress.admit());
            let subject = if i % 2 == 0 { "bad" } else { &valid };
            let _ = classify_wake(subject, &[2; 16], [1; 16], |_, _, _| RemoteWake::Absent);
        }
        assert!(!ingress.admit());
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(ingress.admit());
    }

    #[test]
    fn short_and_long_wake_payloads_are_malformed() {
        let subject = wake_subject(&wake_key());
        for payload in [&[0_u8; 15][..], &[0_u8; 17][..]] {
            assert_eq!(
                classify_wake(&subject, payload, [1; 16], |_, _, _| {
                    panic!("a malformed payload must not touch the registry")
                }),
                WakeMessageOutcome::Malformed
            );
        }
    }

    #[test]
    fn a_process_drops_its_own_wake_before_touching_the_registry() {
        let subject = wake_subject(&wake_key());
        assert_eq!(
            classify_wake(&subject, &[7; 16], [7; 16], |_, _, _| {
                panic!("an own message must not touch the registry")
            }),
            WakeMessageOutcome::Own
        );
    }

    #[test]
    fn the_registry_result_selects_the_received_metric_outcome() {
        let subject = wake_subject(&wake_key());
        for (remote, expected) in [
            (RemoteWake::Absent, WakeMessageOutcome::AbsentKey),
            (RemoteWake::Limited, WakeMessageOutcome::RateLimited),
            (RemoteWake::Accepted, WakeMessageOutcome::Received),
        ] {
            assert_eq!(
                classify_wake(&subject, &[8; 16], [7; 16], |_, _, _| remote),
                expected
            );
        }
    }

    #[test]
    fn wake_configuration_rejects_credentials_in_the_url_and_redacts_auth() {
        let sensitive = "x".repeat(16);
        let embedded = NatsWakeConfig::new(
            format!("nats://wake:{sensitive}@nats.internal:4222"),
            NatsWakeAuth::UserPassword {
                username: "wake-engine".to_owned(),
                password: sensitive.clone(),
            },
            [1; 16],
        );
        assert!(matches!(embedded.validate(), Err(NatsError::Config(_))));

        let config = NatsWakeConfig::new(
            "nats://nats.internal:4222",
            NatsWakeAuth::CredentialsFile("/etc/sagat/nats-wake/nats.creds".to_owned()),
            [1; 16],
        );
        let shown = format!("{config:?}");
        assert!(!shown.contains("nats.internal"), "{shown}");
        assert!(!shown.contains("nats.creds"), "{shown}");
    }

    #[tokio::test(start_paused = true)]
    async fn queued_messages_do_not_bypass_the_broker_check_backoff() {
        let (sender, mut receiver) = tokio::sync::mpsc::channel(2);
        sender.send(wake_key()).await.expect("queue one wake");
        let (_stop, mut stopped) = tokio::sync::watch::channel(false);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        let waiting =
            tokio::spawn(
                async move { wait_for_retry(deadline, &mut receiver, &mut stopped).await },
            );

        tokio::task::yield_now().await;
        assert!(!waiting.is_finished());
        tokio::time::advance(Duration::from_secs(9)).await;
        tokio::task::yield_now().await;
        assert!(!waiting.is_finished());
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(waiting.await.expect("backoff task"));
    }
}
