//! The execution engine process: the worker gRPC API, the scheduler loop and the outbox dispatcher
//! over one PostgreSQL database.
//!
//! `main.rs` only parses arguments and the environment; everything testable lives here.
//!
//! Replicas are interchangeable. Claims are `FOR UPDATE SKIP LOCKED`, scheduler commands are
//! re-checked under the run's row lock, and outbox messages are claimed with a visibility timeout,
//! so running several engines is safe (only redundant where work is shared).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use sagat_api_grpc::{WorkerGrpc, serve as serve_grpc, worker_service};
use sagat_api_http::{AppState, TokenVerifier};
use sagat_application::batch_executor::{BatchExecutor, ExecutorSettings};
use sagat_application::blobs::BlobService;
use sagat_application::clock::SystemClock;
use sagat_application::entropy::SystemEntropy;
use sagat_application::execution::{DefinitionCache, Engine};
use sagat_application::identity::IdentityService;
use sagat_application::instances::InstanceKind;
use sagat_application::reset_completion::ResetCompleter;
use sagat_application::runs::RunService;
use sagat_application::schedule_firing::ScheduleFiring;
use sagat_application::schedule_triggers::TriggerReconciler;
use sagat_application::worker::WorkerService;
use sagat_control_plane::config::{self, Config, Environment};
use sagat_control_plane::{
    METRICS_UPKEEP_INTERVAL, RunError, admin_router_with, open_pool, spawn_metrics_upkeep, stopped,
};
use sagat_domain::schedules::Ceilings;
use sagat_infra_blobstore::build_backend;
use sagat_infra_ir::schedule_calendar::SpecCalendar;
use sagat_infra_ir::{JsonEvaluator, JsonIrCodec};
use sagat_infra_nats::NatsPublisher;
use sagat_infra_postgres::{
    DatabaseClock, PgBatchStore, PgBlobCatalog, PgIdentityStore, PgRunStore, PgScheduleStore,
    spawn_pool_metrics,
};
use sagat_scheduler::{
    BatchPass, DeliveryWorker, EventDispatcher, Keeper, Monitor, OutboxDispatcher, Placement,
    ProjectorSettings, ResetPass, Round, SchedulePass, Scheduler, TelemetryProjector, TriggerPass,
    TriggerSettings,
};
use sagat_telemetry::Metrics;
use tokio::net::TcpListener;
use tokio::sync::watch;

pub mod capabilities;
pub mod cli;
pub mod loops;
pub mod settings;
mod supervision;

pub use sagat_control_plane::{probe, shutdown_signal};
pub use settings::EngineConfig;

use loops::{
    EngineBatches, EngineDeliveries, EngineDispatcher, EngineEvents, EngineKeeper, EngineMonitor,
    EngineProjector, EngineResets, EngineScheduler, EngineSchedules, EngineTriggers, Health,
};
use supervision::CriticalTasks;

/// Parsed workflow versions kept in memory (they are immutable, so they never go stale).
const DEFINITION_CACHE_ENTRIES: usize = 1024;
/// A failed or requested shutdown may finish in-flight work and release shard leases for this long.
/// Past the deadline tasks are aborted so a broken cleanup path cannot leave the process wedged.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(30);

