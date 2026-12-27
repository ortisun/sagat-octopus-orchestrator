//! Committed work interrupts an idle stream. Every wake still needs a normal claim.
#![allow(clippy::expect_used, clippy::panic)]

mod broker;
mod latency;
#[path = "../../support/mod.rs"]
mod support;

use sagat_application::worker::WorkerSettings;
use sagat_application::worker::wake::{RemoteWake, WakeKey, WakeRegistry};
use sagat_domain::identity::NamespaceId;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use support::api::Options;
use support::worker::{Platform, Worker};
use support::worker::{platform_with, single_ir};
use tokio::sync::Semaphore;
use tokio::time::timeout;

const LIMIT: Duration = Duration::from_secs(1);

/// The fallback replica has no broker subscription. After the enabled replica
/// shuts down it must finish the original chain with the original definition.
#[tokio::test]
async fn switching_dispatch_off_preserves_inflight_versions() {
    let defaults = WorkerSettings::default();
    assert!(!defaults.wake && !defaults.poll_spread && defaults.poll_bound == 0);
    let fallback = platform_with(Options::default()).await;
    let db = &fallback.api.db;
    let enabled = Platform {
        tenant: fallback.tenant,
        other_tenant: fallback.other_tenant,
        api: support::api::start_on_db(
            support::attach_existing_db(&db.admin_url, &db.name).await,
            Options {
                worker: WorkerSettings {
                    wake: true,
                    poll_bound: 8,
                    poll_spread: true,
                    ..defaults
                },
                ..Options::default()
            },
        )
        .await,
    };
    let name = "dispatch-rollback";
    let definition = support::worker::chain_ir(name);
    let workflow = enabled.publish(name, &definition).await;
    let old = enabled.start(&workflow, &json!({})).await;
    let pin = enabled.run(&old).await["versionId"].clone();
    assert!(pin.is_string());
    let mut first = enabled.worker("first").await;
    first.register_version(&["act.a"], "1.4").await;
    let a = first.one_task().await;
    assert_eq!(a.run_id, old);
    first.complete(&a, &json!({})).await.expect("first step");
    drop(first);
    let mut changed = definition;
    changed["nodes"][1]["activity"] = json!("act.changed");
    let (saved, _) = enabled
        .rest(
            reqwest::Method::PUT,
            &format!("/workflows/{workflow}"),
            Some(&json!({"draftRevision":1, "ir":changed})),
        )
        .await;
    assert_eq!(saved, 200);
    let (published, _) = enabled
        .rest(
            reqwest::Method::POST,
            &format!("/workflows/{workflow}/publish"),
            Some(&json!({"draftRevision":2})),
        )
        .await;
    assert_eq!(published, 201);
    drop(enabled);

    let new = fallback.start(&workflow, &json!({})).await;
    let next_pin = fallback.run(&new).await["versionId"].clone();
    assert!(next_pin.is_string());
    assert_ne!(pin, next_pin);
    let mut after = fallback.worker("after").await;
    after.register_version(&["act.b"], "1.4").await;
    let b = after.one_task().await;
    assert_eq!(b.run_id, old);
    assert_eq!(b.activity_name, "act.b");
    assert_eq!(b.attempt, 1);
    after
        .complete(&b, &json!({}))
        .await
        .expect("finish old chain");
    let mut current = fallback.worker("current").await;
    current
        .register_version(&["act.a", "act.changed"], "1.4")
        .await;
    for activity in ["act.a", "act.changed"] {
        let task = current.one_task().await;
        assert_eq!(task.run_id, new);
        assert_eq!(task.activity_name, activity);
        assert_eq!(task.attempt, 1);
        current
            .complete(&task, &json!({}))
            .await
            .expect("finish new chain");
    }
    for (id, version) in [(old, pin), (new, next_pin)] {
        let observed = fallback.run(&id).await;
        assert_eq!(observed["versionId"], version);
        assert_eq!(observed["status"], "SUCCEEDED");
    }
}

