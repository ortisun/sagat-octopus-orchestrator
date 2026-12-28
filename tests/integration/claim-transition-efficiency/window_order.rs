//! The order a poll tries its candidates in (design 038, FR-038-004, OD-2026-11-12-3): a lone poll
//! tries them oldest first; polls in flight together start at different points of the same window.
//! No candidate is removed from any poll's window.

use crate::support::engine::{Workers, World, activity, document, world};
use serde_json::json;

async fn one_activity(w: &World, name: &str) -> sagat_domain::definition::WorkflowId {
    w.publish(document(name, "a", vec![activity("a")])).await.0
}

/// `worker_claim_candidates_total{stage}` so far, zero before its first increment.
fn claim_stage(telemetry: &sagat_telemetry::Metrics, name: &str) -> u64 {
    telemetry
        .render()
        .lines()
        .find(|line| {
            line.starts_with("worker_claim_candidates_total{")
                && line.contains(&format!("stage=\"{name}\""))
        })
        .and_then(|line| line.rsplit(' ').next())
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// One worker alone is leased its tasks in the order they became ready.
#[tokio::test]
async fn a_lone_poll_is_served_oldest_first() {
    let w = world().await;
    let workflow = one_activity(&w, "lone-order").await;
    let session = w.session(&["act.a"]).await;
    let mut started = Vec::new();
    for _ in 0..4 {
        started.push(w.start(workflow, &json!({})).await);
    }
    let mut leased = Vec::new();
    for _ in 0..4 {
        let tasks = w.poll(&session, 1).await;
        assert_eq!(tasks.len(), 1);
        leased.push(tasks[0].run_id);
    }
    assert_eq!(leased, started, "oldest first, one at a time");
}

/// Worker A reads four candidates and is held while it leases the first. Worker B, polling
/// meanwhile, starts past what A asked for and tries only runs A is not going to try first:
/// two probes for two leases. Tried in the same order as A, B would probe A's held run first.
#[test]
fn a_poll_in_flight_with_another_starts_past_it() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (telemetry, recorder) =
        sagat_telemetry::Metrics::detached(std::time::Duration::from_secs(60));
    metrics::with_local_recorder(&recorder, || {
        runtime.block_on(in_flight_together(&telemetry));
    });
}

async fn in_flight_together(telemetry: &sagat_telemetry::Metrics) {
    let w = world().await;
    let workflow = one_activity(&w, "together-order").await;
    let a = w.session(&["act.a"]).await;
    let b = w.session(&["act.a"]).await;
    sqlx::query("CREATE TABLE held_worker (worker text NOT NULL)")
        .execute(&w.db.pool)
        .await
        .expect("barrier target");
    sqlx::query("INSERT INTO held_worker VALUES ($1)")
        .bind(a.worker_id.to_string())
        .execute(&w.db.pool)
        .await
        .expect("A is the one held");
    sqlx::query("GRANT SELECT ON held_worker TO PUBLIC")
        .execute(&w.db.pool)
        .await
        .expect("readable by the runtime role");
    sqlx::query(
        "CREATE FUNCTION hold_a_lease() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
           IF OLD.status = 'READY' AND NEW.status = 'LEASED' \
              AND NEW.leased_by = (SELECT worker FROM held_worker) THEN \
             PERFORM pg_advisory_xact_lock_shared(910380008); END IF; RETURN NEW; END $$",
    )
    .execute(&w.db.pool)
    .await
    .expect("barrier function");
    sqlx::query("CREATE TRIGGER hold_a_lease BEFORE UPDATE ON steps FOR EACH ROW EXECUTE FUNCTION hold_a_lease()")
        .execute(&w.db.pool)
        .await
        .expect("barrier trigger");
    let mut barrier = w.db.pool.begin().await.expect("barrier");
    sqlx::query("SELECT pg_advisory_xact_lock(910380008)")
        .execute(&mut *barrier)
        .await
        .expect("hold the barrier");
    let mut started = Vec::new();
    for _ in 0..4 {
        started.push(w.start(workflow, &json!({})).await);
    }
    let poll_a = w.workers.poll(&a.principal, a.worker_id, &a.token, 2, None);
    tokio::pin!(poll_a);
    let held =
        crate::support::eventually("A is held while it leases its first candidate", || async {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype = 'advisory' AND NOT granted \
               AND objid = 910380008 AND database = (SELECT oid FROM pg_database \
               WHERE datname = current_database()))",
            )
            .fetch_one(&w.db.pool)
            .await
            .expect("observe the barrier");
            waiting.then_some(())
        });
    tokio::select! {
        result = &mut poll_a => panic!("A passed the barrier: {result:?}"),
        () = held => {}
    }
    let probed = claim_stage(telemetry, "probed");
    let taken_by_b = w.poll(&b, 2).await;
    let probed_by_b = claim_stage(telemetry, "probed") - probed;
    assert_eq!(taken_by_b.len(), 2, "B is served while A is held");
    assert_eq!(
        probed_by_b, 2,
        "B starts past the two tasks A asked for: it never tries the run A holds"
    );
    barrier.commit().await.expect("release A");
    let taken_by_a = poll_a.await.expect("A's poll");
    assert_eq!(taken_by_a.len(), 2, "A is served all it asked for");
    let mut all: Vec<_> = taken_by_a
        .iter()
        .chain(&taken_by_b)
        .map(|task| task.run_id)
        .collect();
    all.sort_unstable();
    started.sort_unstable();
    assert_eq!(all, started, "every ready run is leased once");
}

