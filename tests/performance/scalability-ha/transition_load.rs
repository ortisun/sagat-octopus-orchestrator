//! One measured configuration per fresh database (Task 052-7).
use super::*;
use crate::support::engine::{Replica, Session};
use sagat_domain::definition::WorkflowId;
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::AtomicUsize;

pub(super) struct Plan {
    pub runs: usize,
    pub workers: usize,
    pub replicas: usize,
    rate: Option<usize>,
    seconds: usize,
}

impl Plan {
    pub(super) fn parse(
        mode: &str,
        runs: Option<&str>,
        rate: Option<&str>,
        seconds: Option<&str>,
        pollers: Option<&str>,
    ) -> Result<Self, &'static str> {
        let positive = |s: &str| {
            s.parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("positive integer required")
        };
        match mode {
            "gate"
                if rate.is_none()
                    && seconds.is_none()
                    && pollers.is_none()
                    && positive(runs.unwrap_or("1000"))? == 1000 =>
            {
                Ok(Self {
                    runs: 1000,
                    workers: 16,
                    replicas: 1,
                    rate: None,
                    seconds: 0,
                })
            }
            "open" if runs.is_none() => {
                let rate = positive(rate.ok_or("set SAGAT_PERF_START_RATE")?)?;
                let seconds = positive(seconds.unwrap_or("180"))?;
                let workers = positive(pollers.unwrap_or("8"))?;
                if !matches!(workers, 2 | 8) {
                    return Err("use 2 or 8 pollers per replica");
                }
                let runs = rate
                    .checked_mul(seconds)
                    .filter(|n| *n <= 5_000_000)
                    .ok_or("arrival population exceeds the fixture quota")?;
                Ok(Self {
                    runs,
                    workers: workers * 2,
                    replicas: 2,
                    rate: Some(rate),
                    seconds,
                })
            }
            _ => Err("invalid transition measurement mode or incompatible settings"),
        }
    }
}

pub(super) struct Completions(AtomicUsize);

impl Completions {
    pub(super) fn new(transitions: usize) -> Self {
        Self(AtomicUsize::new(transitions))
    }
    pub(super) fn finished(&self) -> bool {
        self.0.load(Ordering::Relaxed) == 0
    }
    pub(super) fn acknowledge(&self) {
        assert!(
            self.0.fetch_sub(1, Ordering::Relaxed) > 0,
            "unexpected extra completion"
        );
    }
}

pub(super) fn arrival_offset(index: usize, rate: usize) -> Duration {
    Duration::from_secs_f64(index as f64 / rate as f64)
}

// Mirrors receive_delay in sdks/rust/src/worker.rs. The caller supplies the random byte.
pub(super) fn receive_delay(hint: Duration, jitter: u8) -> Duration {
    let ms = if hint.is_zero() {
        1000
    } else {
        hint.as_millis().clamp(50, 60_000)
    };
    let adjusted = (ms * 80 / 100 + ms * u128::from(jitter) * 40 / 25_500).clamp(50, 60_000);
    Duration::from_millis(u64::try_from(adjusted).expect("bounded delay"))
}

pub(super) fn per_second(times_us: &[u64], seconds: usize) -> Vec<usize> {
    let mut counts = vec![0; seconds];
    for &time in times_us {
        if let Some(count) =
            counts.get_mut(usize::try_from(time / 1_000_000).expect("elapsed seconds"))
        {
            *count += 1;
        }
    }
    counts
}

pub(super) fn write_sample(path: &Path, sample: &Value) -> std::io::Result<()> {
    use std::io::Write;
    let bytes = serde_json::to_vec(sample)?;
    std::fs::File::create_new(path)?.write_all(&bytes)
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).expect("elapsed microseconds")
}

struct Arrival {
    run: RunId,
    lateness: Duration,
    accepted: Duration,
}

async fn arrivals(w: &World, wf: WorkflowId, plan: &Plan, start: Instant) -> Vec<Arrival> {
    let Some(rate) = plan.rate else {
        return Vec::new();
    };
    stream::iter(0..plan.runs)
        .map(|index| async move {
            let due = start + arrival_offset(index, rate);
            tokio::time::sleep_until(due.into()).await;
            let lateness = due.elapsed();
            let run = w.start(wf, &json!({"i": index})).await;
            Arrival {
                run,
                lateness,
                accepted: start.elapsed(),
            }
        })
        .buffer_unordered(load_concurrency())
        .collect()
        .await
}