#[test]
fn an_open_broker_leaves_the_process_on_local_wakes() {
    use sagat_infra_nats::{NatsWake, NatsWakeAuth, NatsWakeConfig};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (metrics, record) = sagat_telemetry::Metrics::detached(Duration::from_secs(60));
    metrics::with_local_recorder(&record, || {
        runtime.block_on(async {
            let broker = support::nats::start().await;
            let config = NatsWakeConfig::new(
                broker.url(),
                NatsWakeAuth::UserPassword {
                    username: "wake".into(),
                    password: uuid::Uuid::new_v4().to_string(),
                },
                [1; 16],
            );
            let transport = NatsWake::connect(config, Arc::default(), true).expect("start");
            timeout(Duration::from_secs(10), async {
                loop {
                    let page = metrics.render();
                    assert!(!page.contains("outcome=\"check_passed\""));
                    if page.contains("worker_wake_transport_total{outcome=\"local_only\"} 1") {
                        assert!(page.contains("outcome=\"check_failed\""));
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .expect("anonymous broker rejected");
            transport.shutdown().await;
        })
    });
}

#[test]
fn a_wake_from_another_instance_claims_at_once() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (metrics, record) = sagat_telemetry::Metrics::detached(Duration::from_secs(60));
    metrics::with_local_recorder(&record, || runtime.block_on(remote_claim()));
    let page = metrics.render();
    for (counter, outcome) in [
        ("messages", "received"),
        ("messages", "published"),
        ("claims", "leased"),
    ] {
        let sample = format!("worker_wake_{counter}_total{{outcome=\"{outcome}\"}} 1");
        assert!(page.lines().any(|line| line == sample), "missing {sample}");
    }
}

async fn remote_claim() {
    let collector = support::collector::Collector::start().await;
    let (_guard, sink) = collector.install(1.0);
    use sagat_application::worker::wake::CommitWake;
    use sagat_infra_nats::{NatsWake, NatsWakeAuth, NatsWakeConfig};
    let password = uuid::Uuid::new_v4().to_string();
    let broker = support::nats::authenticated("wake", &password).await;
    let config = |id| {
        NatsWakeConfig::new(
            broker.url(),
            NatsWakeAuth::UserPassword {
                username: "wake".into(),
                password: password.clone(),
            },
            [id; 16],
        )
    };
    let engine = Arc::new(WakeRegistry::default());
    let plane = Arc::new(WakeRegistry::default());
    let receiver = NatsWake::connect(config(1), engine.clone(), true).expect("subscriber");
    let sender = NatsWake::connect(config(2), plane.clone(), false).expect("publisher");
    for transport in [&receiver, &sender] {
        assert!(
            support::bounded::within(
                "wake connection",
                Duration::from_secs(10),
                transport.wait_until_ready()
            )
            .await
        );
    }
    let park = Park::new();
    let p = platform_with(Options {
        wake_registry: Some(engine),
        wake_sink: Some(Arc::new(CommitWake {
            registry: plane,
            publisher: Some(sender.clone()),
        })),
        ..park.options()
    })
    .await;
    let wf = p
        .publish("wake-remote", &support::worker::chain_ir("wake-remote"))
        .await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let mut stream = open(&mut worker, 1).await;
    park.wait().await;
    park.release();
    let run = p.start(&wf, &json!({})).await;
    let lease = timeout(LIMIT, stream.message())
        .await
        .expect("cross-process wake")
        .expect("read")
        .expect("lease");
    assert_eq!(lease.tasks[0].run_id, run);
    drop(broker);
    timeout(LIMIT, worker.complete(&lease.tasks[0], &json!({})))
        .await
        .expect("broker-independent completion")
        .expect("commit");
    let mut other = p.worker("second").await;
    other.register_version(&["act.b"], "1.4").await;
    assert_eq!(other.one_task().await.run_id, run);
    sender.shutdown().await;
    receiver.shutdown().await;
    sink.shutdown(Duration::from_secs(2)).await;
    for name in [
        "nats_wake_publish",
        "nats_wake_receive",
        "worker.wake.claim",
    ] {
        let spans = collector.named(name);
        assert!(!spans.is_empty(), "missing OTLP span {name}");
        for span in spans {
            assert!(span.attributes.keys().all(|key| !key.contains("tenant")));
            if name == "worker.wake.claim" {
                assert_eq!(span.events, ["woken"]);
            }
        }
    }
}

#[tokio::test]
async fn a_failed_commit_publishes_nothing() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Count(AtomicUsize);
    impl sagat_application::worker::wake::WakeSink for Count {
        fn ready(&self, _: &WakeKey, count: usize) {
            self.0.fetch_add(count, Ordering::SeqCst);
        }
    }
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let p = platform_with(Options {
        wake_sink: Some(count.clone()),
        worker: WorkerSettings {
            wake: true,
            ..WorkerSettings::default()
        },
        ..Options::default()
    })
    .await;
    let wf = p
        .publish("wake-rollback", &single_ir("wake-rollback", None))
        .await;
    let pool = &p.api.db.pool;
    sqlx::query(
        "CREATE FUNCTION refuse_ready_commit() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN RAISE EXCEPTION 'abort task commit'; END $$",
    )
    .execute(pool)
    .await
    .expect("fixture");
    sqlx::query(
        "CREATE CONSTRAINT TRIGGER refuse_ready AFTER INSERT ON event_outbox
        DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.event_type='task.ready')
        EXECUTE FUNCTION refuse_ready_commit()",
    )
    .execute(pool)
    .await
    .expect("fail only at commit");
    let (status, _) = p
        .rest(
            reqwest::Method::POST,
            "/runs",
            Some(&json!({"workflowId":wf,"input":{}})),
        )
        .await;
    assert!(status >= 500, "expected a failed commit, got {status}");
    assert_eq!(count.0.load(Ordering::SeqCst), 0);
    let rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM event_outbox WHERE event_type='task.ready'")
            .fetch_one(pool)
            .await
            .expect("outbox");
    assert_eq!(rows, 0);
    sqlx::query("DROP TRIGGER refuse_ready ON event_outbox")
        .execute(pool)
        .await
        .expect("allow commit");
    p.start(&wf, &json!({})).await;
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
}

async fn key(p: &Platform) -> WakeKey {
    WakeKey {
        tenant_id: p.tenant,
        namespace_id: NamespaceId::new(p.namespace_id().await.parse().expect("namespace")),
        activity: "act.a".into(),
    }
}

async fn open(
    worker: &mut Worker<'_>,
    credit: i32,
) -> tonic::Streaming<sagat_api_grpc::pb::PollTasksResponse> {
    worker
        .client
        .stream_tasks(worker.req(worker.poll_message(credit)))
        .await
        .expect("open")
        .into_inner()
}

#[tokio::test]
async fn a_session_revoked_while_parked_leases_nothing_on_a_wake() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let wf = p
        .publish("wake-revoke", &single_ir("wake-revoke", None))
        .await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let mut stream = open(&mut worker, 1).await;
    park.wait().await;
    p.demote("wendy").await;
    let run = p.start(&wf, &json!({})).await;
    park.release();
    let status = timeout(LIMIT, stream.message())
        .await
        .expect("woken")
        .expect_err("revoked");
    assert_eq!(status.code(), tonic::Code::PermissionDenied);
    let mut other = p.worker("other").await;
    other.register_version(&["act.a"], "1.4").await;
    let lease = other.one_task().await;
    assert_eq!(lease.run_id, run);
    assert_eq!(lease.attempt, 1);
}

