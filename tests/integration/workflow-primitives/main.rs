//! Workflow-primitive integration tests against real PostgreSQL. The shared support starts PostgreSQL or
//! fails when infrastructure is unavailable; scenario modules use deterministic barriers at commit
//! boundaries rather than timing sleeps.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "../../support/mod.rs"]
mod support;

/// A rollback test for an older schema needs the start receipts that schema understood.
/// Only this fixture's unscoped start rows are converted. Keep the address, key, hash and run.
async fn legacy_starts(db: &support::TestDb) {
    let changed = sqlx::query(
        "UPDATE command_dedupe SET receipt_actor = NULL \
         WHERE scope ~ '^run[.]start:[0-9a-f-]{36}$' AND receipt_actor IS NOT NULL",
    )
    .execute(&db.pool)
    .await
    .expect("model a start before caller receipts");
    assert!(
        changed.rows_affected() > 0,
        "expected a start in the fixture"
    );
}

mod wake;

mod api_reopen;
mod approval_combinations;
mod approval_progress;
mod approval_scheduler;
mod approval_telemetry;
mod approvals_http;
mod bounded_capabilities;
mod bounded_fences;
mod bounded_report_provider;
mod bounded_reports;
mod bounded_worker;
mod byte_ceilings;
mod capacity_finish;
mod chain_handoff;
mod chain_progress;
mod chain_storage;
mod chain_wait;
mod chains;
mod chains_http;
mod collection_10k;
mod collection_budgets;
mod collection_control_admission;
mod collection_control_entry;
mod collection_control_transactions;
mod collection_controls;
mod collection_data_limit_native;
mod collection_data_limit_readers;
mod collection_data_limit_schema;
mod collection_empty_quota;
mod collection_end_result;
mod collection_events;
mod collection_finish_atomic;
mod collection_operators;
mod collection_operators_measure;
mod collection_operators_old_reader;
mod collection_operators_races;
mod collection_operators_review;
mod collection_operators_switch;
mod collection_operators_unchanged;
mod collection_pipeline;
mod collection_recovery;
mod collection_restore;
mod collection_sources;
mod collection_timer_transactions;
mod collection_timers;
mod collections_http;
mod compatibility;
mod hint_contract;
mod identity_storage;
mod iteration_policy_zero;
mod journal_identity;
mod leaf_certification;
mod leaf_certification_native;
mod legacy_collection_inflight_applied_v1;
mod legacy_collection_inflight_report_v1;
mod legacy_collection_output_view;
mod limits;
mod loop_progress;
mod loops_http;
mod observability;
mod operations;
mod operations_http;
mod primitive_transactions;
mod projection;
mod public_refusal_commit_loss;
mod publication_rejections;
mod refusal_secret_versions;
mod release_upgrade;
#[cfg(unix)]
mod release_upgrade_callback_cutover;
#[cfg(unix)]
mod release_upgrade_cron_trigger;
#[cfg(unix)]
mod release_upgrade_cutover;
#[cfg(unix)]
mod release_upgrade_inflight;
mod run_input;
mod scope_compensation_http;
mod scope_frontier;
mod scoped_blob_completion;
mod scoped_node_kind;
mod scoped_worker;
mod security;
mod switch_storage;

mod scoped_event_dispatch_identity;

mod scoped_event_storage;
