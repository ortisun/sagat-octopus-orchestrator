use super::support::api::Options;
use super::support::worker::{platform_with, single_ir};
use sagat_application::worker::WorkerSettings;
use sagat_application::worker::wake::{CommitWake, WakeRegistry};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::timeout;

#[tokio::test]
async fn a_lost_wake_is_bounded_by_idle_retry() {
    idle_fallback(true).await;
}

#[tokio::test]
async fn the_claim_suite_passes_with_the_wake_off() {
    assert!(!WorkerSettings::default().wake);
    idle_fallback(false).await;
}

async fn idle_fallback(wake: bool) {
    let reached = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let (arrived, resume) = (reached.clone(), release.clone());
    let idle_retry = Duration::from_millis(150);
    let p = platform_with(Options {
        worker: WorkerSettings {
            wake,
            idle_retry,
            ..WorkerSettings::default()
        },
        // Another process commits the start, with no transport between the two.
        wake_sink: Some(Arc::new(CommitWake {
            registry: Arc::new(WakeRegistry::default()),
            publisher: None,
        })),
        park_probe: Some(Arc::new(move |_| {
            let (arrived, resume) = (arrived.clone(), resume.clone());
            Box::pin(async move {
                arrived.notify_one();
                timeout(Duration::from_secs(4), resume.notified())
                    .await
                    .expect("release park");
            })
        })),
        ..Options::default()
    })
    .await;
    let wf = p.publish("lost-wake", &single_ir("lost-wake", None)).await;
    let mut w = p.worker("worker").await;
    w.register_version(&["act.a"], "1.4").await;
    let mut stream = w
        .client
        .stream_tasks(w.req(w.poll_message(1)))
        .await
        .expect("stream")
        .into_inner();
    timeout(Duration::from_secs(2), reached.notified())
        .await
        .expect("empty claim");
    let run = p.start(&wf, &json!({})).await;
    let start = std::time::Instant::now();
    release.notify_one();
    let frame = timeout(Duration::from_secs(1), stream.message())
        .await
        .expect("idle retry")
        .expect("read")
        .expect("lease");
    assert!(start.elapsed() >= idle_retry);
    assert_eq!(frame.tasks[0].run_id, run);
}
