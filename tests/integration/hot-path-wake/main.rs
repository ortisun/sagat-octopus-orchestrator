//! Committed work interrupts an idle stream. Every wake still needs a normal claim.
#![allow(clippy::expect_used, clippy::panic)]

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
        .publish("wake-remote", &single_ir("wake-remote", None))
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
    sender.shutdown().await;
    receiver.shutdown().await;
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
    let p = platform_with(Options {
        wake_registry: Some(registry.clone()),
        ..park.options()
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
    park.release();
}

#[tokio::test]
async fn a_second_step_after_a_fan_out_is_woken_at_once() {
    let park = Park::new();
    let p = platform_with(park.options()).await;
    let wf = p
        .publish("wake-burst", &single_ir("wake-burst", None))
        .await;
    let mut worker = p.worker("wendy").await;
    worker.register_version(&["act.a"], "1.4").await;
    let mut stream = open(&mut worker, 6).await;
    park.wait().await;
    for _ in 0..5 {
        p.start(&wf, &json!({})).await;
    }
    park.release();
    let batch = timeout(LIMIT, stream.message())
        .await
        .expect("first wake")
        .expect("read")
        .expect("lease");
    assert_eq!(batch.tasks.len(), 5);
    park.wait().await;
    let run = p.start(&wf, &json!({})).await;
    park.release();
    let frame = timeout(LIMIT, stream.message())
        .await
        .expect("second wake")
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
