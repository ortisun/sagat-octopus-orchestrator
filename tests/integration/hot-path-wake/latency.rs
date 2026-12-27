//! Opt-in measurement of the first and subsequent ready-to-lease intervals.
use super::{Options, Platform, Worker, WorkerSettings, broker, open, platform_with, support};
use futures_util::{StreamExt, stream};
use sagat_application::worker::wake::{CommitWake, WakeRegistry};
use sagat_infra_nats::{NatsWake, NatsWakeAuth, NatsWakeConfig};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn distribution(samples: Vec<i64>, expected: usize) -> Option<Value> {
    if expected == 0 || samples.len() != expected || samples.iter().any(|s| *s < 0) {
        return None;
    }
    let mut sorted = samples.clone();
    sorted.sort_unstable();
    let rank = |percent: usize| sorted[(expected * percent).div_ceil(100) - 1];
    Some(json!({"samples_us": samples, "p50_us": rank(50), "p99_us": rank(99)}))
}

#[test]
fn latency_requires_every_interval_and_uses_nearest_rank() {
    assert!(distribution(vec![], 0).is_none());
    assert!(distribution(vec![-1, 1], 2).is_none());
    assert!(distribution(vec![1], 2).is_none());
    assert!(distribution(vec![1, 2, 3], 2).is_none());
    let sample = distribution((1..=101).rev().collect(), 101).expect("complete sample");
    assert_eq!(sample["p50_us"], 51);
    assert_eq!(sample["p99_us"], 100);
    assert_eq!(sample["samples_us"][0], 101);
    assert_eq!(distribution(vec![0], 1).expect("one interval")["p99_us"], 0);
}

/// Hold the first empty poll of each stream at the same barrier. All later parks
/// have the normal idle timer, including those in the wake-off comparison.
fn park_barrier(gate: Arc<tokio::sync::Barrier>) -> sagat_api_grpc::DeliveryProbe {
    let arrivals = AtomicUsize::new(0);
    Arc::new(move |_| {
        let first = arrivals.fetch_add(1, Ordering::Relaxed) < 3;
        let gate = gate.clone();
        Box::pin(async move {
            if first {
                gate.wait().await;
            }
        })
    })
}

async fn consume(mut worker: Worker<'_>, runs: usize) {
    let mut completed = 0;
    while completed < runs {
        let mut frames = open(&mut worker, 16).await;
        while let Some(frame) = frames.message().await.expect("read stream") {
            if frame.tasks.is_empty() {
                let delay = u64::try_from(frame.retry_after_ms).expect("valid retry hint");
                tokio::time::sleep(Duration::from_millis(delay)).await;
                break;
            }
            for task in frame.tasks {
                let reply = worker
                    .complete(&task, &json!({}))
                    .await
                    .expect("completion");
                assert!(!reply.already_applied);
                completed += 1;
            }
            assert!(completed <= runs);
            if completed == runs {
                return;
            }
        }
    }
}

