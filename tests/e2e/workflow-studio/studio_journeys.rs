//! The Studio in a real browser against a real platform (SC-007-001, SC-007-002): this starts what
//! the journeys need and runs Playwright (`frontend/e2e`) against it. The platform is the one the
//! SDK conformance suite starts: PostgreSQL, the REST API with the Studio served under `/studio/`
//! (same origin, strict policy), and the execution engine with its worker API and its loops. The
//! journeys sign in with tokens like a user, and run workers of their own with the TypeScript SDK.
//!
//! ```text
//! cargo test -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
//! SAGAT_STUDIO_GREP="US03" …                         # a journey
//! SAGAT_STUDIO_REBUILD=0 …                           # use the build in frontend/apps/studio/dist
//! ```
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use sagat_api_http::studio::StudioConfig;
use sagat_domain::identity::Role;
use tokio::process::Command;

use crate::support::api::Options;
use crate::support::scripts::lab_with;
use crate::support::worker::{HUMAN, NAMESPACE, RunningEngine, TENANT, engine_env, platform_with};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Drop every notification and count reservations in the pinned-version journey.
#[derive(Default)]
struct LostReservations(AtomicUsize);

impl sagat_application::worker::wake::WakeSink for LostReservations {
    fn ready(&self, key: &sagat_application::worker::wake::WakeKey, count: usize) {
        if key.activity == "order.reserve" {
            self.0.fetch_add(count, Ordering::SeqCst);
        }
    }
}

async fn run(program: &str, args: &[&str], dir: &Path, env: &[(&str, &str)]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .current_dir(dir)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .status()
        .await
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} {args:?} in {} exited with {status}",
            dir.display()
        ))
    }
}

/// The build the Studio is served from, made unless `SAGAT_STUDIO_REBUILD=0`.
async fn build_studio() -> PathBuf {
    let frontend = repo().join("frontend");
    if std::env::var("SAGAT_STUDIO_REBUILD").as_deref() != Ok("0") {
        if !frontend.join("node_modules").exists() {
            run(
                "npm",
                &["ci", "--ignore-scripts", "--no-audit", "--no-fund"],
                &frontend,
                &[],
            )
            .await
            .expect("installing the frontend's dependencies");
        }
        run(
            "npm",
            &["run", "build", "--workspace", "@sagat/studio"],
            &frontend,
            &[],
        )
        .await
        .expect("building the Studio");
    }
    let dist = frontend.join("apps/studio/dist");
    assert!(
        dist.join("index.html").exists(),
        "no build at {}",
        dist.display()
    );
    dist
}

fn token(platform: &crate::support::worker::Platform, subject: &str, tenant: &str) -> String {
    let exp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
        + 3500;
    platform
        .api
        .idp
        .token(subject, tenant)
        .claim("exp", serde_json::json!(exp))
        .build()
}

