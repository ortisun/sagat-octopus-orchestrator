//! The one exception to the rule that an unknown external outcome is never repeated blindly
//! (feature 035, Requirement 035-018, Requirement 035-019, Requirement 035-045, Decision 035-069).
//!
//! An Iceberg write may be attempted again because every attempt first reconciles the stable effect
//! key in the table history. Ordinary activities and managed SQL have no such proof here and remain
//! blocked.
#![allow(clippy::expect_used)]

mod common;

use common::{Harness, activity, build, expr, id};
use sagat_domain::{
    database::{
        ColumnMapping, ConnectionRef, DatabaseLimits, DatabaseOperation, IcebergWrite,
        IcebergWriteParts, LakeLimits, OperationKind, RecordSource, TableIdentifier, WriteIntent,
    },
    execution::{ExecutionError, RunStatus, StepStatus},
    identity::Slug,
    workflow::Node,
};

fn connection(name: &str) -> ConnectionRef {
    ConnectionRef::new(Slug::parse(name).expect("name"), None).expect("connection")
}

fn iceberg() -> Node {
    Node::iceberg(
        id("save"),
        IcebergWrite::new(IcebergWriteParts {
            connection: connection("lake-main"),
            table: TableIdentifier::new(vec!["sales".to_owned()], "orders").expect("table"),
            reference: "main".to_owned(),
            intent: WriteIntent::Append,
            records: RecordSource::Inline(expr("input.rows")),
            mapping: vec![ColumnMapping::new("/id", "id").expect("mapping")],
            ignore_unknown_fields: false,
            limits: LakeLimits::default(),
            revert: false,
        })
        .expect("write"),
    )
}

fn sql() -> Node {
    Node::database(
        id("save"),
        DatabaseOperation::new(
            connection("orders-db"),
            OperationKind::Execute,
            "INSERT INTO orders(id) VALUES (:id)",
            Vec::new(),
            DatabaseLimits::default(),
        )
        .expect("operation"),
    )
}

fn unknown(node: Node) -> Harness {
    let mut run = Harness::start(build("save", vec![node]));
    let first = run.lease("save");
    run.fail_with("save", first, "OUTCOME_UNKNOWN", false)
        .expect("unknown outcome");
    assert_eq!(run.status("save"), StepStatus::Waiting);
    assert_eq!(run.state.status(), RunStatus::ManualReview);
    run
}

#[test]
fn an_iceberg_write_under_review_may_be_retried_for_effect_key_reconciliation() {
    let mut run = unknown(iceberg());

    run.operator_retry("save")
        .expect("the next attempt reconciles before it writes");

    assert_eq!(run.status("save"), StepStatus::Ready);
    let second = run.lease("save");
    assert_eq!(second.attempt, 2);
    run.assert_replays();
}

#[test]
fn ordinary_and_sql_unknown_outcomes_remain_blocked() {
    for (kind, mut run) in [
        ("ordinary", unknown(activity("save"))),
        ("sql", unknown(sql())),
    ] {
        let before = run.state.clone();
        assert!(
            matches!(
                run.operator_retry("save"),
                Err(ExecutionError::OutcomeUnresolved(_))
            ),
            "{kind} has no Iceberg effect-key reconciliation"
        );
        assert_eq!(run.state, before, "a refused {kind} retry changes no state");
    }
}
