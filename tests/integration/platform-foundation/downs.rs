//! The down migrations added after 0.2.0: what their guards protect and what they may drop. Add a new migration here.
//!
//! Two tests read this file. `crates/infra-postgres/tests/down_migrations.rs` needs no database and runs on every pull
//! request that changes the migrations: it fails until a new one is here. `downs_with_data.rs`, beside this file, runs
//! every down with the rows of `cases`; a change of this file makes CI run it.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use sagat_infra_postgres::MIGRATOR;

/// The newest migration of 0.2.0. The downs of released migrations are immutable and have tests of their own.
const NEWEST_OF_0_2_0: i64 = 20_261_220_000_000;

/// One row that one condition of a guard protects: the table and the columns that matter, as SQL expressions. The other
/// columns without a default are filled by their type.
type Case = (i64, &'static str, &'static [(&'static str, &'static str)]);

const ONE_ID: &str = "'018f0000-0000-7000-8000-000000000001'";
const VALIDATION: &str = "'run-input-validation-v1'";
const WITHDRAWAL: &str = "'lease-withdrawal-v1'";
const WITHDRAWAL_V2: &str = "'lease-withdrawal-v2'";
const CALLER_RECEIPTS: &str = "'caller-scoped-receipts-v1'";
const ENGINES: (&str, &str) = ("kinds", "ARRAY['EXECUTION_ENGINE']");
const WITHDRAWN: (&str, &str) = ("event_type", "'step.lease_withdrawn'");
const FAILED: (&str, &str) = ("state", "'FAILED'");
const NO_RUN: (&str, &str) = ("new_run_id", "NULL");
const NOT_ACKNOWLEDGED: (&str, &str) = ("detail", r#"'{"cause":"NOT_ACKNOWLEDGED"}'"#);

const CASES: &[Case] = &[
    (
        20_261_221_000_000,
        "collection_iterations",
        &[
            ("entry_dispatch", "'SCHEDULER'"),
            ("activity", "NULL"),
            ("outbox_id", "NULL"),
        ],
    ),
    (
        20_261_221_000_000,
        "run_events",
        &[
            ("event_type", "'collection.iteration_admitted'"),
            ("detail", r#"'{"entry_dispatch":"SCHEDULER"}'"#),
        ],
    ),
    (
        20_261_222_000_000,
        "tenant_collection_policies",
        &[("max_active_iterations", "0")],
    ),
    (
        20_261_224_000_000,
        "webhook_subscriptions",
        &[
            ("destination_kind", "'REDIS'"),
            ("url", "NULL"),
            ("secret_name", "NULL"),
        ],
    ),
    (20_261_226_000_000, "capacity_group_transfer_receipts", &[]),
    (20_261_230_000_000, "schedules", &[]),
    (20_261_230_000_000, "schedule_revisions", &[]),
    (20_261_230_000_000, "schedule_actions", &[]),
    (20_261_230_000_000, "schedule_backfills", &[]),
    (20_261_230_000_000, "schedule_obligations", &[]),
    (20_261_230_000_000, "schedule_trigger_handover", &[]),
    (
        20_261_230_000_200,
        "runs",
        &[
            ("schedule_id", "gen_random_uuid()"),
            ("schedule_revision", "1"),
            ("schedule_action_kind", "'SCHEDULED'"),
            ("schedule_nominal_at", "now()"),
        ],
    ),
    (
        20_261_230_001_000,
        "schedules",
        &[("recovery_until", "now()"), ("recovery_acts", "0")],
    ),
    (20_270_102_000_000, "batch_jobs", &[]),
    (20_270_102_000_000, "batch_items", &[]),
    (20_270_103_000_000, "business_ids", &[]),
    (20_270_103_000_000, "runs", &[("business_id", "'order-1'")]),
    (
        20_270_104_000_000,
        "runs",
        &[("start_delayed_until", "now()")],
    ),
    (
        20_270_104_000_000,
        "run_events",
        &[("event_type", "'run.start_delayed'")],
    ),
    (
        20_270_104_000_000,
        "run_events",
        &[("event_type", "'run.start_released'")],
    ),
    (
        20_270_105_000_000,
        "operation_update_receipts",
        &[("arguments_digest", "decode(repeat('00', 32), 'hex')")],
    ),
    (
        20_270_106_000_000,
        "runs",
        &[("reset_sequence", "1"), ("rerun_of", ONE_ID)],
    ),
    (20_270_107_000_000, "run_resets", &[]),
    (
        20_270_108_000_000,
        "run_resets",
        &[
            ("state", "'PENDING_SOURCE'"),
            ("completed_at", "NULL"),
            ("new_run_id", "NULL"),
        ],
    ),
    (
        20_270_108_000_000,
        "run_resets",
        &[("source_policy", "'CANCEL_SOURCE'")],
    ),
    (
        20_270_108_000_000,
        "run_resets",
        &[("failure_reason", "'AUTHORITY_REVOKED'"), FAILED, NO_RUN],
    ),
    (
        20_270_108_000_000,
        "run_resets",
        &[
            ("failure_reason", "'REEXECUTION_NOT_ACKNOWLEDGED'"),
            FAILED,
            NO_RUN,
        ],
    ),
    (
        20_270_108_000_000,
        "run_resets",
        &[("failure_reason", "'REAPPLY_TOO_MANY'"), FAILED, NO_RUN],
    ),
    (
        20_270_108_000_000,
        "run_resets",
        &[("acknowledged_reexecution", "true")],
    ),
    (
        20_270_109_000_000,
        "worker_bindings",
        &[("profile", "'lake'")],
    ),
    (
        20_270_110_000_000,
        "step_database_credentials",
        &[("secret_role", "'catalog'")],
    ),
    (
        20_270_110_000_000,
        "step_database_credentials",
        &[("secret_role", "'storage'")],
    ),
    (20_270_111_000_000, "step_lease_blobs", &[]),
    (20_270_113_000_000, "platform_requirements", &[]),
    (20_270_113_000_000, "platform_requirement_history", &[]),
    (
        20_270_113_000_000,
        "serving_instances",
        &[("last_seen", "now()")],
    ),
    (20_270_114_000_000, "schedule_trigger_handover", &[]),
    (
        20_270_115_000_000,
        "run_resets",
        &[("failure_reason", "'SOURCE_DID_NOT_END'"), FAILED, NO_RUN],
    ),
    (
        20_270_116_000_000,
        "batch_jobs",
        &[("selection_failures", "1")],
    ),
    (20_270_117_000_000, "schedule_trigger_handover", &[]),
    (
        20_270_118_000_000,
        "schedule_actions",
        &[("outcome", "'INPUT_INVALID'")],
    ),
    (
        20_270_118_000_000,
        "platform_requirements",
        &[("capability", VALIDATION), ENGINES],
    ),
    (
        20_270_118_000_000,
        "platform_requirement_history",
        &[("capability", VALIDATION), ENGINES],
    ),
    (
        20_270_118_000_000,
        "serving_instances",
        &[("capabilities", "ARRAY['run-input-validation-v1']")],
    ),
    (
        20_270_201_000_000,
        "tenant_retained_usage",
        &[("step_log_bytes", "1")],
    ),
    (
        20_270_208_000_000,
        "platform_requirements",
        &[("capability", WITHDRAWAL), ENGINES],
    ),
    (
        20_270_208_000_000,
        "platform_requirement_history",
        &[("capability", WITHDRAWAL), ENGINES],
    ),
    (
        20_270_208_000_000,
        "serving_instances",
        &[("capabilities", "ARRAY['lease-withdrawal-v1']")],
    ),
    (20_270_208_000_000, "run_events", &[WITHDRAWN]),
    (20_270_210_000_000, "step_log_lines", &[]),
    (
        20_270_211_000_100,
        "platform_requirements",
        &[("capability", WITHDRAWAL_V2), ENGINES],
    ),
    (
        20_270_211_000_100,
        "platform_requirement_history",
        &[("capability", WITHDRAWAL_V2), ENGINES],
    ),
    (
        20_270_211_000_100,
        "serving_instances",
        &[("capabilities", "ARRAY['lease-withdrawal-v2']")],
    ),
    (
        20_270_211_000_100,
        "run_events",
        &[WITHDRAWN, NOT_ACKNOWLEDGED],
    ),
    (
        20_270_211_000_150,
        "run_events",
        &[WITHDRAWN, NOT_ACKNOWLEDGED],
    ),
    (
        20_270_219_000_000,
        "security_audit_records",
        &[("action", "'access.denied.cross_tenant'")],
    ),
    (
        20_270_220_000_000,
        "script_test_runs",
        &[("draft_revision", "1")],
    ),
    (
        20_270_222_000_000,
        "inbox_events",
        &[("publisher", "'alice'")],
    ),
    (
        20_270_223_000_000,
        "command_dedupe",
        &[("receipt_actor", "'alice'")],
    ),
    (
        20_270_223_000_000,
        "operation_update_receipts",
        &[("address_scope", "'RUN_CALLER:x'")],
    ),
    (
        20_270_223_000_000,
        "operation_update_receipts",
        &[("address_scope", "'CHAIN_CALLER:x'")],
    ),
    (
        20_270_223_000_000,
        "platform_requirements",
        &[("capability", CALLER_RECEIPTS), ENGINES],
    ),
    (
        20_270_223_000_000,
        "platform_requirement_history",
        &[("capability", CALLER_RECEIPTS), ENGINES],
    ),
    (
        20_270_223_000_000,
        "serving_instances",
        &[("capabilities", "ARRAY['caller-scoped-receipts-v1']")],
    ),
];

/// The quota resources a down takes away. Each is a case in the limits and in the ceilings.
const RESOURCES: &[(i64, &[&str])] = &[
    (20_261_230_000_100, &["schedules", "schedule_backfills"]),
    (20_270_102_000_000, &["batch_jobs", "tenant_batch_jobs"]),
    (20_270_108_000_000, &["pending_resets"]),
    (
        20_270_201_000_000,
        &[
            "tenant_step_log_bytes",
            "step_log_attempt_records",
            "step_log_attempt_bytes",
            "step_log_retention_days",
        ],
    ),
];

/// The columns of an ordinary row of a table, where the value by type (`by_type`) is not one: the older schema accepts
/// it, so no down may refuse it unless its guard protects the whole table. A column that the table does not have yet at
/// some version is left out there.
pub const VALID: &[(&str, &[(&str, &str)])] = &[
    ("command_dedupe", &[("idempotency_key", "'example-key'")]),
    (
        "operation_update_receipts",
        &[
            ("address_scope", "'RUN'"),
            ("target_id", ONE_ID),
            ("resolved_run_id", ONE_ID),
            ("status", "'REJECTED'"),
            ("rejection_code", "'UPDATE_REJECTED'"),
        ],
    ),
    (
        "inbox_events",
        &[
            ("source", "'api'"),
            ("payload_digest", "decode(repeat('00', 32), 'hex')"),
        ],
    ),
    (
        "batch_jobs",
        &[
            ("action", "'CANCEL'"),
            ("state", "'SELECTING'"),
            ("reason", "'a long reason'"),
        ],
    ),
    (
        "capacity_group_transfer_receipts",
        &[
            ("kind", "'VACATE'"),
            ("resulting_possession", "'VACANT'"),
            ("resulting_revision", "2"),
            ("resulting_epoch", "2"),
        ],
    ),
    (
        "collection_iterations",
        &[
            ("entry_dispatch", "'ACTIVITY'"),
            ("activity", "'work'"),
            ("outbox_id", "gen_random_uuid()"),
            ("lifecycle", "'ADMITTED'"),
            ("slot_held", "true"),
            ("entry_path_nodes", "ARRAY['each']"),
            ("entry_path_indices", "ARRAY[0]"),
        ],
    ),
    (
        "operation_update_receipts",
        &[
            ("address_scope", "'CHAIN'"),
            ("status", "'APPLIED'"),
            ("result_digest", "decode(repeat('00', 32), 'hex')"),
            ("result_schema_digest", "decode(repeat('00', 32), 'hex')"),
            ("result_size_bytes", "1"),
            ("after_state_revision", "2"),
            ("outbox_id", "gen_random_uuid()"),
        ],
    ),
    (
        "platform_requirement_history",
        &[
            ("action", "'ACTIVATED'"),
            ("capability", "'schedules-v1'"),
            ENGINES,
        ],
    ),
    (
        "platform_requirements",
        &[("capability", "'schedules-v1'"), ENGINES],
    ),
    (
        "run_resets",
        &[
            ("reapply", "'NONE'"),
            ("business_id_policy", "'DROP'"),
            ("source_policy", "'REQUIRE_TERMINAL'"),
            ("state", "'CREATED'"),
            ("new_run_id", "gen_random_uuid()"),
            ("completed_at", "now()"),
            ("reason", "'a long reason'"),
        ],
    ),
    (
        "runs",
        &[
            ("id", ONE_ID),
            ("root_run_id", ONE_ID),
            ("status", "'RUNNING'"),
        ],
    ),
    (
        "schedule_actions",
        &[
            ("origin", "'SPEC'"),
            ("kind", "'SCHEDULED'"),
            ("outcome", "'BUFFERED'"),
        ],
    ),
    (
        "schedule_backfills",
        &[
            ("overlap", "'SKIP'"),
            ("state", "'PENDING'"),
            ("range_end", "now() + interval '1 hour'"),
        ],
    ),
    (
        "schedule_obligations",
        &[("kind", "'CANCEL_RUN'"), ("state", "'PENDING'")],
    ),
    (
        "schedule_trigger_handover",
        &[
            ("state", "'HANDED_OVER'"),
            ("changed_by", "'alice'"),
            ("changed_at", "now()"),
            ("changed_db_role", "'owner'"),
            ("changed_mode", "'OPERATOR'"),
            ("changed_epoch", "1"),
        ],
    ),
    ("schedules", &[("origin", "'API'"), ("state", "'ACTIVE'")]),
    (
        "serving_instances",
        &[
            ("kind", "'EXECUTION_ENGINE'"),
            ("last_seen", "now() - interval '1 hour'"),
        ],
    ),
    ("run_events", &[("event_type", "'run.started'")]),
    ("quota_limits", &[("resource", "'active_runs'")]),
    ("quota_ceilings", &[("resource", "'active_runs'")]),
    ("step_log_lines", &[("level", "'info'"), ("kind", "'line'")]),
    (
        "webhook_subscriptions",
        &[
            ("name", "'callback'"),
            ("destination_kind", "'WEBHOOK'"),
            ("url", "'https://callback.invalid'"),
            ("secret_name", "'callback'"),
            ("kinds", "ARRAY['run.finished']"),
            ("timeout_ms", "1000"),
        ],
    ),
];

/// What becomes of data that a down drops or rewrites and that its guard does not protect in every row.
pub enum Fate {
    /// Nothing an older binary or a person needs is lost, for this reason.
    Safe(&'static str),
    /// This is lost. The runbook (docs/runbooks/control-plane.md, "What a rollback loses") names it. The owner accepted
    /// the four of release 0.3.0 (Owner decision 2026-12-19-1); a new one is the owner's to accept.
    Lost(&'static str),
}

use Fate::{Lost, Safe};

/// Compared on 2026-12-16 before and after each migration: its checks differ only by these values.
const ONLY_NEW_VALUES: &str = "the older check refuses only the values this migration added, and the guard names each of them";

/// Each table, `table.column`, or statement with its table (`UPDATE t`) that a guard does not protect in every row.
pub const UNGUARDED: &[(i64, &str, Fate)] = &[
    (
        20_261_221_000_000,
        "collection_iterations.entry_dispatch",
        Safe(
            "the guard names SCHEDULER, and the only other value is the one the older schema means",
        ),
    ),
    (
        20_261_230_000_000,
        "schedule_trigger_handover",
        Safe(
            "the guard refuses once handed over; until then the one row says that nothing happened",
        ),
    ),
    (
        20_261_230_000_200,
        "runs.schedule_revision",
        Safe("a check sets it only with schedule_id, which the guard protects"),
    ),
    (
        20_261_230_000_200,
        "runs.schedule_action_kind",
        Safe("a check sets it only with schedule_id, which the guard protects"),
    ),
    (
        20_261_230_000_200,
        "runs.schedule_nominal_at",
        Safe("a check sets it only with schedule_id, which the guard protects"),
    ),
    (
        20_261_230_001_000,
        "schedules.recovery_acts",
        Safe("a check sets it only with recovery_until, which the guard protects"),
    ),
    (
        20_261_230_002_000,
        "schedules.actions_purged_at",
        Safe("when the purge last visited a schedule; the next purge visits it again"),
    ),
    (
        20_270_108_000_000,
        "run_resets.acknowledged_reexecution",
        Safe("the guard refuses while one is true, and false is what the older schema means"),
    ),
    (
        20_270_113_000_000,
        "platform_requirement_epoch",
        Safe(
            "a counter of changes to the requirements, and the guard refuses while one or its history exists",
        ),
    ),
    (
        20_270_113_000_000,
        "serving_instances",
        Safe("the registration of a process that stopped; a process registers when it starts"),
    ),
    (
        20_270_114_000_000,
        "schedule_trigger_handover.changed_db_role",
        Safe("a check sets it only when handed over, which the guard protects"),
    ),
    (
        20_270_116_000_000,
        "batch_jobs.selection_failures",
        Lost(
            "how many selection rounds failed in a batch job that ended; its state and its reason stay",
        ),
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_floor",
        Lost(
            "the least number of live engines a handover needs, unless the next migrate has SAGAT_HANDOVER_MIN_LIVE",
        ),
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_attempts",
        Safe("the progress of a handover that did not happen; the job starts again"),
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_retirement",
        Safe("recorded only after the handover, which the guard protects"),
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_tenants",
        Safe("recorded only by the handover, which the guard protects"),
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_census",
        Safe("recorded only by the handover, which the guard protects"),
    ),
    (
        20_270_117_000_000,
        "schedules.reconciled_at",
        Safe(
            "when the reconciliation last changed a schedule; only the waiting period of a handover reads it, and that starts again",
        ),
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover.changed_epoch",
        Safe("a check sets it only when handed over, which the guard protects"),
    ),
    (
        20_270_210_000_000,
        "step_log_streams",
        Lost(
            "that the log of an attempt expired, was deleted or had lines dropped, once its lines are gone",
        ),
    ),
    (
        20_270_210_000_000,
        "step_log_quota_leases",
        Safe(
            "the down adds the bytes used to tenant_retained_usage first; the rest is only reserved",
        ),
    ),
    (
        20_270_210_000_000,
        "UPDATE tenant_retained_usage",
        Safe("it adds the bytes used in the leases before they are dropped"),
    ),
    (
        20_270_210_000_000,
        "tenant_retained_usage.step_log_leased_bytes",
        Safe("the sum of the reservations, and nothing is being written during a rollback"),
    ),
    (
        20_270_210_000_000,
        "quota_transaction_deltas.step_log_delta",
        Safe("applied and emptied inside one transaction"),
    ),
    (
        20_270_210_000_000,
        "quota_accounting_control.step_log_enforcement_enabled",
        Lost(
            "that an operator turned the step-log limit off; it is on again after the next migrate",
        ),
    ),
    (
        20_261_221_000_000,
        "ALTER collection_iterations",
        Safe(
            "activity and outbox_id are null only with entry_dispatch SCHEDULER, which the guard refuses",
        ),
    ),
    (
        20_261_222_000_000,
        "ALTER tenant_collection_policies",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_261_224_000_000,
        "ALTER webhook_subscriptions",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_261_230_000_100,
        "ALTER quota_ceilings",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_261_230_000_100,
        "ALTER quota_limits",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_102_000_000,
        "ALTER quota_ceilings",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_102_000_000,
        "ALTER quota_limits",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_108_000_000,
        "ALTER quota_ceilings",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_108_000_000,
        "ALTER quota_limits",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_201_000_000,
        "ALTER quota_ceilings",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_201_000_000,
        "ALTER quota_limits",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_108_000_000,
        "ALTER run_resets",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_115_000_000,
        "ALTER run_resets",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_110_000_000,
        "ALTER step_database_credentials",
        Safe(
            "the key loses secret_role, and the guard refuses any role but primary, so no two rows meet",
        ),
    ),
    (
        20_270_118_000_000,
        "ALTER platform_requirement_history",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_118_000_000,
        "ALTER platform_requirements",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_118_000_000,
        "ALTER serving_instances",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_208_000_000,
        "ALTER platform_requirement_history",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_208_000_000,
        "ALTER platform_requirements",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_208_000_000,
        "ALTER serving_instances",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_211_000_100,
        "ALTER platform_requirement_history",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_211_000_100,
        "ALTER platform_requirements",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_211_000_100,
        "ALTER serving_instances",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_223_000_000,
        "ALTER platform_requirement_history",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_223_000_000,
        "ALTER platform_requirements",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_223_000_000,
        "ALTER serving_instances",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_223_000_000,
        "ALTER operation_update_receipts",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_118_000_000,
        "ALTER schedule_actions",
        Safe(ONLY_NEW_VALUES),
    ),
    (
        20_270_210_000_000,
        "SEQUENCE step_log_quota_refills_ended_seq",
        Safe("a counter that only a metric reads, and the metric accepts that it starts again"),
    ),
    (
        20_270_210_000_000,
        "SEQUENCE step_log_quota_refills_idle_seq",
        Safe("a counter that only a metric reads, and the metric accepts that it starts again"),
    ),
    (
        20_270_210_000_000,
        "SEQUENCE step_log_quota_refills_reclaim_seq",
        Safe("a counter that only a metric reads, and the metric accepts that it starts again"),
    ),
    (
        20_270_210_000_000,
        "SEQUENCE step_log_quota_refills_refill_seq",
        Safe("a counter that only a metric reads, and the metric accepts that it starts again"),
    ),
];

/// The downs that have no guard and nothing to say in `UNGUARDED`: they touch no stored row.
pub const NOTHING_STORED: &[(i64, &str)] = &[
    (20_261_223_000_000, "an index"),
    (20_261_225_000_000, "an index"),
    (20_261_231_000_000, "indexes"),
    (20_270_112_000_000, "a grant"),
    (20_270_118_000_100, "a constraint stays valid"),
    (20_270_119_000_000, "a function"),
    (20_270_201_000_100, "constraints stay valid"),
    (20_270_208_000_100, "constraints stay valid"),
    (20_270_208_000_200, "functions and an index"),
    (20_270_210_000_100, "constraints stay valid"),
    (20_270_211_000_000, "functions"),
    (20_270_211_000_200, "constraints stay valid"),
    (20_270_211_000_300, "a function"),
    (20_270_221_000_000, "a function"),
];

/// The downs after 0.2.0, without comments, by version.
pub fn downs() -> BTreeMap<i64, String> {
    let comment = Regex::new(r"--[^\n]*").expect("regex");
    MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_down_migration() && m.version > NEWEST_OF_0_2_0)
        .map(|m| {
            (
                m.version,
                comment.replace_all(m.sql.as_str(), "").into_owned(),
            )
        })
        .collect()
}

/// The `DO` blocks of a down that can raise. The bodies of the functions it restores are not its guard.
pub fn guard(down: &str) -> String {
    let start = Regex::new(r"\bDO\s+(\$\w*\$)").expect("regex");
    let mut blocks = String::new();
    for found in start.captures_iter(down) {
        let from = found.get(0).expect("match").end();
        let end = down[from..].find(&found[1]).expect("a closed DO block");
        let block = &down[from..from + end];
        if block.contains("RAISE EXCEPTION") {
            blocks.push_str(block);
        }
    }
    blocks
}

/// The query inside every `EXISTS (...)` of a guard.
pub fn conditions(guard: &str) -> Vec<String> {
    let exists = Regex::new(r"\bEXISTS\s*\(").expect("regex");
    exists
        .find_iter(guard)
        .map(|found| {
            let mut depth = 1;
            let body = &guard[found.end()..];
            let end = body
                .char_indices()
                .find(|(_, c)| {
                    depth += match c {
                        '(' => 1,
                        ')' => -1,
                        _ => 0,
                    };
                    depth == 0
                })
                .expect("balanced parentheses")
                .0;
            body[..end].to_owned()
        })
        .collect()
}

/// The table a condition reads, and whether it holds for every row of it.
pub fn reads(condition: &str) -> (String, bool) {
    let from =
        Regex::new(r"(?i)\bFROM\s+(?:public\.)?(\w+)(\s+\w+)?\s*(\bWHERE\b)?").expect("regex");
    let found = from.captures(condition).expect("a condition reads a table");
    (
        found[1].to_owned(),
        !condition.to_uppercase().contains("WHERE"),
    )
}

/// Whether the guard refuses for every row that has something in `what`: the table in any row, or the column in any row
/// where it is not what the older schema means (`IS NOT NULL` or `<>`, with nothing that narrows it).
pub fn protects(conditions: &[String], what: &str) -> bool {
    let narrowed = Regex::new(r"(?i)\bAND\b").expect("regex");
    let (table, column) = what
        .split_once('.')
        .map_or((what, None), |(t, c)| (t, Some(c)));
    conditions.iter().any(|condition| {
        let (read, every_row) = reads(condition);
        read == table
            && (every_row
                || column.is_some_and(|column| {
                    let any =
                        Regex::new(&format!(r"\b{column}\s+(?:IS NOT NULL|<>)")).expect("regex");
                    any.is_match(condition) && !narrowed.is_match(condition)
                }))
    })
}

/// What a down does to stored rows: the tables and the `table.column`s it drops, and the statements that change rows or
/// that fail on rows the older schema does not accept, as the statement and its table. The bodies of the functions it
/// restores do nothing yet.
pub fn touched(down: &str) -> (BTreeSet<String>, BTreeSet<(String, String)>) {
    let opening = Regex::new(r"(?is)\bCREATE\s+(?:OR\s+REPLACE\s+)?FUNCTION\b.*?\bAS\s+(\$\w*\$)")
        .expect("regex");
    let mut text = down.to_owned();
    while let Some(found) = opening.captures(&text) {
        let (from, body) = (
            found.get(0).expect("match").start(),
            found.get(0).expect("match").end(),
        );
        assert!(
            !text[from..body].contains(';'),
            "only a dollar-quoted function body is read: {}",
            &text[from..body]
        );
        let end = text[body..].find(&found[1]).expect("a closed function") + body + found[1].len();
        text.replace_range(from..end, "");
    }
    let plain = |name: &str| name.trim().trim_start_matches("public.").to_owned();
    let table = Regex::new(r"(?i)\bDROP TABLE\s+(?:IF EXISTS\s+)?([^;]+);").expect("regex");
    let altered =
        Regex::new(r"(?is)\bALTER TABLE\s+(?:IF EXISTS\s+)?(?:ONLY\s+)?([\w.]+)\s+([^;]*);")
            .expect("regex");
    let column = Regex::new(r"(?i)\bDROP\s+(?:COLUMN\s+)?(?:IF EXISTS\s+)?(\w+)").expect("regex");
    let strict = Regex::new(r"(?i)\bSET NOT NULL|\bTYPE\b|\bADD\s+(?:CONSTRAINT\s+\w+\s+)?(?:PRIMARY|UNIQUE|CHECK|FOREIGN|EXCLUDE)").expect("regex");
    let writes = Regex::new(
        r"(?i)(?:\A|[;()]|\bTHEN|\bELSE|\bBEGIN|\bLOOP)\s*(DELETE FROM|TRUNCATE(?:\s+TABLE)?|UPDATE|INSERT INTO)\s+(?:ONLY\s+)?([\w.]+(?:\s*,\s*[\w.]+)*)",
    )
    .expect("regex");
    let unique =
        Regex::new(r"(?is)\bCREATE UNIQUE INDEX\b.*?\bON\s+(?:ONLY\s+)?([\w.]+)").expect("regex");

    let sequence = Regex::new(r"(?i)\bDROP SEQUENCE\s+(?:IF EXISTS\s+)?([^;]+);").expect("regex");
    let unread = Regex::new(r"(?i)\bMERGE\s+INTO\s+\S+|\bEXECUTE\s+(?:format|'|\w+\s*(?:;|\|\||USING))|\b(?:PERFORM|CALL)\s+\w+|\bSELECT\s+[\w.]+\s*\(").expect("regex");

    let mut dropped = BTreeSet::new();
    let mut statements = BTreeSet::new();
    for found in table.captures_iter(&text) {
        for name in found[1].split(',') {
            dropped.insert(plain(name.split_whitespace().next().unwrap_or_default()));
        }
    }
    for found in altered.captures_iter(&text) {
        for name in column.captures_iter(&found[2]) {
            let kind = name[1].to_uppercase();
            if !["CONSTRAINT", "NOT", "DEFAULT", "EXPRESSION", "IDENTITY"].contains(&kind.as_str())
            {
                dropped.insert(format!("{}.{}", plain(&found[1]), &name[1]));
            }
        }
        if strict.is_match(&found[2]) {
            statements.insert(("ALTER".to_owned(), plain(&found[1])));
        }
    }
    for found in writes.captures_iter(&text) {
        let verb = found[1]
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_uppercase();
        for name in found[2].split(',') {
            statements.insert((verb.clone(), plain(name)));
        }
    }
    for found in sequence.captures_iter(&text) {
        for name in found[1].split(',') {
            statements.insert(("SEQUENCE".to_owned(), plain(name)));
        }
    }
    // These can change any row, and which ones cannot be read here.
    for found in unread.find_iter(&text) {
        let words: Vec<_> = found.as_str().split_whitespace().collect();
        statements.insert(("CALL".to_owned(), words.join(" ")));
    }
    for found in unique.captures_iter(&text) {
        statements.insert(("UNIQUE".to_owned(), plain(&found[1])));
    }
    (dropped, statements)
}

/// The same for the rows of `CASES` and `RESOURCES` together.
pub type Row = (i64, &'static str, Vec<(&'static str, String)>);

pub fn cases() -> Vec<Row> {
    let rows = CASES.iter().map(|(version, table, columns)| {
        let columns = columns
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned()));
        (*version, *table, columns.collect())
    });
    let quotas = RESOURCES.iter().flat_map(|(version, resources)| {
        ["quota_limits", "quota_ceilings"]
            .into_iter()
            .flat_map(move |table| {
                resources.iter().map(move |resource| {
                    // the smallest value every resource accepts: `step_log_attempt_bytes` begins at 1,024
                    let row = vec![
                        ("resource", format!("'{resource}'")),
                        ("max_value", max_value(resource)),
                    ];
                    (*version, table, row)
                })
            })
    });
    rows.chain(quotas).collect()
}

fn max_value(resource: &str) -> String {
    if resource == "step_log_attempt_bytes" {
        "1024"
    } else {
        "1"
    }
    .to_owned()
}