#[tokio::test]
#[ignore = "needs Node, the frontend's dependencies and Playwright's Chromium: the studio job of CI runs it with --ignored"]
async fn the_studio_journeys_pass_in_a_real_browser() {
    let dist = build_studio().await;
    let cross_sdk = std::env::var("SAGAT_STUDIO_CROSS_SDK").as_deref() == Ok("1");
    let dropped = Arc::new(LostReservations::default());
    // The TypeScript SDK the journeys' workers use (built by the conformance suite's own script).
    run(
        "bash",
        &[repo()
            .join("sdks/typescript/conformance/prepare.sh")
            .to_str()
            .expect("path")],
        &repo().join("sdks/typescript"),
        &[],
    )
    .await
    .expect("building the TypeScript SDK");

    // The platform of the script suites: the API, the engine's database and a sandbox runner (real
    // containers), because US02 builds and tests a script from the browser.
    let options = Options {
        worker: sagat_application::worker::WorkerSettings {
            wake: cross_sdk,
            ..Default::default()
        },
        wake_sink: if cross_sdk {
            Some(dropped.clone())
        } else {
            None
        },
        studio: Some(StudioConfig {
            dir: dist,
            oidc: None,
            trace_url: None,
            limits: sagat_api_http::studio::StudioLimits::default(),
        }),
        ..Options::default()
    };
    // An explicit partial run for machines without a working container engine. Never substitute a
    // fake sandbox: US02 is excluded below, and the default/CI path still requires real containers.
    let without_sandbox = std::env::var("SAGAT_STUDIO_NO_SANDBOX").as_deref() == Ok("1");
    assert!(
        !(cross_sdk && without_sandbox),
        "the two-SDK journey requires the sandbox"
    );
    // The runner works in the background, the way the production one does (the suites step it).
    let (platform, pump) = if without_sandbox {
        eprintln!("PARTIAL STUDIO RUN: no sandbox runner; US02 is excluded, not proven");
        (platform_with(options).await, None)
    } else {
        let lab = lab_with(options).await;
        let runner = std::sync::Arc::clone(&lab.runner);
        // US02 runs published workflows as well as building and trying scripts.
        let (stop, stopping) = tokio::sync::oneshot::channel::<()>();
        let pump = tokio::spawn(runner.serve(async move {
            let _ = stopping.await;
        }));
        (lab.p, Some((stop, pump)))
    };
    let platform = &platform;
    for (subject, role) in [
        ("olivia", Role::Operator),
        ("vera", Role::Viewer),
        ("dev", Role::Developer),
        ("studio-worker", Role::Worker),
    ] {
        platform.grant(platform.tenant, subject, role).await;
    }
    platform.bind_everything("studio-worker").await;
    let ring = format!("k1:{}", platform.api.key_k1);
    let engine = RunningEngine::start(engine_env(
        &platform.api.db,
        &platform.api.idp,
        &[
            ("SAGAT_SECRETS_KEYS", ring.as_str()),
            ("SAGAT_WAKE", if cross_sdk { "true" } else { "false" }),
            ("SAGAT_EVENT_POLL_MS", "50"),
            ("SAGAT_DELIVERY_POLL_MS", "50"),
            // Feature 018: the schedule pass (which fires schedules and runs backfills), the batch pass and the pass
            // that completes a reset waiting for its source run are loops of the engine and are off until a replica
            // is told to run them. The journeys of the schedule, batch and reset screens (`schedules.spec.ts`,
            // `batch-operations.spec.ts`, `reset-run.spec.ts`) watch a backfill progress, a job progress and a
            // pending entry complete, so all three run here, polling fast. The control plane of this platform has
            // the reset cancellation on already (`Options::reset_cancel_source`, `tests/support/api.rs`).
            ("SAGAT_SCHEDULES_ENABLED", "true"),
            ("SAGAT_SCHEDULES_POLL_MS", "100"),
            ("SAGAT_BATCHES_ENABLED", "true"),
            ("SAGAT_BATCHES_POLL_MS", "100"),
            ("SAGAT_RESET_CANCEL_SOURCE_ENABLED", "true"),
            ("SAGAT_RESET_CANCEL_SOURCE_POLL_MS", "100"),
        ],
    ))
    .await;

    let tokens = [
        ("STUDIO_TOKEN_ADMIN", token(platform, HUMAN, TENANT)),
        ("STUDIO_TOKEN_DEVELOPER", token(platform, "dev", TENANT)),
        ("STUDIO_TOKEN_OPERATOR", token(platform, "olivia", TENANT)),
        ("STUDIO_TOKEN_VIEWER", token(platform, "vera", TENANT)),
        (
            "STUDIO_TOKEN_WORKER",
            token(platform, "studio-worker", TENANT),
        ),
        ("STUDIO_TOKEN_FOREIGN", token(platform, "bob", "globex")),
    ];
    let origin = platform.api.origin().to_owned();
    let mut env: Vec<(String, String)> = tokens
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    env.push(("STUDIO_ORIGIN".into(), origin));
    env.push(("STUDIO_GRPC_URL".into(), engine.grpc_url.clone()));
    env.push(("STUDIO_NAMESPACE".into(), NAMESPACE.into()));
    env.push(("STUDIO_NAMESPACE_ID".into(), platform.namespace_id().await));

    let mut args = vec!["playwright".to_owned(), "test".to_owned()];
    if without_sandbox {
        args.extend(["--grep-invert".to_owned(), "US02".to_owned()]);
    }
    if let Ok(grep) = std::env::var("SAGAT_STUDIO_GREP") {
        args.push("--grep".into());
        args.push(grep);
    }
    let child = Command::new("npx")
        .args(&args)
        .current_dir(repo().join("frontend/e2e"))
        .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("npx playwright");
    // A guard against a hang, not a budget: the journeys of the schedule, batch, reset and business-identifier screens declare 240 s each
    // (14 of them, 56 minutes if every one used all of it) on top of the older specs, which take about three minutes together when
    // they pass; 90 minutes is longer than all of that. The `studio` job of CI ends at 60 minutes whatever this says (`timeout-minutes`).
    let finished = tokio::time::timeout(Duration::from_secs(90 * 60), async move {
        child.wait_with_output().await
    })
    .await
    .expect("the journeys finish within 90 minutes")
    .expect("playwright ran");
    if let Some((stop, pump)) = pump {
        let _ = stop.send(());
        tokio::time::timeout(Duration::from_secs(30), pump)
            .await
            .expect("the sandbox runner drains")
            .expect("the sandbox runner stays healthy");
    }
    assert!(
        finished.status.success(),
        "the journeys failed ({}): see the Playwright output above and frontend/e2e/test-results",
        finished.status
    );
    if cross_sdk {
        assert_eq!(
            dropped.0.load(Ordering::SeqCst),
            2,
            "one lost notification per order"
        );
    }
}