struct Measurements {
    progress: WorkerProgress,
    chain_ends: Vec<u64>,
    empty_polls: usize,
}

async fn worker(
    api: &Replica,
    session: &Session,
    remaining: &Completions,
    final_node: &str,
    start: Instant,
) -> Result<Measurements, &'static str> {
    let mut progress = WorkerProgress::new();
    let mut chain_ends = Vec::new();
    let mut empty_polls = 0;
    while !remaining.finished() {
        let (poll, advice) =
            poll_client::poll_with_advice(api, session, &mut progress.poll_counters)
                .await
                .map_err(|failure| app_error_variant(&failure.error))?;
        progress.record_poll_success(&poll);
        if let Some(hint) = advice {
            empty_polls += 1;
            if !remaining.finished() {
                tokio::time::sleep(receive_delay(hint, uuid::Uuid::new_v4().as_bytes()[0])).await;
            }
            continue;
        }
        for task in poll.tasks {
            let sent = Instant::now();
            api.workers
                .complete(
                    &session.principal,
                    &support::engine::task_ref(&task),
                    b"{}",
                    &format!("done-{}", task.task_id()),
                )
                .await
                .map_err(|error| app_error_variant(&error))?;
            progress.last_done = Instant::now();
            progress.completes.push(progress.last_done - sent);
            let node = task.instance.node().as_str();
            if node == final_node {
                chain_ends.push(micros(progress.last_done - start));
            }
            progress.completions.push(CompletedTask {
                task_id: task.task_id(),
                run_id: task.run_id,
                node: node.to_owned(),
            });
            remaining.acknowledge();
        }
    }
    Ok(Measurements {
        progress,
        chain_ends,
        empty_polls,
    })
}