#[tokio::test]
async fn a_full_stream_is_not_woken_and_a_free_one_is() {
    let park = Park::new();
    let registry = Arc::new(WakeRegistry::default());
    let p = platform_with(Options {
        wake_registry: Some(registry.clone()),
        ..park.options()
    })
    .await;
    let wf = p.publish("wake-full", &single_ir("wake-full", None)).await;
    let mut full = p.worker("full").await;
    let mut message = Worker::register_message(&["act.a"], 1);
    message
        .capabilities
        .as_mut()
        .expect("capabilities")
        .protocol_version = "1.4".into();
    let session = full
        .client
        .register_worker(full.req(message))
        .await
        .expect("register")
        .into_inner();
    full.worker_id = session.worker_id;
    full.session = session.session_token;
    p.start(&wf, &json!({})).await;
    full.one_task().await;
    let _full = open(&mut full, 1).await;
    park.wait().await;
    let k = key(&p).await;
    assert_eq!(
        registry.remote(p.tenant, k.namespace_id, k.activity_token()),
        RemoteWake::Absent
    );
    park.release();
    let mut free = p.worker("free").await;
    free.register_version(&["act.a"], "1.4").await;
    let mut stream = open(&mut free, 1).await;
    park.wait().await;
    let run = p.start(&wf, &json!({})).await;
    park.release();
    let lease = timeout(LIMIT, stream.message())
        .await
        .expect("wake")
        .expect("read")
        .expect("lease");
    assert_eq!(lease.tasks[0].run_id, run);
}