/// K polls of one namespace in flight together on one window (design 038, T038-4, SC-038-001).
/// Four workers ask for one task each from four ready runs, and each is held as it leases, so all
/// four are in flight at once. Each starts at its own point of the window and tries one candidate:
/// four probes and four runs opened for four leases. Tried in one order they would make ten probes
/// (the k-th poll skipping the k-1 runs held before it).
#[test]
fn k_polls_in_flight_together_probe_once_per_lease() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (telemetry, recorder) =
        sagat_telemetry::Metrics::detached(std::time::Duration::from_secs(60));
    metrics::with_local_recorder(&recorder, || {
        runtime.block_on(k_in_flight(&telemetry, 4));
    });
}

async fn k_in_flight(telemetry: &sagat_telemetry::Metrics, k: usize) {
    let w = world().await;
    let workflow = one_activity(&w, "k-in-flight").await;
    let mut sessions = Vec::new();
    for _ in 0..k {
        sessions.push(w.session(&["act.a"]).await);
    }
    sqlx::query("CREATE TABLE held_workers (worker text NOT NULL)")
        .execute(&w.db.pool)
        .await
        .expect("barrier targets");
    for session in &sessions {
        sqlx::query("INSERT INTO held_workers VALUES ($1)")
            .bind(session.worker_id.to_string())
            .execute(&w.db.pool)
            .await
            .expect("held");
    }
    sqlx::query("GRANT SELECT ON held_workers TO PUBLIC")
        .execute(&w.db.pool)
        .await
        .expect("readable by the runtime role");
    sqlx::query(
        "CREATE FUNCTION hold_leases() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
           IF OLD.status = 'READY' AND NEW.status = 'LEASED' \
              AND NEW.leased_by IN (SELECT worker FROM held_workers) THEN \
             PERFORM pg_advisory_xact_lock_shared(910380004); END IF; RETURN NEW; END $$",
    )
    .execute(&w.db.pool)
    .await
    .expect("barrier function");
    sqlx::query("CREATE TRIGGER hold_leases BEFORE UPDATE ON steps FOR EACH ROW EXECUTE FUNCTION hold_leases()")
        .execute(&w.db.pool)
        .await
        .expect("barrier trigger");
    let mut barrier = w.db.pool.begin().await.expect("barrier");
    sqlx::query("SELECT pg_advisory_xact_lock(910380004)")
        .execute(&mut *barrier)
        .await
        .expect("hold the barrier");
    let mut started = Vec::new();
    for _ in 0..k {
        started.push(w.start(workflow, &json!({})).await);
    }
    let before = (
        claim_stage(telemetry, "probed"),
        claim_stage(telemetry, "opened"),
        claim_stage(telemetry, "leased"),
    );
    let mut polls = Vec::new();
    for (held, session) in sessions.iter().enumerate() {
        let mut poll = Box::pin(w.workers.poll(
            &session.principal,
            session.worker_id,
            &session.token,
            1,
            None,
        ));
        // Started one after the other, each held before the next begins: all k are in flight.
        let waiting = crate::support::eventually("the poll is held as it leases", || async {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND NOT granted \
                   AND objid = 910380004 AND database = (SELECT oid FROM pg_database \
                   WHERE datname = current_database())",
            )
            .fetch_one(&w.db.pool)
            .await
            .expect("observe the barrier");
            (waiting == i64::try_from(held + 1).expect("small")).then_some(())
        });
        tokio::select! {
            result = &mut poll => panic!("poll {held} passed the barrier: {result:?}"),
            () = waiting => {}
        }
        polls.push(poll);
    }
    barrier.commit().await.expect("release them");
    let mut leased = Vec::new();
    for poll in polls {
        let tasks = poll.await.expect("poll");
        assert_eq!(tasks.len(), 1, "each poll is served what it asked for");
        leased.push(tasks[0].run_id);
    }
    leased.sort_unstable();
    started.sort_unstable();
    assert_eq!(leased, started, "every run leased once");
    let k = u64::try_from(k).expect("small");
    assert_eq!(
        (
            claim_stage(telemetry, "probed") - before.0,
            claim_stage(telemetry, "opened") - before.1,
            claim_stage(telemetry, "leased") - before.2,
        ),
        (k, k, k),
        "one probe and one opened run per lease"
    );
}