async fn measure(plan: &Plan, mode: &str, experiment: Option<String>) -> Value {
    let diagnostics = diagnostics::SafeStorageDiagnostics::install();
    let w = world().await;
    let environment = environment(&w).await;
    let (nodes, activities, definition): (&[&str], &[&str], _) = if experiment.is_some() {
        (
            &["a"],
            &["act.a"],
            document("bench-dispatch", "a", vec![activity("a")]),
        )
    } else {
        (
            CHAIN_NODES,
            &["act.a", "act.b", "act.c"],
            document(
                "bench-chain",
                "a",
                vec![
                    with(activity("a"), "next", json!("b")),
                    with(activity("b"), "next", json!("c")),
                    activity("c"),
                ],
            ),
        )
    };
    let final_node = *nodes.last().expect("at least one activity");
    let expected = nodes.len() * plan.runs;
    let (wf, _) = w.publish(definition).await;
    let mut apis = Vec::new();
    for _ in 0..plan.replicas {
        apis.push(w.replica_with_pool(API_POOL).await);
    }
    let mut ids = Vec::with_capacity(plan.runs);
    if plan.rate.is_none() {
        ids.extend(
            start_runs_with_ids(&w, wf, "gate-run", 0, plan.runs)
                .await
                .into_iter()
                .map(|r| r.run_id),
        );
    }
    let principal = w.member("transition-poller", Role::Worker).await;
    let mut sessions = Vec::new();
    for _ in 0..plan.workers {
        sessions.push(w.session_as(&principal, activities, 100).await);
    }

    let remaining = Completions::new(expected);
    let dispatch = dispatch::Dispatch::begin(experiment, mode, &w, &mut apis).await;
    let apis: Vec<_> = apis.into_iter().map(Arc::new).collect();
    diagnostics.reset();
    let start = Instant::now();
    let work = diagnostics::stop_on_first_error(sessions.iter().enumerate().map(|(i, session)| {
        worker(
            &apis[i % apis.len()],
            session,
            &remaining,
            final_node,
            start,
        )
    }));
    let load = async { tokio::try_join!(work, async { Ok(arrivals(&w, wf, plan, start).await) }) };
    let (workers, starts) = if let Some(observer) = &dispatch {
        tokio::select! {
            result = load => result,
            () = observer.maintain() => unreachable!(),
        }
    } else {
        load.await
    }
    .expect("transition worker failed");
    let wall = start.elapsed();
    let report = match dispatch {
        Some(observer) => Some(observer.finish(&w, expected).await),
        None => None,
    };
    ids.extend(starts.iter().map(|r| r.run));
    assert_eq!(ids.len(), plan.runs);
    let mut elapsed = Duration::ZERO;
    let mut completed = Vec::new();
    let mut finished = Vec::new();
    let mut polls = Vec::new();
    let mut completes = Vec::new();
    let mut empty = 0;
    let mut attempts = 0;
    let mut retries = 0;
    for sample in workers {
        let progress = sample.progress;
        if !progress.completions.is_empty() {
            elapsed = elapsed.max(progress.last_done - start);
        }
        attempts += progress.poll_counters.attempts;
        retries += progress.poll_counters.retryable_failures;
        empty += sample.empty_polls;
        completed.extend(progress.completions);
        finished.extend(sample.chain_ends);
        polls.extend(progress.logical_polls.into_iter().map(micros));
        completes.extend(progress.completes.into_iter().map(micros));
    }
    let deadlocks = diagnostics
        .counts()
        .find_map(|(name, count)| (name == "deadlock").then_some(count))
        .unwrap_or_default();
    if let Err(error) = bounded_integrity_oracle(
        INTEGRITY_ORACLE_LIMIT,
        verify_transition_integrity(nodes, &w, &apis, &ids, &completed, deadlocks),
    )
    .await
    {
        panic!("transition integrity failed: {}", error.label());
    }
    assert_eq!(finished.len(), plan.runs);
    assert!(!elapsed.is_zero());
    let submitted: Vec<_> = starts.iter().map(|s| micros(s.accepted)).collect();
    let late: Vec<_> = starts.iter().map(|s| micros(s.lateness)).collect();
    let accepted = per_second(&submitted, plan.seconds);
    let chains = per_second(&finished, plan.seconds);
    let mut result = json!({
        "mode":mode, "commit":sh("git", &["rev-parse","HEAD"]), "environment":environment,
        "workers":plan.workers, "replicas":plan.replicas, "tenant_count":1,
        "runs":plan.runs, "transitions":completed.len(),
        "elapsed_us":micros(elapsed), "wall_us":micros(wall),
        "transitions_per_second": completed.len() as f64 / elapsed.as_secs_f64(),
        "arrival_rate":plan.rate, "window_seconds":plan.seconds,
        "accepted_by_second":accepted, "chains_by_second":chains,
        "accepted_us":submitted, "arrival_lateness_us":late, "chain_end_us":finished,
        "poll_attempts":attempts,"poll_retries":retries,"empty_polls":empty,
        "logical_poll_us":polls,"complete_us":completes
    });
    if let Some(sample) = report {
        result["dispatch"] = sample;
        result["activities_per_run"] = json!(nodes.len());
    }
    result
}

pub(super) async fn run(mode: &str) {
    let setting =
        |name| std::env::var_os(name).map(|s| s.into_string().expect("UTF-8 measurement setting"));
    let plan = Plan::parse(
        mode,
        setting("SAGAT_PERF_TRANSITION_RUNS").as_deref(),
        setting("SAGAT_PERF_START_RATE").as_deref(),
        setting("SAGAT_PERF_TRANSITION_SECONDS").as_deref(),
        setting("SAGAT_PERF_POLLERS_PER_REPLICA").as_deref(),
    )
    .expect("transition settings");
    assert!(
        load_concurrency() > 0,
        "positive submission concurrency required"
    );
    let name = setting("SAGAT_PERF_TRANSITION_JSON").expect("set SAGAT_PERF_TRANSITION_JSON");
    let path = Path::new(&name);
    assert!(
        path.is_absolute() && !path.exists(),
        "use a new absolute output path"
    );
    let sample = support::bounded::within(
        "transition measurement",
        Duration::from_secs(1800),
        measure(&plan, mode, setting("SAGAT_PERF_DISPATCH")),
    )
    .await;
    write_sample(path, &sample).expect("write fresh transition measurement");
    section(
        "Step transitions",
        &format!(
            "{}\n\nMode `{}`, {} replicas, {} workers, {} runs, {} transitions. Measured {} transitions/s. The integrity checks passed.\n",
            sample["environment"].as_str().expect("environment"),
            mode,
            plan.replicas,
            plan.workers,
            plan.runs,
            sample["transitions"],
            sample["transitions_per_second"]
        ),
    );
}