/// Runs the engine until `shutdown` completes, then stops the loops and drains in-flight calls.
///
/// # Errors
/// Fails fast, before listening, on an unusable database, role or authentication setup.
pub async fn serve(
    config: &Config,
    engine: &EngineConfig,
    grpc_listener: TcpListener,
    admin_listener: Option<TcpListener>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> Result<(), RunError> {
    // Plaintext key URLs let anyone on the path forge identities: development only.
    if engine.auth.allow_insecure_jwks_http && config.environment != Environment::Dev {
        return Err(RunError::Refused(
            "SAGAT_ALLOW_INSECURE_JWKS_HTTP is only allowed when SAGAT_ENV=dev",
        ));
    }
    // Everything checkable without the database comes first.
    let verifier = TokenVerifier::from_config(&engine.auth, engine.grpc.max_in_flight)
        .map_err(|e| RunError::Auth(e.to_string()))?;
    // The instance id names this replica's pools before they open, so that its connections, its step-log quota leases
    // and its step-log wait slots are attributable to it in `pg_stat_activity` (design 041, task T041-5).
    let instance = sagat_control_plane::registry::new_instance_id();
    let pool = open_pool(
        &config.database,
        config.database.statement_timeout,
        sagat_infra_postgres::PoolName::Instance(instance),
    )
    .await?;
    let identity = PgIdentityStore::new(pool.clone());
    if config.environment == Environment::Dev {
        tracing::debug!("database role privileges are not checked when SAGAT_ENV=dev");
    } else {
        if let Err(error) = identity.verify_least_privilege().await {
            pool.close().await;
            return Err(error.into());
        }
        tracing::info!("database role verified: it cannot rewrite the audit trail");
    }

    let cache = DefinitionCache::new(Arc::new(JsonIrCodec), DEFINITION_CACHE_ENTRIES);
    let store = PgRunStore::new(pool.clone(), cache.clone())
        .with_breaker(engine.breaker)
        .with_scoped_worker_protocol()
        .with_lake_enabled(engine.lake_enabled);
    let registry = Arc::default();
    let (store, wake_transport) =
        engine
            .wake
            .attach(store, instance, Arc::clone(&registry), true)?;
    let state = AppState::with_rate_limit(
        IdentityService::new(identity, SystemClock),
        verifier,
        engine.rate_limit,
    )
    .map_err(|e| config::rate_limit_error(config::TENANT_RATE_VARS, e))?
    .with_subject_rate_limit(engine.subject_rate_limit)
    .map_err(|e| config::rate_limit_error(config::SUBJECT_RATE_VARS, e))?;
    let mut workers = WorkerService::new(
        store.clone(),
        SystemClock,
        Engine::new(JsonEvaluator),
        SystemEntropy,
        engine.worker,
    )
    .with_wake_registry(registry)
    .with_database_content(
        Arc::new(sagat_infra_secrets::database::JsonDatabaseCredentials),
        Arc::new(sagat_infra_ir::JsonDatabaseResultValidator),
    )
    .with_lake_receipts(Arc::new(sagat_infra_ir::JsonLakeReceiptCodec))
    .with_lake_probes(Arc::new(sagat_infra_ir::JsonLakeProbeCodec));
    let provider: Option<Arc<dyn sagat_application::secret_provider::SecretProvider>> =
        match &engine.openbao {
            Some(settings) => Some(
                settings
                    .provider()
                    .await
                    .map_err(|_| RunError::Refused("could not configure OpenBao"))?,
            ),
            None => None,
        };
    let mut secret_reader = sagat_application::secrets::SecretReader::default();
    if let Some(secrets) = &engine.secrets {
        workers = workers.with_vault(secrets.cipher());
        secret_reader = secret_reader.with_cipher(secrets.cipher());
    }
    if let Some(provider) = &provider {
        workers = workers.with_secret_provider(provider.clone());
        secret_reader = secret_reader.with_provider(provider.clone());
    }
    // The object store for large payloads, if one is configured. A bad configuration stops the
    // process here, not at the first upload.
    let blobs: Option<BlobService> = match &engine.blobs {
        Some(settings) => {
            let backend = build_backend(&settings.store, settings.part_size).map_err(|_| {
                RunError::Refused("could not set up the object store (SAGAT_BLOB_*)")
            })?;
            tracing::info!(
                provider = backend.provider(),
                max_bytes = settings.limits.max_bytes,
                "blob store enabled"
            );
            Some(BlobService::new(
                Arc::new(PgBlobCatalog::new(pool.clone())),
                backend,
                settings.limits,
            ))
        }
        None => {
            tracing::info!(
                "SAGAT_BLOB_PROVIDER is not set: payloads are limited to 256 KiB and blobs are off"
            );
            None
        }
    };
    // The scheduler's work is split in shards by the run's id and each replica works on the ones it
    // holds a lease on (`FR-010-001`); the keeper is what takes, renews and gives back the leases.
    let placement = Placement::new(format!(
        "{}-{}",
        engine.replica,
        uuid::Uuid::new_v4().simple()
    ));
    let keeper: Arc<EngineKeeper> =
        Arc::new(Keeper::new(store.clone(), placement.clone(), engine.shards));
    // The place of this replica in the instance-capability registry (FR-018-052): what it announces is what its binary
    // can do narrowed by the passes this configuration runs. The registry has a connection of its own, so that the
    // heartbeat of a healthy replica does not wait for the pool that its passes may have saturated. Nothing is written
    // until `join`, below, and a closed gate stops every pass, the connectors and the worker API, and fails readiness.
    let registry_pool = sagat_infra_postgres::connect(
        &sagat_control_plane::registry::registry_pool_config(&config.database, instance),
    )
    .await
    .map_err(|e| RunError::Database(e.to_string()))?;
    let member = sagat_control_plane::registry::member(
        &registry_pool,
        instance,
        InstanceKind::ExecutionEngine,
        &capabilities::capabilities(engine),
        Some(placement.owner().to_owned()),
    );
    if engine.worker.poll_spread {
        workers = workers.with_poll_spread(member.poll_rank());
    }
    let gate = Arc::clone(member.gate());
    // The candidates of a pass are acted on at the same time, each on a connection of its own, and the
    // keeper needs one to renew the leases: never as many at once as the pool has.
    let mut scheduler_settings = engine.scheduler;
    let room = usize::try_from(config.database.max_connections.saturating_sub(2)).unwrap_or(1);
    if scheduler_settings.concurrency > room.max(1) {
        tracing::warn!(
            configured = scheduler_settings.concurrency,
            used = room.max(1),
            pool = config.database.max_connections,
            "SAGAT_SCHEDULER_CONCURRENCY is more than the pool can carry next to the keeper; using less"
        );
        scheduler_settings.concurrency = room.max(1);
    }
    // every run this replica creates (children, continuations, triggered runs, schedule actions, batch items, pending
    // resets) is checked against its version's inputSchema through one gate over the process's validator (design 043)
    tracing::info!(
        mode = engine.run_input_validation.as_str(),
        "run inputs are checked against their version's inputSchema in this mode"
    );
    let run_inputs =
        sagat_infra_schema::run_input::RunInputValidator::gate(engine.run_input_validation);
    let mut scheduler = Scheduler::new(
        store.clone(),
        Engine::new(JsonEvaluator),
        SystemEntropy,
        scheduler_settings,
    )
    .with_run_inputs(Arc::clone(&run_inputs))
    .with_children(cache.clone())
    .with_placement(placement.clone())
    .with_pass_interval(engine.tick_interval);
    // A collection whose items live in a blob (T014-016) is read through the same store; without
    // a blob store configured no blob can exist, so the scheduler needs no source.
    if let Some(blobs) = &blobs {
        scheduler = scheduler.with_item_source(Arc::new(blobs.clone()));
    }
    let scheduler: Arc<EngineScheduler> = Arc::new(scheduler);
    let events: Arc<EngineEvents> = Arc::new(
        EventDispatcher::new(
            store.clone(),
            Engine::new(JsonEvaluator),
            SystemEntropy,
            cache.clone(),
            engine.events,
        )
        .with_run_inputs(Arc::clone(&run_inputs))
        .with_cron(Arc::new(sagat_infra_ir::cron::CronCalendar)),
    );
    // No connector or broker destination of a tenant may reach the platform's own services,
    // whatever its namespace's egress policy allows.
    let platform = platform_endpoints(config, engine);
    // Anonymous broker destinations must run without a secret backend. The default reader
    // fails closed only when an attempt actually requires unavailable signing/authentication.
    let deliveries: Arc<EngineDeliveries> = Arc::new(DeliveryWorker::with_broker_reader(
        store.clone(),
        sagat_infra_connectors::webhook::GuardedSender::new(store.clone()),
        sagat_infra_connectors::publish::Publisher::new(store.clone(), platform.clone()),
        SystemEntropy,
        secret_reader.clone(),
        engine.deliveries,
    ));
    // Broker credentials are resolved through the same namespace-scoped reader.
    let connectors = (engine.secrets.is_some() || provider.is_some()).then(|| {
        Arc::new(
            sagat_infra_connectors::supervisor::Supervisor::with_reader(
                Arc::new(store.clone()),
                sagat_infra_connectors::guard::PolicyGuard::new(store.clone(), platform),
                sagat_infra_connectors::webhook::Clients::new(store.clone()),
                secret_reader.clone(),
                Arc::new(JsonEvaluator),
                format!("engine-{}", uuid::Uuid::new_v4()),
                engine.connector_refresh,
            )
            .with_serving_gate(Arc::clone(&gate)),
        )
    });
    let publisher = match (&engine.nats, &engine.redis) {
        (Some(nats), None) => Some(loops::HintPublisher::Nats(Box::new(
            NatsPublisher::connect(nats.clone()).await.map_err(|e| {
                RunError::Refused(match e {
                    sagat_infra_nats::NatsError::Config(reason) => reason,
                    sagat_infra_nats::NatsError::Connect => "could not set up the NATS client",
                })
            })?,
        ))),
        (None, Some(redis)) => Some(loops::HintPublisher::Redis(
            sagat_infra_connectors::redis::RedisPublisher::new(redis.clone()),
        )),
        (None, None) => {
            tracing::warn!(
                "internal notifications are disabled; PostgreSQL outbox accumulates and workers continue through gRPC"
            );
            None
        }
        (Some(_), Some(_)) => {
            return Err(RunError::Refused(
                "configure only one internal event transport",
            ));
        }
    };
    let dispatcher: Option<Arc<EngineDispatcher>> = publisher.map(|publisher| {
        Arc::new(
            OutboxDispatcher::new(store.clone(), publisher, SystemEntropy, engine.dispatch)
                .with_placement(placement.clone()),
        )
    });

    // The journal becomes spans and measurements here, off the path of every request and every
    // transition. With no collector configured the measurements are still made.
    let exporter = match engine.telemetry.otlp.clone() {
        Some(otlp) => Some(
            sagat_telemetry::OtlpClient::new(otlp)
                .map_err(|_| RunError::Refused("the telemetry exporter could not be set up"))?,
        ),
        None => None,
    };
    // The sampler that decides which live spans are kept decides which projected ones are too.
    let projector_settings = ProjectorSettings {
        sample_ratio: engine
            .telemetry
            .otlp
            .as_ref()
            .map_or(1.0, |otlp| otlp.sample_ratio),
        ..engine.telemetry.projector
    };
    let projector: Arc<EngineProjector> = Arc::new(TelemetryProjector::new(
        store.clone(),
        exporter,
        projector_settings,
    ));

    let monitor: Arc<EngineMonitor> =
        Arc::new(Monitor::new(store.clone(), engine.monitor.settings.clone()));

    let metrics_upkeep = spawn_metrics_upkeep(Metrics::global(), METRICS_UPKEEP_INTERVAL);
    let pool_metrics = spawn_pool_metrics(pool.clone(), Duration::from_secs(5));
    let (stop_tx, stop_rx) = watch::channel(false);

    let health = Arc::new(
        Health::new((engine.tick_interval * 10).max(engine.liveness_grace))
            .with_keeper_stale_after((engine.shards.ttl * 3).max(engine.liveness_grace))
            .with_gate(Arc::clone(&gate)),
    );
    // Register before the first pass runs: the one transaction that takes the requirement epoch, checks what the
    // platform requires of an engine against what this binary can do, and writes the row. Until it has registered, and
    // while the platform requires what this binary lacks, the gate is closed: no pass runs, the keeper holds no shard
    // and readiness fails (FR-018-052).
    let heartbeat =
        sagat_control_plane::registry::join(&member, engine.registry, stop_rx.clone()).await;
    // The first round before anything ticks, so the scheduler does not begin by finding nothing to
    // look at; if the database is not there yet the loop below tries again.
    // A replica that may not serve takes no shard: its keeper loop does not round while the gate is closed.
    if gate.is_open() {
        match keeper.round().await {
            Ok(first) => tracing::info!(
                replicas = first.replicas,
                held = first.held,
                "holding scheduler shards"
            ),
            Err(error) => {
                tracing::warn!(%error, "could not take the scheduler shards at start; trying again")
            }
        }
    }
    let mut tasks = CriticalTasks::new();
    // The heartbeat is a critical task: if it ends while the replica runs, the replica would go on with an open gate and
    // a row that ages out, so the supervisor stops the process.
    tasks.spawn_loop("instance heartbeat", heartbeat);
    tasks.spawn_loop(
        "shard keeper",
        loops::run_keeper(
            {
                let keeper = Arc::clone(&keeper);
                let health = Arc::clone(&health);
                let gate = Arc::clone(&gate);
                move || {
                    let keeper = Arc::clone(&keeper);
                    let health = Arc::clone(&health);
                    let gate = Arc::clone(&gate);
                    async move {
                        // A replica that may not serve gives its shards to the others and takes none, so that
                        // the work of those shards is not left to a replica that runs no pass.
                        let round = if gate.is_open() {
                            keeper.round().await
                        } else {
                            keeper.leave().await;
                            Ok(Round::default())
                        };
                        health.keeper_rounded();
                        round
                    }
                }
            },
            engine.shards.interval(),
            {
                let keeper = Arc::clone(&keeper);
                move || async move { keeper.leave().await }
            },
            stop_rx.clone(),
        ),
    );
    tasks.spawn_loop(
        "scheduler",
        loops::run_scheduler(
            {
                let scheduler = Arc::clone(&scheduler);
                let gate = Arc::clone(&gate);
                move || {
                    let scheduler = Arc::clone(&scheduler);
                    let gate = Arc::clone(&gate);
                    async move { loops::while_serving(&gate, || scheduler.tick()).await }
                }
            },
            engine.tick_interval,
            Arc::clone(&health),
            stop_rx.clone(),
        ),
    );
    tasks.spawn_loop(
        "housekeeping",
        loops::run_housekeeping(
            {
                let scheduler = Arc::clone(&scheduler);
                let events = Arc::clone(&events);
                let deliveries = deliveries.clone();
                let store = store.clone();
                let gate = Arc::clone(&gate);
                move || {
                    let scheduler = Arc::clone(&scheduler);
                    let events = Arc::clone(&events);
                    let deliveries = deliveries.clone();
                    let store = store.clone();
                    let gate = Arc::clone(&gate);
                    async move {
                        loops::while_serving(&gate, || async {
                            scheduler.housekeeping().await;
                            events.housekeeping().await;
                            // The notes of runs that finished and were projected a day ago.
                            if let Err(error) = store
                                .purge_projected(Duration::from_secs(24 * 3600), 1000)
                                .await
                            {
                                tracing::warn!(%error, "could not purge the telemetry notes of finished runs");
                            }
                            deliveries.housekeeping().await;
                        })
                        .await;
                    }
                }
            },
            engine.housekeeping_interval,
            stop_rx.clone(),
        ),
    );
    // which of the optional passes run is decided once, by a function of the configuration that a test reads (D2009)
    let optional = settings::optional_passes(engine);
    tracing::info!(passes = ?optional, "the optional passes of this replica");
    // ADR-0091 decision 5 (D2270): whether the deployment runs the job of the automatic handover, exported for the alert on a
    // job that never writes, by every engine, the ones without the schedule pass included (correctness review of 2026-11-15,
    // m3); nothing here depends on it
    metrics::gauge!("trigger_schedule_auto_handover_expected").set(
        if engine.auto_handover_expected {
            1.0
        } else {
            0.0
        },
    );
    if optional.contains(&settings::PASS_SCHEDULES) {
        // A schedule's run is admitted as the schedule's own subject, so the pass needs the same
        // run service the API has; it holds a store of its own over the shared pool.
        // The pass finds what is due by the database's clock, so the firing must plan the times it
        // acts on by the same clock, whatever this process's own says.
        let database_clock = DatabaseClock::new(pool.clone(), SystemClock);
        let schedules: Arc<EngineSchedules> = Arc::new(SchedulePass::new(
            ScheduleFiring::new(
                PgScheduleStore::new(pool.clone()),
                SpecCalendar,
                database_clock.clone(),
                PgIdentityStore::new(pool.clone()),
                RunService::new(
                    store.clone(),
                    SystemClock,
                    Engine::new(JsonEvaluator),
                    cache.clone(),
                )
                .with_run_inputs(Arc::clone(&run_inputs)),
                Ceilings::default(),
            ),
            placement.clone(),
            engine.schedules,
        ));
        // The cron triggers become schedules (`FR-018-017`): publication makes them, and this pass makes the ones it did
        // not (an older control plane, the triggers older than the feature). It runs in the processes that run the
        // schedule pass, in `LEGACY` and after the handover alike.
        let triggers: Arc<EngineTriggers> = Arc::new(TriggerPass::new(
            TriggerReconciler::new(
                PgScheduleStore::new(pool.clone()),
                SpecCalendar,
                database_clock.clone(),
            ),
            placement.clone(),
            TriggerSettings::default(),
        ));
        let trigger_clock = database_clock.clone();
        tasks.spawn_loop(
            "trigger schedules",
            loops::run_triggers(
                {
                    let triggers = Arc::clone(&triggers);
                    let gate = Arc::clone(&gate);
                    move || {
                        let triggers = Arc::clone(&triggers);
                        let clock = trigger_clock.clone();
                        let gate = Arc::clone(&gate);
                        async move {
                            loops::while_serving(&gate, || loops::trigger_round(&clock, &triggers))
                                .await
                        }
                    }
                },
                loops::TRIGGER_POLL,
                stop_rx.clone(),
            ),
        );
        tasks.spawn_loop(
            "schedule pass",
            loops::run_schedules(
                {
                    let schedules = Arc::clone(&schedules);
                    let gate = Arc::clone(&gate);
                    move || {
                        let schedules = Arc::clone(&schedules);
                        let clock = database_clock.clone();
                        let gate = Arc::clone(&gate);
                        async move {
                            loops::while_serving(&gate, || {
                                loops::schedule_round(&clock, &schedules)
                            })
                            .await
                        }
                    }
                },
                engine.schedule_poll,
                stop_rx.clone(),
            ),
        );
    } else {
        tracing::info!(
            "SAGAT_SCHEDULES_ENABLED is false: schedules are stored but none fires from this replica"
        );
    }
    if optional.contains(&settings::PASS_BATCHES) {
        // An item is applied as the job's creator through the same run service the API has. The
        // items are paced by the database's clock, the one the jobs are stamped with.
        let database_clock = DatabaseClock::new(pool.clone(), SystemClock);
        let batches: Arc<EngineBatches> = Arc::new(BatchPass::new(
            BatchExecutor::new(
                PgBatchStore::new(pool.clone()),
                // an `UPDATE` item applies a declared Update to the run, which needs its evaluator
                RunService::new(
                    store.clone(),
                    SystemClock,
                    Engine::new(JsonEvaluator),
                    cache.clone(),
                )
                .with_run_inputs(Arc::clone(&run_inputs))
                .with_declared_updates(Arc::new(sagat_infra_ir::JsonDeclaredOperationEvaluator)),
                PgIdentityStore::new(pool.clone()),
                database_clock.clone(),
                ExecutorSettings::default(),
            ),
            placement.clone(),
            engine.batches,
        ));
        tasks.spawn_loop(
            "batch pass",
            loops::run_batches(
                {
                    let batches = Arc::clone(&batches);
                    let gate = Arc::clone(&gate);
                    move || {
                        let batches = Arc::clone(&batches);
                        let clock = database_clock.clone();
                        let gate = Arc::clone(&gate);
                        async move {
                            loops::while_serving(&gate, || loops::batch_round(&clock, &batches))
                                .await
                        }
                    }
                },
                engine.batch_poll,
                stop_rx.clone(),
            ),
        );
    } else {
        tracing::info!("SAGAT_BATCHES_ENABLED is not set: batch jobs are stored but none runs");
    }
    if optional.contains(&settings::PASS_RESETS) {
        // The run of a pending reset is created as the member who asked, through the same run service the API has.
        // The reapply of what the source received is not asked of this process again: the request that was accepted
        // stands, and the engine has no setting for it (D1990, D1997); an Update it delivers needs the evaluator.
        // The window of the expiry is this engine's own and applies to the entries of the shards it holds, which move
        // between engines: the effective window is the one of the engine that holds the lease, so every engine is set to
        // the same value (D2082). Said once, here, so that a fleet with two values can be read in the logs.
        tracing::info!(
            expiry_secs = engine.resets.expiry.as_secs(),
            batch = engine.resets.batch,
            per_tenant = engine.resets.per_tenant,
            "the reset pass completes the resets whose source has ended and expires those whose source did not end within the window"
        );
        let database_clock = DatabaseClock::new(pool.clone(), SystemClock);
        let resets: Arc<EngineResets> = Arc::new(ResetPass::new(
            ResetCompleter::new(
                store.clone(),
                RunService::new(
                    store.clone(),
                    SystemClock,
                    Engine::new(JsonEvaluator),
                    cache.clone(),
                )
                .with_run_inputs(Arc::clone(&run_inputs))
                .with_declared_updates(Arc::new(sagat_infra_ir::JsonDeclaredOperationEvaluator)),
                PgIdentityStore::new(pool.clone()),
                database_clock.clone(),
            ),
            placement.clone(),
            engine.resets,
        ));
        tasks.spawn_loop(
            "reset pass",
            loops::run_resets(
                {
                    let resets = Arc::clone(&resets);
                    let gate = Arc::clone(&gate);
                    move || {
                        let resets = Arc::clone(&resets);
                        let clock = database_clock.clone();
                        let gate = Arc::clone(&gate);
                        async move {
                            loops::while_serving(&gate, || loops::reset_round(&clock, &resets))
                                .await
                        }
                    }
                },
                engine.reset_poll,
                stop_rx.clone(),
            ),
        );
    } else {
        // the expiry is a step of the same pass: with the flag off nothing here expires an entry either, so an entry
        // accepted while the flag was on holds its place in its namespace until an engine with the flag on runs (D2080)
        tracing::info!(
            "SAGAT_RESET_CANCEL_SOURCE_ENABLED is not set: resets that wait for their source are stored but none is completed \
             and none expires, so an entry that waits keeps its place in its namespace until an engine with the flag on runs"
        );
    }
    tasks.spawn_loop(
        "event dispatcher",
        loops::run_events(
            {
                let events = Arc::clone(&events);
                let gate = Arc::clone(&gate);
                move || {
                    let events = Arc::clone(&events);
                    let gate = Arc::clone(&gate);
                    async move { loops::while_serving(&gate, || events.tick()).await }
                }
            },
            engine.event_poll,
            stop_rx.clone(),
        ),
    );
    tasks.spawn_loop(
        "telemetry projector",
        loops::run_telemetry(
            {
                let projector = Arc::clone(&projector);
                let gate = Arc::clone(&gate);
                move || {
                    let projector = Arc::clone(&projector);
                    let gate = Arc::clone(&gate);
                    async move { loops::while_serving(&gate, || projector.run_once()).await }
                }
            },
            engine.telemetry.poll,
            stop_rx.clone(),
        ),
    );
    tasks.spawn_loop(
        "operational monitor",
        loops::run_monitor(
            {
                let monitor = Arc::clone(&monitor);
                let gate = Arc::clone(&gate);
                move || {
                    let monitor = Arc::clone(&monitor);
                    let gate = Arc::clone(&gate);
                    async move { loops::while_serving(&gate, || monitor.run_once()).await }
                }
            },
            engine.monitor.interval,
            stop_rx.clone(),
        ),
    );
    if let Some(connectors) = connectors {
        tasks.spawn_loop("connector supervisor", connectors.run(stop_rx.clone()));
    }
    tasks.spawn_loop(
        "delivery worker",
        loops::run_deliveries(
            {
                let gate = Arc::clone(&gate);
                move || {
                    let deliveries = Arc::clone(&deliveries);
                    let gate = Arc::clone(&gate);
                    async move { loops::while_serving(&gate, || deliveries.tick()).await }
                }
            },
            engine.delivery_poll,
            stop_rx.clone(),
        ),
    );
    if let Some(dispatcher) = dispatcher {
        tasks.spawn_loop(
            "outbox dispatcher",
            loops::run_dispatcher(
                {
                    let gate = Arc::clone(&gate);
                    move || {
                        let dispatcher = Arc::clone(&dispatcher);
                        let gate = Arc::clone(&gate);
                        async move { loops::while_serving(&gate, || dispatcher.run_once()).await }
                    }
                },
                engine.dispatch.batch,
                engine.outbox_poll,
                stop_rx.clone(),
            ),
        );
    }
    if let Some(listener) = admin_listener {
        let addr = listener.local_addr()?;
        tracing::info!(%addr, "admin listener (metrics and probes)");
        if config::admin_addr_is_exposed(addr) {
            tracing::warn!(
                %addr,
                "the admin endpoints are unauthenticated and listen on a non-loopback address; \
                 restrict them with a NetworkPolicy or firewall rule"
            );
        }
        let admin_health = Arc::clone(&health);
        let admin_stop = stop_rx.clone();
        tasks.spawn("admin server", async move {
            sagat_api_http::serve(
                listener,
                admin_router_with(probes(store.clone(), admin_health)),
                sagat_api_http::ServerConfig::default(),
                stopped(admin_stop),
            )
            .await
            .map_err(|error| RunError::Io(std::io::Error::other(error.to_string())))
        });
    }

    tracing::info!(
        addr = %grpc_listener.local_addr()?,
        environment = ?config.environment,
        issuer = %config::redact_url(&engine.auth.issuer),
        audience = %engine.auth.audience,
        "execution engine listening (worker gRPC API)"
    );
    if let Some(blobs) = blobs.clone() {
        tasks.spawn_loop(
            "blob cleanup",
            loops::run_housekeeping(
                {
                    let gate = Arc::clone(&gate);
                    move || {
                        let blobs = blobs.clone();
                        let gate = Arc::clone(&gate);
                        async move {
                            loops::while_serving(&gate, || async {
                                match blobs.sweep(500).await {
                                    Ok(0) => {}
                                    Ok(removed) => tracing::info!(removed, "swept unused blobs"),
                                    Err(error) => {
                                        tracing::warn!(%error, "sweeping unused blobs failed");
                                    }
                                }
                            })
                            .await;
                        }
                    }
                },
                engine.housekeeping_interval,
                stop_rx.clone(),
            ),
        );
    }
    // The worker protocol obeys the registry as the passes do: a replica that may not serve answers its workers
    // UNAVAILABLE and another replica serves them.
    // Feature 006 (decision D006-004): the leases this replica committed and never handed to a host are withdrawn once the
    // platform requires `lease-withdrawal-v1` of control planes and engines; the gate keeps the recorded requirements.
    let workers = workers
        .with_lease_withdrawal(Arc::clone(&gate))
        .with_capability_gate(Arc::clone(&gate))
        .with_new_withdrawals(engine.lease_withdrawal);
    if !engine.lease_withdrawal {
        tracing::warn!(
            "SAGAT_LEASE_WITHDRAWAL=off: this engine writes no new lease withdrawal; its leases lapse as before"
        );
    }
    // at most a quarter of the pool withdraws at once (decision D006-038)
    let mut worker_api = WorkerGrpc::new(state, workers)
        .with_serving_gate(Arc::clone(&gate))
        .with_withdrawal_concurrency(sagat_api_grpc::withdrawal_concurrency(
            config.database.max_connections,
        ));
    let withdrawals = worker_api.withdrawals();
    if let Some(blobs) = blobs {
        worker_api = worker_api.with_blobs(blobs, engine.blob_transfer);
    }
    // Design 041, protocol 1.7: `AppendStepLogs` on the replica's pool, whose size gives the store its wait slots, under
    // the deployment switch the registration policy reads too (`SAGAT_STEP_LOGS_ENABLED`, P2).
    if !engine.worker.step_logs_enabled {
        tracing::warn!(
            "SAGAT_STEP_LOGS_ENABLED=false: workers are told capture is off and every step-log batch is answered STOP_CAPTURE"
        );
    }
    worker_api = worker_api
        .with_step_logs(
            Arc::new(sagat_application::step_logs::StepLogIngest::new(
                sagat_infra_postgres::PgStepLogStore::new(pool.clone()),
                SystemClock,
                engine.worker.step_logs_enabled,
            )),
            engine.step_log_tenant_calls,
            sagat_api_grpc::StepLogBudgets {
                subject: engine.subject_rate_limit,
                tenant: engine.rate_limit,
            },
        )
        .map_err(|e| config::rate_limit_error(config::TENANT_RATE_VARS, e))?;
    let grpc_stop = stop_rx.clone();
    let grpc_config = engine.grpc.clone();
    tasks.spawn("worker gRPC server", async move {
        let stop_seen = Arc::new(std::sync::OnceLock::new());
        let seen = Arc::clone(&stop_seen);
        let served = serve_grpc(
            grpc_listener,
            worker_service(worker_api),
            grpc_config,
            async move {
                stopped(grpc_stop).await;
                let _ = seen.set(tokio::time::Instant::now());
            },
        )
        .await
        .map_err(|error| RunError::Io(std::io::Error::other(error.to_string())));
        // The claims in progress and the withdrawals of the leases the last streams never handed over run to their end
        // before the pool closes (decisions D006-016 and D006-036), within the grace that is left; a crash does not wait
        // (gap G006-002).
        if !withdrawals
            .drain(drain_bound(stop_seen.get().copied()))
            .await
        {
            tracing::warn!(
                "the withdrawal of undelivered leases did not finish within the grace; they lapse"
            );
        }
        served
    });

    let outcome = supervision::supervise(
        &mut tasks,
        stop_tx,
        stop_rx,
        Arc::clone(&health),
        shutdown,
        SHUTDOWN_GRACE,
    )
    .await;

    // However the engine ended, the membership ends with it, and only now that its tasks have drained: the replica was
    // counted while it finished its work, and its row is deleted, not left to expire.
    member.leave().await;
    registry_pool.close().await;
    if let Some(transport) = wake_transport {
        transport.shutdown().await;
    }
    tracing::info!("execution engine stopped");
    pool_metrics.abort();
    metrics_upkeep.abort();
    pool.close().await;
    outcome
}

/// The platform's own services this process is configured with: its database, its internal
/// transport, its secret store, its object store and its telemetry collector. The broker guard
/// refuses them.
fn platform_endpoints(
    config: &Config,
    engine: &EngineConfig,
) -> sagat_infra_connectors::guard::PlatformEndpoints {
    use sagat_infra_blobstore::BlobStoreConfig;
    let blob = engine.blobs.as_ref().and_then(|blobs| match &blobs.store {
        BlobStoreConfig::S3(s3) => s3.endpoint.clone(),
        BlobStoreConfig::R2(r2) => Some(r2.endpoint()),
        _ => None,
    });
    let otlp = engine.telemetry.otlp.as_ref();
    let urls = [
        Some(config.database.url.as_str()),
        engine.nats.as_ref().map(|nats| nats.url.as_str()),
        engine.openbao.as_ref().map(|openbao| openbao.address()),
        blob.as_deref(),
        otlp.map(|otlp| otlp.endpoint.as_str()),
        otlp.and_then(|otlp| otlp.logs_endpoint.as_deref()),
        otlp.and_then(|otlp| otlp.metrics_endpoint.as_deref()),
    ];
    sagat_infra_connectors::guard::PlatformEndpoints::from_config(
        urls.into_iter().flatten(),
        engine.redis.as_ref(),
    )
}

/// How long the worker API may wait for its claims and withdrawals after the stop (decision D006-036): the shutdown's grace
/// less what has passed since the stop and a margin of one second, so that the supervisor never aborts the wait.
fn drain_bound(stop_seen: Option<tokio::time::Instant>) -> Duration {
    let passed = stop_seen.map_or(Duration::ZERO, |at| at.elapsed());
    SHUTDOWN_GRACE
        .saturating_sub(passed)
        .saturating_sub(Duration::from_secs(1))
}

/// `/livez` (the scheduler loop is ticking and the shard keeper is rounding) and `/readyz` (and the
/// database is usable).
fn probes(store: PgRunStore, health: Arc<Health>) -> Router {
    let live = {
        let health = Arc::clone(&health);
        move || {
            let health = Arc::clone(&health);
            async move {
                if !health.process_alive() {
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "a critical background task stopped",
                    )
                } else if !health.scheduler_alive() {
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "the scheduler loop stopped ticking",
                    )
                } else if !health.keeper_alive() {
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "the shard keeper stopped rounding",
                    )
                } else {
                    (StatusCode::OK, "alive")
                }
            }
        }
    };
    let ready = move || {
        let store = store.clone();
        let health = Arc::clone(&health);
        async move {
            if !health.process_alive() {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "a critical background task stopped",
                )
                    .into_response();
            }
            if !health.scheduler_alive() {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "the scheduler loop stopped ticking",
                )
                    .into_response();
            }
            if !health.keeper_alive() {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "the shard keeper stopped rounding",
                )
                    .into_response();
            }
            // Not ready, and not dead: a restart would only register again and be refused (FR-018-052). The answer
            // carries the reason in the error envelope, as the control plane's does.
            match health.registry_state(std::time::Instant::now()) {
                loops::RegistryState::Serving => {}
                loops::RegistryState::Closed => {
                    if let Some(gate) = health.gate() {
                        return sagat_api_http::not_serving(gate).into_response();
                    }
                }
                // the registry has not answered for longer than a replica stays live: invisible to an activation
                loops::RegistryState::Silent => {
                    return sagat_api_http::error::ApiError::unavailable_after(10).into_response();
                }
            }
            match tokio::time::timeout(Duration::from_secs(2), store.ready()).await {
                Ok(Ok(())) => (StatusCode::OK, "ready").into_response(),
                _ => (StatusCode::SERVICE_UNAVAILABLE, "the database is not ready").into_response(),
            }
        }
    };
    Router::new()
        .route("/livez", get(live))
        .route("/readyz", get(ready))
}