async fn measure(enabled: bool, maximum: usize, seconds: usize, runs: usize) -> Value {
    let (nats, account) = broker::isolated_account().await;
    let directory = tempfile::tempdir().expect("private credentials");
    let plane = Arc::new(WakeRegistry::default());
    let engine = Arc::new(WakeRegistry::default());
    let connect = |registry, subscribe: bool| {
        let file = directory.path().join(if subscribe {
            "engine.creds"
        } else {
            "plane.creds"
        });
        std::fs::write(&file, broker::credentials(&account, subscribe)).expect("fixture identity");
        let config = NatsWakeConfig::new(
            nats.url(),
            NatsWakeAuth::CredentialsFile(file.display().to_string()),
            *uuid::Uuid::new_v4().as_bytes(),
        );
        NatsWake::connect(config, registry, subscribe).expect("wake transport")
    };
    let sender = connect(plane.clone(), false);
    let receiver = connect(engine.clone(), true);
    for transport in [&sender, &receiver] {
        assert!(
            tokio::time::timeout(Duration::from_secs(10), transport.wait_until_ready())
                .await
                .expect("broker ready")
        );
    }
    let worker = WorkerSettings {
        wake: enabled,
        ..Default::default()
    };
    let starts = platform_with(Options {
        worker,
        wake_registry: Some(plane.clone()),
        wake_sink: Some(Arc::new(CommitWake {
            registry: plane,
            publisher: Some(sender.clone()),
        })),
        ..Default::default()
    })
    .await;
    let db = &starts.api.db;
    let second = support::attach_existing_db(&db.admin_url, &db.name).await;
    let ready = Arc::new(tokio::sync::Barrier::new(4));
    let streams = Platform {
        tenant: starts.tenant,
        other_tenant: starts.other_tenant,
        api: support::api::start_on_db(
            second,
            Options {
                worker,
                wake_registry: Some(engine.clone()),
                park_probe: Some(park_barrier(ready.clone())),
                wake_sink: Some(Arc::new(CommitWake {
                    registry: engine,
                    publisher: Some(receiver.clone()),
                })),
                ..Default::default()
            },
        )
        .await,
    };
    let mut chain = support::worker::chain_ir("wake-latency");
    chain["nodes"][1]["next"] = json!("c");
    chain["nodes"]
        .as_array_mut()
        .expect("nodes")
        .push(json!({"id":"c","type":"activity","activity":"act.c"}));
    let wf = starts.publish("wake-latency", &chain).await;
    let mut consumers = Vec::new();
    for activity in ["act.a", "act.b", "act.c"] {
        let mut client = streams.worker(&format!("worker-{activity}")).await;
        client.register_version(&[activity], "1.4").await;
        consumers.push(consume(client, runs));
    }
    let load = async {
        ready.wait().await;
        let start = Instant::now();
        let starts = &starts;
        let wf = &wf;
        let late = stream::iter(0..runs)
            .map(|index| async move {
                let due = start + Duration::from_secs_f64(10.0 * index as f64 / maximum as f64);
                tokio::time::sleep_until(due.into()).await;
                let lateness = due.elapsed().as_micros();
                starts.start(wf, &json!({})).await;
                (index, lateness)
            })
            .buffer_unordered(32)
            .collect::<Vec<_>>()
            .await;
        (start, late)
    };
    let ((start, mut late), _) = tokio::join!(load, futures_util::future::join_all(consumers));
    let elapsed = start.elapsed();
    late.sort_unstable_by_key(|(index, _)| *index);
    let lateness: Vec<_> = late.into_iter().map(|(_, us)| us).collect();
    sender.shutdown().await;
    receiver.shutdown().await;

    // Count the releases and leases independently. A join alone could hide a
    // missing release or silently count one lease twice.
    let rows: Vec<(String, i64, i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT node, count(*) FILTER (WHERE event_type='step.released'),
                count(*) FILTER (WHERE event_type='step.leased'),
                count(*) FILTER (WHERE event_type='step.completed'),
                (extract(epoch FROM (max(occurred_at) FILTER (WHERE event_type='step.leased') -
                 max(occurred_at) FILTER (WHERE event_type='step.released')))*1000000)::bigint
         FROM run_events WHERE event_type IN ('step.released','step.leased','step.completed')
         GROUP BY run_id,node ORDER BY run_id,node",
    )
    .fetch_all(&db.pool)
    .await
    .expect("journal intervals");
    let succeeded: i64 = sqlx::query_scalar("SELECT count(*) FROM runs WHERE status='SUCCEEDED'")
        .fetch_one(&db.pool)
        .await
        .expect("successful runs");
    assert_eq!(usize::try_from(succeeded).expect("count"), runs);
    let mut first = Vec::new();
    let mut following = Vec::new();
    for (node, released, leased, completed, interval) in rows {
        assert_eq!((released, leased, completed), (1, 1, 1));
        let us = interval.expect("matched events");
        match node.as_str() {
            "a" => first.push(us),
            "b" | "c" => following.push(us),
            _ => panic!("unexpected step"),
        }
    }
    json!({
        "wake": enabled, "input_maximum_runs_per_second": maximum,
        "window_seconds": seconds, "runs": runs, "short_window": seconds < 600,
        "elapsed_us": elapsed.as_micros(),
        "drain_us": elapsed.saturating_sub(Duration::from_secs(seconds as u64)).as_micros(),
        "arrival_lateness_us": lateness,
        "first": distribution(first, runs).expect("one nonnegative interval per first step"),
        "following": distribution(following, 2 * runs).expect("two nonnegative subsequent intervals per run")
    })
}

#[test]
#[ignore = "manual two-instance wake latency measurement on a dedicated runner"]
fn measure_wake_latency() {
    let env = std::env::var;
    let enabled = env("SAGAT_WAKE")
        .expect("set SAGAT_WAKE")
        .parse::<bool>()
        .expect("true or false");
    let maximum = env("SAGAT_PERF_WAKE_MAX_RATE")
        .expect("measured ceiling")
        .parse::<usize>()
        .expect("integer rate");
    let seconds = env("SAGAT_PERF_WAKE_SECONDS")
        .unwrap_or_else(|_| "600".into())
        .parse::<usize>()
        .expect("integer duration");
    assert!((1..=600).contains(&seconds));
    let offered = maximum.checked_mul(seconds).expect("arrival count");
    assert!(offered > 0 && offered.is_multiple_of(10) && offered / 10 <= 5_000_000);
    let path = PathBuf::from(env("SAGAT_PERF_WAKE_JSON").expect("output path"));
    assert!(path.is_absolute() && !path.exists());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (metrics, recorder) = sagat_telemetry::Metrics::detached(Duration::from_secs(60));
    let mut sample = metrics::with_local_recorder(&recorder, || {
        runtime.block_on(async {
            support::bounded::within(
                "wake measurement",
                Duration::from_secs(seconds as u64 + 120),
                measure(enabled, maximum, seconds, offered / 10),
            )
            .await
        })
    });
    let page = metrics.render();
    let received = page
        .lines()
        .find_map(|line| line.strip_prefix("worker_wake_messages_total{outcome=\"received\"} "))
        .map_or(0, |count| {
            count.parse::<u64>().expect("remote wake counter")
        });
    assert_eq!(
        received > 0,
        enabled,
        "remote wake evidence disagrees with the switch"
    );
    sample["remote_received"] = json!(received);
    let revision = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("revision");
    assert!(revision.status.success());
    sample["commit"] = json!(
        String::from_utf8(revision.stdout)
            .expect("commit id")
            .trim()
    );
    serde_json::to_writer(
        std::fs::File::create_new(path).expect("fresh output"),
        &sample,
    )
    .expect("write measurement");
}
