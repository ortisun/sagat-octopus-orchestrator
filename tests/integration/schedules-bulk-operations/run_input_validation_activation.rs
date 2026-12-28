//! `control-plane capability-activate run-input-validation-v1` (design 043, step 6 of its upgrade; Architecture decision
//! 0082 decision 2) against the real registry. The requirement covers control planes and execution engines, is recorded
//! only while every live one lists the capability (that is, runs in `enforce`) and at least one of each kind is live, and
//! never with nothing live: the requirement exists to keep a process in `report` from answering differently, so it
//! proves nothing when no process was counted.
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use sagat_application::instances::{Capability, InstanceKind};
use sagat_control_plane::RunError;
use sagat_control_plane::capability_activation::{
    ActivationArgs, ActivationOutcome, activatable, capability_activate,
};
use sagat_control_plane::config::DatabaseConfig;

use crate::support::instances::{Registry, registry};

const CAPABILITY: &str = "run-input-validation-v1";

fn database(url: String) -> DatabaseConfig {
    DatabaseConfig {
        url,
        max_connections: 2,
        statement_timeout: Duration::from_secs(5),
    }
}

fn args(expect_live: Option<u32>, dry_run: bool) -> ActivationArgs {
    ActivationArgs {
        capability: CAPABILITY.to_owned(),
        operator: (!dry_run).then(|| "ana".to_owned()),
        expect_live,
        dry_run,
    }
}

async fn activate(r: &Registry, a: &ActivationArgs) -> Result<ActivationOutcome, RunError> {
    capability_activate(&database(r.db.url.clone()), a).await
}

async fn recorded(r: &Registry) -> Option<Vec<String>> {
    sqlx::query_scalar("SELECT kinds FROM platform_requirements WHERE capability = $1")
        .bind(CAPABILITY)
        .fetch_optional(&r.db.pool)
        .await
        .expect("requirements")
}

fn declined(result: Result<ActivationOutcome, RunError>) -> String {
    match result {
        Err(RunError::Declined(message)) => message,
        other => panic!("expected a refusal in words, got {other:?}"),
    }
}

#[tokio::test]
async fn it_records_the_requirement_of_both_kinds_once_every_live_process_runs_in_enforce() {
    let r = registry().await;
    r.serving(
        InstanceKind::ControlPlane,
        &[Capability::RunInputValidationV1],
    )
    .await;
    r.serving(
        InstanceKind::ExecutionEngine,
        &[Capability::RunInputValidationV1],
    )
    .await;
    let entry = activatable(CAPABILITY).expect("an entry");
    assert_eq!(
        activate(&r, &args(Some(2), true)).await.expect("dry run"),
        ActivationOutcome::WouldActivate { entry, live: 2 }
    );
    assert_eq!(recorded(&r).await, None, "a dry run records nothing");
    let epoch = r.epoch_now().await;
    match activate(&r, &args(Some(2), false)).await.expect("activate") {
        ActivationOutcome::Activated {
            live, epoch: now, ..
        } => {
            assert_eq!(live, 2);
            assert_eq!(now, epoch + 1, "the epoch moves once");
        }
        other => panic!("{other:?}"),
    }
    let mut kinds = recorded(&r).await.expect("recorded");
    kinds.sort();
    assert_eq!(kinds, ["CONTROL_PLANE", "EXECUTION_ENGINE"]);
    assert_eq!(
        activate(&r, &args(Some(2), false)).await.expect("again"),
        ActivationOutcome::AlreadyActive { entry }
    );
    assert_eq!(r.history().await, 1, "the history has one activation");
}

#[tokio::test]
async fn it_refuses_while_a_live_process_runs_in_report_and_names_it() {
    let r = registry().await;
    r.serving(
        InstanceKind::ControlPlane,
        &[Capability::RunInputValidationV1],
    )
    .await;
    // an engine in `report` lists everything but `run-input-validation-v1`
    let in_report = r
        .serving(InstanceKind::ExecutionEngine, &[Capability::SchedulesV1])
        .await;
    let message = declined(activate(&r, &args(Some(2), false)).await);
    assert!(
        message.contains("1 live process(es) do not list run-input-validation-v1"),
        "{message}"
    );
    assert!(message.contains(&in_report.to_string()), "{message}");
    assert_eq!(recorded(&r).await, None);
}

#[tokio::test]
async fn it_refuses_a_kind_with_no_live_process_and_a_fleet_with_none() {
    let r = registry().await;
    let message = declined(activate(&r, &args(Some(0), false)).await);
    assert!(message.contains("no process of the kinds"), "{message}");
    // the control planes check the requests: engines alone prove nothing about them
    r.serving(
        InstanceKind::ExecutionEngine,
        &[Capability::RunInputValidationV1],
    )
    .await;
    let message = declined(activate(&r, &args(Some(1), false)).await);
    assert!(message.contains("CONTROL_PLANE"), "{message}");
    assert_eq!(recorded(&r).await, None);
}
