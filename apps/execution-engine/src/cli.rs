//! Command-line parsing: two subcommands and no flags.

/// What the process was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Run the worker API, the scheduler and the outbox dispatcher (the default).
    Serve,
    /// Probe the local liveness endpoint; for container health checks.
    Healthcheck,
    Help,
    Version,
}

/// The arguments were not understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

/// Parses `argv` without the program name.
///
/// # Errors
/// [`UsageError`] for an unknown subcommand or extra arguments.
pub fn parse(args: &[String]) -> Result<Command, UsageError> {
    let mut args = args.iter().map(String::as_str);
    let command = match args.next() {
        None | Some("serve") => Command::Serve,
        Some("healthcheck") => Command::Healthcheck,
        Some("help" | "--help" | "-h") => Command::Help,
        Some("version" | "--version" | "-V") => Command::Version,
        Some(other) => return Err(UsageError(format!("unknown command '{other}'"))),
    };
    match args.next() {
        None => Ok(command),
        Some(extra) => Err(UsageError(format!("unexpected argument '{extra}'"))),
    }
}

pub const USAGE: &str = "\
Sagat Octopus Orchestrator execution engine

USAGE:
    execution-engine [COMMAND]

COMMANDS:
    serve         Run the worker gRPC API, the scheduler and the outbox dispatcher (default)
    healthcheck   Probe the local liveness endpoint (GET /livez); exit 0 when alive
    version       Print the version
    help          Print this message

ENVIRONMENT (shared with the control plane):
    DATABASE_URL                      PostgreSQL URL (required; never logged). Use the runtime role
                                      (sagat_app): outside SAGAT_ENV=dev the engine refuses to start
                                      with a role that could rewrite the audit trail.
    SAGAT_ENV                         dev | staging | prod            [prod]
    SAGAT_LOG_FORMAT                  json | pretty                   [json]
    SAGAT_DB_MAX_CONNECTIONS          pool size                       [10]
    SAGAT_DB_STATEMENT_TIMEOUT_MS     per-statement server timeout    [5000]
    SAGAT_OIDC_ISSUER / _AUDIENCE / _JWKS_URI   worker identity verification (required)
    SAGAT_OIDC_TENANT_CLAIM, SAGAT_OIDC_REQUIRED_TYP, SAGAT_ALLOW_INSECURE_JWKS_HTTP (dev only)
    SAGAT_OIDC_TENANT_ISSUERS   issuers trusted for one tenant each, the same list as the control plane