fn counter(telemetry: &sagat_telemetry::Metrics, name: &str) -> u64 {
    telemetry
        .render()
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(' ')?;
            (key == name).then(|| value.parse().expect("integer counter"))
        })
        .unwrap_or_default()
}

fn measured_walk(locked: usize, total: usize, expected_probes: u64) -> std::time::Duration {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (telemetry, recorder) =
        sagat_telemetry::Metrics::detached(std::time::Duration::from_secs(60));
    metrics::with_local_recorder(&recorder, || {
        runtime.block_on(async {
            let mut w = world().await;
            w.workers = w.workers.with_poll_bound(8);
            let workflow = one_activity(&w, "bounded-contention").await;
            let session = w.session(&["act.a"]).await;
            let mut runs = Vec::new();
            for _ in 0..total {
                runs.push(w.start(workflow, &json!({})).await);
            }
            let mut held = w.db.pool.begin().await.expect("barrier");
            for run in &runs[..locked] {
                sqlx::query("SELECT id FROM runs WHERE id = $1 FOR UPDATE")
                    .bind(run.as_uuid())
                    .fetch_one(&mut *held)
                    .await
                    .expect("hold run");
            }
            let started = std::time::Instant::now();
            let tasks = w.poll(&session, 5).await;
            let elapsed = started.elapsed();
            let probes = claim_stage(&telemetry, "probed");
            eprintln!(
                "held={locked} total={total} probes={probes} leases={}",
                tasks.len()
            );
            assert_eq!(probes, expected_probes);
            assert_eq!(
                counter(&telemetry, "worker_poll_statements_total"),
                5,
                "session and two scans"
            );
            assert_eq!(counter(&telemetry, "worker_poll_bounded_total"), 1);
            assert_eq!(counter(&telemetry, "worker_poll_refetched_total"), 1);
            if locked == 8 {
                assert_eq!(tasks.len(), 1);
                assert_eq!(tasks[0].run_id, runs[locked]);
            } else {
                assert!(tasks.is_empty());
            }
            held.rollback().await.expect("release barrier");
            assert_eq!(w.poll(&session, 1).await[0].run_id, runs[0]);
            elapsed
        })
    })
}

#[test]
#[ignore = "wall-clock check on a quiet host, see the execution engine runbook"]
fn a_static_backlog_behind_eight_locked_runs_is_leased_within_one_hundred_milliseconds() {
    let elapsed = measured_walk(8, 9, 9);
    eprintln!("locked=8 leased=1 poll_duration={elapsed:?}");
    assert!(
        elapsed <= std::time::Duration::from_millis(100),
        "{elapsed:?}"
    );
}

#[test]
fn a_poll_stops_after_eight_probes_that_met_contention() {
    measured_walk(20, 21, 16);
}

#[test]
fn the_second_fetch_skips_the_runs_the_first_probed() {
    measured_walk(8, 9, 9);
}