#[cfg(test)]
mod drain_tests {
    use super::*;

    /// Decision D006-036: the drain of the worker API gets the grace that is left after the stop, less a margin of one
    /// second, so the supervisor (which aborts at `SHUTDOWN_GRACE` from the stop) never cuts it off; past the grace it is
    /// zero, never a new grace of its own.
    #[tokio::test(start_paused = true)]
    async fn the_drain_gets_what_is_left_of_the_grace_less_one_second() {
        let margin = Duration::from_secs(1);
        assert_eq!(drain_bound(None), SHUTDOWN_GRACE - margin);
        let stop = tokio::time::Instant::now();
        assert_eq!(drain_bound(Some(stop)), SHUTDOWN_GRACE - margin);
        for passed in [1, 10, 28] {
            tokio::time::advance(Duration::from_secs(passed) - (stop.elapsed())).await;
            let bound = drain_bound(Some(stop));
            assert_eq!(
                bound + Duration::from_secs(passed) + margin,
                SHUTDOWN_GRACE,
                "{passed} s after the stop"
            );
        }
        for passed in [29, 30, 45] {
            tokio::time::advance(Duration::from_secs(passed) - stop.elapsed()).await;
            assert_eq!(
                drain_bound(Some(stop)),
                Duration::ZERO,
                "{passed} s after the stop"
            );
        }
    }
}