#[tokio::test]
async fn a_stream_whose_woken_claim_leased_nothing_waits_its_idle_retry() {
    let park = Park::new();
    let registry = Arc::new(WakeRegistry::default());
    let idle = Duration::from_millis(300);
    let mut options = park.options();
    options.worker.idle_retry = idle;
    let p = platform_with(Options {
        wake_registry: Some(registry.clone()),
        ..options
    })
    .await;
    let k = key(&p).await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let _stream = open(&mut worker, 1).await;
    park.wait().await;
    registry.ready(&k, 1);
    park.release();
    park.wait().await;
    assert_eq!(
        registry.remote(p.tenant, k.namespace_id, k.activity_token()),
        RemoteWake::Absent
    );
    let released = tokio::time::Instant::now();
    park.release();
    park.wait().await;
    assert!(released.elapsed() >= idle, "third claim before idle_retry");
    park.release();
}

#[tokio::test]
async fn a_second_step_after_a_fan_out_is_woken_at_once() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let mut ir = single_ir("wake-burst", None);
    ir["entrypoint"] = json!("fork");
    ir["nodes"] = json!([
        {"id":"fork","type":"parallel","branches":["a","b","c","d","e"],"join":"all","next":"done"},
        {"id":"a","type":"activity","activity":"act.a"},
        {"id":"b","type":"activity","activity":"act.a"},
        {"id":"c","type":"activity","activity":"act.a"},
        {"id":"d","type":"activity","activity":"act.a"},
        {"id":"e","type":"activity","activity":"act.a"},
        {"id":"done","type":"end"}
    ]);
    let wf = p.publish("wake-burst", &ir).await;
    let sixth = p
        .publish("wake-sixth", &single_ir("wake-sixth", None))
        .await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let mut stream = open(&mut worker, 6).await;
    park.wait().await;
    p.start(&wf, &json!({})).await;
    park.release();
    let batch = timeout(LIMIT, stream.message())
        .await
        .expect("first wake")
        .expect("read")
        .expect("lease");
    assert_eq!(batch.tasks.len(), 5);
    park.wait().await;
    let run = p.start(&sixth, &json!({})).await;
    park.release();
    let frame = timeout(LIMIT, stream.message())
        .await
        .expect("second wake")
        .expect("read")
        .expect("lease");
    assert_eq!(frame.tasks[0].run_id, run);
}

#[tokio::test]
async fn one_ready_step_causes_only_one_more_claim_among_eight_streams() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let wf = p
        .publish("wake-eight", &single_ir("wake-eight", None))
        .await;
    let mut streams = Vec::new();
    for i in 0..8 {
        let mut worker = p.worker(&format!("member-{i}")).await;
        worker.register_version(&["act.a"], "1.4").await;
        streams.push(open(&mut worker, 1).await);
        park.wait().await;
    }
    // Every poll renews its session before it scans. Count all renewals, even empty claims.
    sqlx::raw_sql(
        "CREATE TABLE wake_renewals (n int);
        CREATE FUNCTION count_renewal() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER AS $$
        BEGIN INSERT INTO wake_renewals VALUES (1); RETURN NEW; END $$;
        CREATE TRIGGER count_renewal AFTER UPDATE ON worker_sessions
        FOR EACH ROW EXECUTE FUNCTION count_renewal()",
    )
    .execute(&p.api.db.pool)
    .await
    .expect("count claims");
    let run = p.start(&wf, &json!({})).await;
    park.resume.add_permits(16);
    let mut frames = tokio::task::JoinSet::new();
    for mut stream in streams {
        frames.spawn(async move { stream.message().await.expect("read").expect("frame") });
    }
    let first = timeout(LIMIT, frames.join_next())
        .await
        .expect("wake")
        .expect("stream")
        .expect("join");
    assert_eq!(first.tasks[0].run_id, run);
    while let Some(frame) = frames.join_next().await {
        assert!(frame.expect("join").tasks.is_empty());
    }
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM wake_renewals")
        .fetch_one(&p.api.db.pool)
        .await
        .expect("renewal count");
    assert_eq!(claims, 1);
}