#[tokio::test]
async fn a_third_round_after_a_spread_one_stays_spread() {
    use sagat_application::instances::{InstanceKind, Member};
    use sagat_infra_postgres::PgInstanceStore;
    let w = world().await;
    let replica = w.replica().await;
    let engine = |id| {
        Member::new(
            PgInstanceStore::new(replica.execution_pool.clone()),
            uuid::Uuid::from_u128(id),
            InstanceKind::ExecutionEngine,
            "0.3.0",
            &[],
            None,
        )
    };
    let first = engine(1);
    let second = engine(2);
    first.register().await.expect("first member");
    second.register().await.expect("second member");
    let rank = second.poll_rank();
    second.beat().await.expect("heartbeat");
    let now = std::time::Instant::now();
    let workers = replica.workers.with_poll_spread_clock(rank, move || now);
    let workflow = one_activity(&w, "spread-rounds").await;
    let session = w.session(&["act.a"]).await;
    let mut runs = Vec::new();
    for _ in 0..5 {
        runs.push(w.start(workflow, &json!({})).await);
    }
    let mut held = w.db.pool.begin().await.expect("barrier");
    sqlx::query("SELECT id FROM runs WHERE id = $1 FOR UPDATE")
        .bind(runs[0].as_uuid())
        .fetch_one(&mut *held)
        .await
        .expect("hold oldest");
    let poll = || {
        workers.poll(
            &session.principal,
            session.worker_id,
            &session.token,
            1,
            None,
        )
    };
    assert_eq!(poll().await.expect("first poll")[0].run_id, runs[1]);
    held.rollback().await.expect("release oldest");
    assert_eq!(poll().await.expect("spread")[0].run_id, runs[3]);
    assert_eq!(poll().await.expect("still spread")[0].run_id, runs[2]);
    assert_eq!(w.poll(&session, 1).await[0].run_id, runs[0]);
}

#[tokio::test]
async fn two_bounded_unary_polls_in_a_row_answer_fifty_then_idle_retry() {
    use crate::support::{
        api::Options,
        worker::{platform_with, single_ir},
    };
    let options = Options {
        worker: sagat_application::worker::WorkerSettings {
            poll_bound: 8,
            idle_retry: std::time::Duration::from_secs(30),
            ..Default::default()
        },
        ..Default::default()
    };
    let p = platform_with(options).await;
    let workflow = p
        .publish("fast-retry", &single_ir("fast-retry", None))
        .await;
    let mut worker = p.worker("fast-poller").await;
    worker.register(&["act.a"]).await;
    for _ in 0..18 {
        p.start(&workflow, &json!({})).await;
    }
    let mut held = p.api.db.pool.begin().await.expect("barrier");
    let locked = sqlx::query("SELECT id FROM runs FOR UPDATE")
        .fetch_all(&mut *held)
        .await
        .expect("hold every candidate");
    assert_eq!(locked.len(), 18);
    for expected in [50, 30_000] {
        let request = worker.req(worker.poll_message(5));
        let answer = worker
            .client
            .poll_tasks(request)
            .await
            .expect("poll")
            .into_inner();
        assert!(answer.tasks.is_empty());
        assert_eq!(answer.retry_after_ms, expected);
    }
    held.rollback().await.expect("release barrier");
    let request = worker.req(worker.poll_message(5));
    let answer = worker
        .client
        .poll_tasks(request)
        .await
        .expect("poll")
        .into_inner();
    assert_eq!(answer.tasks.len(), 5);
    assert_eq!(answer.retry_after_ms, 0);
}

/// Hold leases before commit so every poll sees the same candidate window.
#[derive(Default)]
struct HoldLease {
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl sagat_application::worker::ClaimWatch for HoldLease {
    fn consumer_gone(&self) -> bool {
        false
    }

    fn before_commit(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            self.entered.notify_one();
            self.release.notified().await;
        })
    }
}