#[cfg(test)]
mod platform_tests {
    use super::*;

    /// The broker guard is given the services this process is configured with (finding 7 of the
    /// review of the pinned connector addresses).
    #[test]
    fn the_guard_is_given_the_platforms_own_services() {
        let values = [
            ("SAGAT_ENV", "dev"),
            (
                "DATABASE_URL",
                "postgres://sagat@db.platform:5432/sagat?host=db-replica.platform",
            ),
            ("SAGAT_OIDC_ISSUER", "https://idp.example/"),
            ("SAGAT_OIDC_AUDIENCE", "sagat"),
            ("SAGAT_OIDC_JWKS_URI", "https://idp.example/jwks.json"),
            ("SAGAT_NATS_URL", "nats://nats.platform:4222"),
            ("SAGAT_OPENBAO_ADDRESS", "https://bao.platform:8200"),
            ("SAGAT_OPENBAO_TOKEN_FILE", "/run/secrets/openbao-token"),
        ];
        let get = |name: &str| {
            values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        };
        let config = Config::from_lookup(&get).expect("config");
        let engine = EngineConfig::from_lookup(&get, config.environment).expect("engine config");
        let platform = platform_endpoints(&config, &engine);
        for host in [
            "db.platform",
            "db-replica.platform",
            "nats.platform",
            "bao.platform",
        ] {
            assert!(platform.knows(host), "{host} is the platform's");
        }
        assert!(!platform.knows("broker.tenant.example"));
    }
}
