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
const ENGINES: (&str, &str) = ("kinds", "ARRAY['EXECUTION_ENGINE']");
const WITHDRAWN: (&str, &str) = ("event_type", "'step.lease_withdrawn'");
const FAILED: (&str, &str) = ("state", "'FAILED'");
const NO_RUN: (&str, &str) = ("new_run_id", "NULL");
const NOT_ACKNOWLEDGED: (&str, &str) = ("detail", r#"'{"cause":"NOT_ACKNOWLEDGED"}'"#);

const CASES: &[Case] = &[
    (
        20_261_221_000_000,
        "collection_iterations",
        &[("entry_dispatch", "'SCHEDULER'")],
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
        &[("destination_kind", "'REDIS'")],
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
    (20_270_105_000_000, "operation_update_receipts", &[]),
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
    (20_270_113_000_000, "serving_instances", &[]),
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

/// The columns that make a row of a table valid, where the value by type (`by_type`) does not. A column that the
/// table does not have yet at some version is left out there.
pub const VALID: &[(&str, &[(&str, &str)])] = &[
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
            ("arguments_digest", "decode(repeat('00', 32), 'hex')"),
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
    ("serving_instances", &[("kind", "'EXECUTION_ENGINE'")]),
    ("step_log_lines", &[("level", "'info'"), ("kind", "'line'")]),
    (
        "webhook_subscriptions",
        &[
            ("name", "'callback'"),
            ("kinds", "ARRAY['run.finished']"),
            ("timeout_ms", "1000"),
        ],
    ),
];

/// What a down drops although its guard does not name it, and why that loses nothing an older binary or a person needs.
pub const LOST: &[(i64, &str, &str)] = &[
    (
        20_261_230_000_200,
        "runs.schedule_revision",
        "set only with schedule_id, which the guard names",
    ),
    (
        20_261_230_000_200,
        "runs.schedule_action_kind",
        "set only with schedule_id, which the guard names",
    ),
    (
        20_261_230_000_200,
        "runs.schedule_nominal_at",
        "set only with schedule_id, which the guard names",
    ),
    (
        20_261_230_001_000,
        "schedules.recovery_acts",
        "set only with recovery_until, which the guard names",
    ),
    (
        20_261_230_002_000,
        "schedules.actions_purged_at",
        "when the purge last visited a schedule; the next purge visits it again",
    ),
    (
        20_270_113_000_000,
        "platform_requirement_epoch",
        "a counter of changes to the requirements, and the guard refuses while one or its history exists",
    ),
    (
        20_270_114_000_000,
        "schedule_trigger_handover.changed_db_role",
        "set only when handed over, which the guard names",
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_floor",
        "a setting that migrate writes again",
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_attempts",
        "the progress of a handover that did not happen; the job starts again",
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_retirement",
        "recorded only after the handover, which the guard names",
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_tenants",
        "recorded only by the handover, which the guard names",
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover_census",
        "recorded only by the handover, which the guard names",
    ),
    (
        20_270_117_000_000,
        "schedules.reconciled_at",
        "when a schedule was last compared with its trigger; the next pass compares it again",
    ),
    (
        20_270_117_000_000,
        "schedule_trigger_handover.changed_epoch",
        "set only when handed over, which the guard names",
    ),
    (
        20_270_210_000_000,
        "step_log_streams",
        "the heading of step_log_lines, which the guard names; alone it holds no line",
    ),
    (
        20_270_210_000_000,
        "step_log_quota_leases",
        "bytes reserved for lines being written; nothing writes during a rollback",
    ),
    (
        20_270_210_000_000,
        "tenant_retained_usage.step_log_leased_bytes",
        "the sum of those reservations",
    ),
    (
        20_270_210_000_000,
        "quota_transaction_deltas.step_log_delta",
        "applied and emptied inside one transaction",
    ),
    (
        20_270_210_000_000,
        "quota_accounting_control.step_log_enforcement_enabled",
        "a setting of the accounting that goes with the tables",
    ),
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

/// The tables and the `table.column`s a down drops.
pub fn dropped(down: &str) -> BTreeSet<String> {
    let table = Regex::new(r"(?i)\bDROP TABLE\s+(?:IF EXISTS\s+)?([^;]+);").expect("regex");
    let altered =
        Regex::new(r"(?is)\bALTER TABLE\s+(?:ONLY\s+)?([\w.]+)\s+([^;]*);").expect("regex");
    let column = Regex::new(r"(?i)\bDROP COLUMN\s+(?:IF EXISTS\s+)?(\w+)").expect("regex");
    let plain = |name: &str| name.trim().trim_start_matches("public.").to_owned();
    let tables = table.captures_iter(down).flat_map(|found| {
        found[1]
            .split(',')
            .map(|name| plain(name.split_whitespace().next().unwrap_or_default()))
            .collect::<Vec<_>>()
    });
    let columns = altered.captures_iter(down).flat_map(|found| {
        column
            .captures_iter(&found[2])
            .map(|dropped| format!("{}.{}", plain(&found[1]), &dropped[1]))
            .collect::<Vec<_>>()
    });
    tables.chain(columns).collect()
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