async fn registered_engines(w: &World, spread: bool) -> (Workers, Workers) {
    use sagat_application::instances::{InstanceKind, Member};
    use sagat_infra_postgres::PgInstanceStore;
    let replica = w.replica().await;
    let engine = |id| {
        Member::new(
            PgInstanceStore::new(replica.execution_pool.clone()),
            uuid::Uuid::from_u128(id),
            InstanceKind::ExecutionEngine,
            "0.3.0",
            &[],
            None,
        )
    };
    let first = engine(1);
    let second = engine(2);
    first.register().await.expect("member");
    second.register().await.expect("member");
    if !spread {
        return (w.workers.clone(), replica.workers);
    }
    let left = first.poll_rank();
    let right = second.poll_rank();
    first.beat().await.expect("heartbeat");
    second.beat().await.expect("heartbeat");

    // The barrier order is the subject of this test. A slow database must not
    // push the second round outside the contention interval.
    let now = std::time::Instant::now();
    (
        w.workers.clone().with_poll_spread_clock(left, move || now),
        replica.workers.with_poll_spread_clock(right, move || now),
    )
}

#[test]
fn unspread_polls_revisit_the_other_engines_held_runs() {
    four_polls(false);
}

#[test]
fn a_second_round_after_contention_probes_once_per_lease_in_each_of_two_instances() {
    four_polls(true);
}

fn four_polls(spread: bool) {
    use crate::support::bounded::{LIFECYCLE_LIMIT, within};
    use sagat_application::worker::MAX_POLL_BYTES;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (telemetry, recorder) =
        sagat_telemetry::Metrics::detached(std::time::Duration::from_secs(60));
    metrics::with_local_recorder(&recorder, || {
        runtime.block_on(within(
            "two replicas granting leases",
            LIFECYCLE_LIMIT,
            async {
                let w = world().await;
                let (left, right) = registered_engines(&w, spread).await;
                let workflow = one_activity(&w, "four-ready-pollers").await;
                let warmup = w
                    .publish(document("seed-contention", "b", vec![activity("b")]))
                    .await
                    .0;
                let busy = w.start(warmup, &json!({})).await;
                let seed = w.session(&["act.b"]).await;
                let mut sessions = Vec::new();
                let mut runs = Vec::new();
                let mut barriers = Vec::new();
                for _ in 0..4 {
                    runs.push(w.start(workflow, &json!({})).await);
                    sessions.push(w.session(&["act.a"]).await);
                    barriers.push(HoldLease::default());
                }
                // Both engines meet the same locked run. The lock stays held while
                // they serve another activity in this namespace on a full window.
                let mut held = w.db.pool.begin().await.expect("barrier");
                sqlx::query("SELECT id FROM runs WHERE id = $1 FOR UPDATE")
                    .bind(busy.as_uuid())
                    .fetch_one(&mut *held)
                    .await
                    .expect("hold seed");
                for engine in [&left, &right] {
                    assert!(
                        engine
                            .poll(&seed.principal, seed.worker_id, &seed.token, 1, None)
                            .await
                            .expect("seed")
                            .is_empty()
                    );
                }
                assert_eq!(claim_stage(&telemetry, "probed"), 2);
                let mut polls = Vec::new();
                for ((session, barrier), engine) in sessions
                    .iter()
                    .zip(&barriers)
                    .zip([&left, &left, &right, &right])
                {
                    let mut poll = Box::pin(engine.poll_bounded(
                        &session.principal,
                        session.worker_id,
                        &session.token,
                        1,
                        MAX_POLL_BYTES,
                        None,
                        barrier,
                    ));
                    tokio::select! {
                        () = barrier.entered.notified() => {}
                        result = &mut poll => panic!("lease missed the barrier: {result:?}"),
                    }
                    polls.push(poll);
                }
                for (index, ((poll, barrier), run)) in
                    polls.into_iter().zip(&barriers).zip(runs).enumerate()
                {
                    let before = claim_stage(&telemetry, "probed");
                    barrier.release.notify_one();
                    let tasks = poll.await.expect("lease");
                    assert_eq!(tasks.len(), 1);
                    assert_eq!(tasks[0].run_id, run);
                    let expected = if !spread && index >= 2 { 3 } else { 1 };
                    assert_eq!(claim_stage(&telemetry, "probed") - before, expected);
                }
                assert_eq!(
                    counter(&telemetry, "worker_poll_spread_total"),
                    if spread { 2 } else { 0 }
                );
                held.rollback().await.expect("unlock");
            },
        ))
    });
}