#[tokio::test]
async fn a_commit_after_the_scan_before_the_claim_commits_wakes_the_stream() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let mut ir = single_ir("wake-busy", None);
    ir["nodes"][0]["activity"] = json!("act.b");
    let busy = p.publish("wake-busy", &ir).await;
    let next = p.publish("wake-next", &single_ir("wake-next", None)).await;
    let mut holder = p.worker("holder").await;
    holder.register_version(&["act.b"], "1.4").await;
    p.start(&busy, &json!({})).await;
    holder.one_task().await;
    p.start(&busy, &json!({})).await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a", "act.b"], "1.4").await;
    let k = key(&p).await;
    let pool = &p.api.db.pool;
    let mut fence = pool.begin().await.expect("fence");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!("drain:{}:{}:wendy", p.tenant, k.namespace_id))
        .execute(&mut *fence)
        .await
        .expect("hold drain lock");
    let mut stream = open(&mut worker, 1).await;
    timeout(LIMIT, async {
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname=current_database()
                AND pg_backend_pid() = ANY(pg_blocking_pids(pid)))",
            )
            .fetch_one(&mut *fence)
            .await
            .expect("blocked claim");
            if blocked {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("claim has scanned and locked the original run");
    // Its only candidate is now full. The new run was outside that scan.
    sqlx::query(
        "INSERT INTO activity_quota_limits
        (tenant_id,namespace_id,activity,max_inflight,updated_by) VALUES ($1,$2,'act.b',1,'admin')",
    )
    .bind(p.tenant.as_uuid())
    .bind(k.namespace_id.as_uuid())
    .execute(pool)
    .await
    .expect("quota");
    let run = p.start(&next, &json!({})).await;
    fence.commit().await.expect("release");
    park.wait().await;
    park.release();
    let frame = timeout(LIMIT, stream.message())
        .await
        .expect("wake")
        .expect("read")
        .expect("lease");
    assert_eq!(frame.tasks[0].run_id, run);
}

#[derive(Clone)]
struct Park {
    reached: Arc<Semaphore>,
    resume: Arc<Semaphore>,
}

impl Park {
    fn new() -> Self {
        Self {
            reached: Arc::new(Semaphore::new(0)),
            resume: Arc::new(Semaphore::new(0)),
        }
    }

    fn options(&self) -> Options {
        let gate = self.clone();
        Options {
            worker: WorkerSettings {
                wake: true,
                idle_retry: Duration::from_secs(60),
                ..WorkerSettings::default()
            },
            park_probe: Some(Arc::new(move |_| {
                let gate = gate.clone();
                Box::pin(async move {
                    gate.reached.add_permits(1);
                    timeout(Duration::from_secs(4), gate.resume.acquire())
                        .await
                        .expect("release the park")
                        .expect("gate")
                        .forget();
                })
            })),
            ..Options::default()
        }
    }

    async fn wait(&self) {
        timeout(LIMIT, self.reached.acquire())
            .await
            .expect("empty claim")
            .expect("gate")
            .forget();
    }

    fn release(&self) {
        self.resume.add_permits(1);
    }
}

#[tokio::test]
async fn a_commit_between_an_empty_claim_and_the_park_wakes_the_stream() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let wf = p
        .publish("wake-stream", &single_ir("wake-stream", None))
        .await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let mut stream = worker
        .client
        .stream_tasks(worker.req(worker.poll_message(1)))
        .await
        .expect("open")
        .into_inner();
    park.wait().await;
    let run = p.start(&wf, &json!({})).await;
    park.release();
    let frame = timeout(LIMIT, stream.message())
        .await
        .expect("wake before idle retry")
        .expect("read")
        .expect("lease");
    assert_eq!(frame.tasks.len(), 1);
    assert_eq!(frame.tasks[0].run_id, run);
}

#[tokio::test]
async fn a_deadline_window_asks_to_reopen_within_fifty_milliseconds() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let mut stream = worker
        .client
        .stream_tasks(worker.req(worker.poll_message(1)))
        .await
        .expect("open")
        .into_inner();
    park.wait().await;
    park.release();
    let frame = timeout(Duration::from_secs(6), stream.message())
        .await
        .expect("deadline")
        .expect("read")
        .expect("hint");
    assert!(frame.tasks.is_empty());
    assert_eq!(frame.retry_after_ms, 50);
}