ENVIRONMENT (serve):
    SAGAT_GRPC_ADDR                   worker API listen address       [127.0.0.1:9000]
    SAGAT_GRPC_REQUEST_TIMEOUT_SECS   upper bound for one call        [30]
    SAGAT_GRPC_MAX_CONNECTIONS        open connections, all clients   [2048]
    SAGAT_GRPC_MAX_CONNECTIONS_PER_PEER   open connections, one address (IPv6: its /64) [256]
    SAGAT_GRPC_FIRST_BYTE_TIMEOUT_SECS    close a new connection that sends nothing [10]
    SAGAT_GRPC_IDLE_TIMEOUT_SECS      close a connection silent this long [300]
    SAGAT_GRPC_TLS_HANDSHAKE_TIMEOUT_SECS   give up on a TLS handshake after [10]
    SAGAT_GRPC_MAX_CONNECTION_AGE_SECS    ask a connection to reconnect after [1800]
    SAGAT_GRPC_MAX_IN_FLIGHT          calls running at once; polls shed at 3/4 [1024]
    SAGAT_GRPC_MAX_LOG_CALLS          AppendStepLogs calls running at once, apart from the others; more
                                      than half the pool is refused [half of SAGAT_DB_MAX_CONNECTIONS, at least 1]
    SAGAT_STEP_LOGS_ENABLED           capture step logs: off, workers are told capture is off and every
                                      batch is answered STOP_CAPTURE [false]
    SAGAT_STEP_LOGS_TENANT_CALLS      step-log batches of one tenant at once; at most the cap above [7]
    SAGAT_GRPC_TLS_CERT_FILE / _KEY_FILE   serve the worker API over TLS (PEM files)
    SAGAT_GRPC_TLS_CLIENT_CA_FILE     also require client certificates signed by this CA (mTLS)
    SAGAT_SECRETS_KEYS                key ring that opens secrets for workers: id:base64,id2:base64
    SAGAT_GRPC_ALLOW_PLAINTEXT_SECRETS  allow secrets without TLS here (TLS terminated in front)
    SAGAT_RATE_LIMIT_RPS / _BURST     per-tenant worker budget        [2000 / 4000]
    SAGAT_SUBJECT_RATE_LIMIT_RPS / _BURST   per-identity budget       [200 / 400]
    SAGAT_LEASE_TTL_SECS              lease without a heartbeat       [30]
    SAGAT_SESSION_TTL_SECS            idle worker session lifetime    [3600]
    SAGAT_COMPENSATION_BREAKER_THRESHOLD  consecutive failed compensations of an activity that
                                      stop it being leased; 0 turns the breaker off [5]
    SAGAT_COMPENSATION_BREAKER_OPEN_SECS      how long it stays open, then one probe [30]
    SAGAT_COMPENSATION_BREAKER_MAX_OPEN_SECS  longest it stays open (doubles per failure) [300]
    SAGAT_POLL_SPREAD                 spread contended polls          [false]
    SAGAT_POLL_BOUND                  contended probes, 0 disables    [0]
    SAGAT_WAKE                        wake idle streams on commit    [false]
    SAGAT_NATS_WAKE_CREDENTIALS_FILE  dedicated wake credentials for NATS
    SAGAT_POLL_IDLE_RETRY_MS          retry hint when nothing is ready [500]
    SAGAT_SCHEDULER_INTERVAL_MS       pause between idle scheduler ticks [500]
    SAGAT_SCHEDULER_BATCH             candidates per pass per tick (1-5000) [200]
    SAGAT_SCHEDULES_ENABLED           fire schedules from this replica [true]
    SAGAT_SCHEDULES_AUTO_HANDOVER     the deployment runs the job of the automatic handover; exported only, as
                                      trigger_schedule_auto_handover_expected, for the alert on a job that never writes [true]
    SAGAT_LAKE_ENABLED                let a run carry an Apache Iceberg write; the control plane has the same switch [false]
    SAGAT_LEASE_WITHDRAWAL            on|off: write new lease withdrawals (docs/runbooks/lease-withdrawal.md) [on]
    SAGAT_SCHEDULES_BATCH             due schedules per round (1-5000) [100]
    SAGAT_SCHEDULES_POLL_MS           pause when a round found nothing [1000]
    SAGAT_BATCHES_ENABLED             run batch jobs from this replica [false]
    SAGAT_BATCHES_BATCH               due batch jobs per round (1-5000) [100]
    SAGAT_BATCHES_ROUND_ACTIONS       steps one round takes over all its jobs (1-1000) [100]
    SAGAT_BATCHES_POLL_MS             pause when a round found nothing, cut short when a job's next slot comes [1000]
    SAGAT_RESET_CANCEL_SOURCE_ENABLED complete resets that wait for their source run to end from this replica (the
                                      control plane accepts them under the same variable) [false]
    SAGAT_RESET_CANCEL_SOURCE_BATCH   pending resets completed per round (1-1000) [100]
    SAGAT_RESET_CANCEL_SOURCE_PER_TENANT  pending resets of any one tenant a round takes (1-1000) [10]
    SAGAT_RESET_CANCEL_SOURCE_EXPIRY_SECS  how long a pending reset waits for its source to end, from its request,
                                      before it fails SOURCE_DID_NOT_END and frees its place; only the engine reads
                                      it (3600-604800: an hour to seven days) [86400]
    SAGAT_RESET_CANCEL_SOURCE_POLL_MS pause when a round found nothing [1000]
    SAGAT_SCHEDULER_CONCURRENCY       candidates of one pass acted on at once (1-64) [8]
    SAGAT_SCHEDULER_FAIRNESS          share each pass between tenants by weight; false takes the oldest
                                      candidates only (a diagnostic, for measuring) [true]
    SAGAT_SCHEDULER_DISCOVERY_REST_MS the least a pass (and the outbox dispatcher) rests its search for
                                      other tenants after one that found nobody new (it rests ten times
                                      what the search took if that is longer); a tenant that arrives
                                      behind a burst waits that long (0: never rests, max 60000) [100]
    SAGAT_SHARD_LEASE_SECS            how long a replica's hold on its scheduler shards lasts
                                      without being renewed; a crashed replica's work is taken
                                      over this long after it stops (3-600) [15]
    SAGAT_REPLICA_ID                  names the replica in the shard leases (e.g. the pod name) [engine]
    SAGAT_WORKER_POOLS                pools whose queue lag is measured: name=activity,activity;name=...
                                      (gauges pool_queue_lag_seconds and pool_ready_steps, by pool)
    SAGAT_HOUSEKEEPING_INTERVAL_SECS  purge expired records every     [300]
    SAGAT_LIVENESS_GRACE_SECS         /livez fails when no scheduler tick finished for this long [30]
    SAGAT_EVENT_TRANSPORT             nats, redis or none; unset preserves optional NATS URL
    SAGAT_REDIS_URL                   redis(s):// endpoint, DB0-15; TLS outside dev (explicit redis)
    SAGAT_REDIS_STREAM                internal stream key (1-512 chars) [sagat:v1:events]
    SAGAT_REDIS_STREAM_MAXLEN         exact MAXLEN (1-10000000)         [100000]
    SAGAT_REDIS_TIMEOUT_SECS          connect/publish deadline (1-30s) [5]
    SAGAT_NATS_URL                    JetStream URL; required for explicit nats selection
    SAGAT_NATS_STREAM                 stream name                     [SAGAT]
    SAGAT_NATS_CREDENTIALS_FILE       .creds file for NATS authentication
    SAGAT_NATS_REQUIRE_TLS            refuse plaintext NATS           [true outside dev]
    SAGAT_OUTBOX_BATCH                messages per dispatch round (1-5000) [100]
    SAGAT_OUTBOX_POLL_MS              pause between idle dispatch rounds [250]
    SAGAT_ADMIN_ADDR                  /metrics, /livez, /readyz listener, or 'off' [127.0.0.1:9091]

ENVIRONMENT (healthcheck):
    SAGAT_HEALTHCHECK_ADDR            address to probe                [127.0.0.1:9091]
";