#[test]
fn one_poller_per_instance_stays_spread_within_a_second_of_contention() {
    use crate::support::bounded::{LIFECYCLE_LIMIT, within};
    use sagat_application::worker::MAX_POLL_BYTES;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (telemetry, recorder) =
        sagat_telemetry::Metrics::detached(std::time::Duration::from_secs(60));
    metrics::with_local_recorder(&recorder, || {
        runtime.block_on(within(
            "two replicas granting leases",
            LIFECYCLE_LIMIT,
            async {
                let w = world().await;
                let (left, right) = registered_engines(&w, true).await;
                let workflow = one_activity(&w, "two-ready-pollers").await;
                let a = w.session(&["act.a"]).await;
                let b = w.session(&["act.a"]).await;
                for _ in 0..6 {
                    w.start(workflow, &json!({})).await;
                }
                for expected in [3, 2] {
                    let before = claim_stage(&telemetry, "probed");
                    let barrier = HoldLease::default();
                    let poll = left.poll_bounded(
                        &a.principal,
                        a.worker_id,
                        &a.token,
                        1,
                        MAX_POLL_BYTES,
                        None,
                        &barrier,
                    );
                    tokio::pin!(poll);
                    tokio::select! {
                        () = barrier.entered.notified() => {}
                        result = &mut poll => panic!("first lease missed the barrier: {result:?}"),
                    }
                    let other = right
                        .poll(&b.principal, b.worker_id, &b.token, 1, None)
                        .await
                        .expect("right");
                    barrier.release.notify_one();
                    let holder = poll.await.expect("left");
                    assert_eq!((holder.len(), other.len()), (1, 1));
                    assert_ne!(holder[0].run_id, other[0].run_id);
                    let probes = claim_stage(&telemetry, "probed") - before;
                    assert_eq!(probes, expected);
                }
                assert_eq!(counter(&telemetry, "worker_poll_spread_total"), 1);
            },
        ))
    });
}

/// Model a rolling upgrade. The session is registered on a scoped engine and polls a
/// root-only replica sharing its database. Only a transaction counts as a probe.
fn mixed_version_poll(protocol: &str, wanted: u32, expected_fetched: u64) {
    use sagat_application::{
        clock::SystemClock,
        entropy::SystemEntropy,
        execution::Engine,
        worker::{Capabilities, WorkerService, WorkerSettings},
    };
    use sagat_infra_ir::JsonEvaluator;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (telemetry, recorder) =
        sagat_telemetry::Metrics::detached(std::time::Duration::from_secs(60));
    metrics::with_local_recorder(&recorder, || {
        runtime.block_on(async {
        let w = world().await;
        w.bind_everything(&w.worker).await;
        let newer = WorkerService::new(
            w.store.clone().with_scoped_worker_protocol(), SystemClock,
            Engine::new(JsonEvaluator), SystemEntropy, WorkerSettings::default(),
        );
        let session = newer.register(&w.worker, "payments", "mixed-version", &Capabilities {
            activities: vec!["act.a".to_owned()], languages: vec!["rust".to_owned()],
            pools: Vec::new(), max_inflight: 8, protocol_version: protocol.to_owned(),
        }).await.expect("register");
        assert_eq!(session.accepted_protocol_version,protocol);
        let workflow = one_activity(&w,"behind-compensation").await;
        let source = w.start(workflow,&json!({})).await;
        // The owner fixture builds nine older scoped candidates, each at a distinct path.
        let copied = sqlx::query(
            "INSERT INTO steps SELECT (jsonb_populate_record(NULL::steps, to_jsonb(s) || jsonb_build_object( \
             'step_id', gen_random_uuid()::text, 'kind', 'COMPENSATION', 'node', 'a~c', \
             'instance_path_nodes', jsonb_build_array('items'), \
             'instance_path_indices', jsonb_build_array(i)))).* \
             FROM steps s CROSS JOIN generate_series(0,8) AS i \
             WHERE s.tenant_id=$1 AND s.run_id=$2 AND s.node='a' AND cardinality(s.instance_path_nodes)=0"
        ).bind(w.admin.tenant_id().as_uuid()).bind(source.as_uuid()).execute(&w.db.pool).await.expect("copy scoped rows");
        assert_eq!(copied.rows_affected(),9);
        sqlx::query("UPDATE steps SET status='SUCCEEDED', routed=true WHERE tenant_id=$1 AND run_id=$2 AND cardinality(instance_path_nodes)=0")
            .bind(w.admin.tenant_id().as_uuid()).bind(source.as_uuid()).execute(&w.db.pool).await.expect("hide source root");
        let forward = w.start(workflow,&json!({})).await;
        let tasks = w.workers.poll(&w.worker,session.worker_id,session.session_token.expose(),wanted,None).await.expect("older engine");
        assert_eq!(tasks.len(),1);
        assert_eq!(tasks[0].run_id,forward);
        assert_eq!(claim_stage(&telemetry,"fetched"),expected_fetched);
        assert_eq!(claim_stage(&telemetry,"probed"),1);
        assert_eq!(claim_stage(&telemetry,"opened"),1);
    })
    });
}

#[test]
fn a_minor_four_session_reaches_its_forward_work_behind_nine_scoped_compensations() {
    mixed_version_poll("1.4", 1, 1);
}

#[test]
fn probed_counts_only_a_begun_claim_transaction() {
    mixed_version_poll("1.5", 3, 10);
}

#[tokio::test]
async fn a_retry_reaches_the_ready_run_behind_two_contended_walks() {
    use sagat_application::worker::{MAX_POLL_BYTES, Unwatched};
    // Keep expiry out of the lock test. The unit test advances the clock across expiry.
    let w = crate::support::engine::world_with(sagat_application::worker::WorkerSettings {
        poll_bound: 8,
        idle_retry: std::time::Duration::from_secs(60),
        ..Default::default()
    })
    .await;
    let workflow = one_activity(&w, "deferred-ready").await;
    let first = w.session(&["act.a"]).await;
    let other = w.session(&["act.a"]).await;
    let mut runs = Vec::new();
    for _ in 0..17 {
        runs.push(w.start(workflow, &json!({})).await);
    }
    let mut held = w.db.pool.begin().await.expect("barrier");
    for run in &runs[..16] {
        sqlx::query("SELECT id FROM runs WHERE id = $1 FOR UPDATE")
            .bind(run.as_uuid())
            .fetch_one(&mut *held)
            .await
            .expect("hold head");
    }
    for session in [&first, &other] {
        let window = w
            .workers
            .poll_window(
                &session.principal,
                session.worker_id,
                &session.token,
                5,
                MAX_POLL_BYTES,
                None,
                &Unwatched,
            )
            .await
            .expect("bounded poll");
        assert!(
            window.tasks.is_empty() && window.deferred,
            "sessions have independent turns"
        );
    }
    let tasks = w.poll(&first, 5).await;
    assert_eq!(tasks.len(), 1, "retry repeated the first sixteen probes");
    assert_eq!(tasks[0].run_id, runs[16]);
    held.rollback().await.expect("release barrier");
    assert_eq!(w.poll(&first, 1).await[0].run_id, runs[0]);
}

#[tokio::test]
async fn a_bounded_spread_poll_refetches_in_its_own_turn() {
    let w = world().await;
    let (_, right) = registered_engines(&w, true).await;
    let right = right.with_poll_bound(8);
    let workflow = one_activity(&w, "bounded-spread").await;
    let session = w.session(&["act.a"]).await;
    let mut runs = Vec::new();
    for _ in 0..20 {
        runs.push(w.start(workflow, &json!({})).await);
    }
    let mut held = w.db.pool.begin().await.expect("barrier");
    for run in &runs[..18] {
        sqlx::query("SELECT id FROM runs WHERE id = $1 FOR UPDATE")
            .bind(run.as_uuid())
            .fetch_one(&mut *held)
            .await
            .expect("hold runs");
    }
    let poll = || {
        right.poll(
            &session.principal,
            session.worker_id,
            &session.token,
            5,
            None,
        )
    };
    assert!(poll().await.expect("observe contention").is_empty());
    // The next round begins at rank one's offset ten. The second scan
    // excludes both sets of contended runs, leaving the last two ready.
    let tasks = poll().await.expect("spread retry");
    let leased: Vec<_> = tasks.iter().map(|task| task.run_id).collect();
    assert_eq!(leased, [runs[19], runs[18]]);
    held.rollback().await.expect("release");
}
