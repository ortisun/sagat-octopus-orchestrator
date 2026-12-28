//! PostgreSQL adapter of Sagat Octopus Orchestrator.
//!
//! Owns the schema migrations and implements the storage ports declared in `sagat-application`.
//! PostgreSQL is the source of truth (ADR-0002); every statement that touches tenant data carries a
//! `tenant_id` filter, and the schema additionally rejects cross-tenant references.

use sqlx::migrate::Migrator;

mod api_admission;
mod approval_progress;
mod approval_scheduler;
mod batch;
mod bindings;
mod breaker;
mod business_ids;
mod capacity_acquire;
mod capacity_discovery;
mod capacity_finish;
mod capacity_transfer;
mod capacity_vacate;
mod chain_progress;
mod clock;
mod collection_outputs;
mod connectors;
mod content_usage;
mod database;
mod database_results;
mod declared_operations;
mod definitions;
mod dispatch;
mod egress;
mod event_codec;
mod event_payloads;
mod events;
mod execution;
mod handover_auto;
mod handover_role;
mod identity;
mod instances;
mod leaf_certification;
mod loop_progress;
mod maintenance;
mod managed_secrets;
mod operations;
mod outbound;
mod partitioning;
mod payload_disclosure;
mod payload_inspection;
mod pool;
mod primitives;
mod privilege;
mod quotas;
/// Design 041's spike T041-35 only (`perf-spike`): runs the step-log carry inside a report transaction.
#[cfg(feature = "perf-spike")]
pub mod report_hook;
mod reveal_grants;
mod schedules;
mod scope_compensation;
mod scope_frontier;
mod scoped_leaf_finish;
mod scripts;
mod secrets;
mod security_audit;
mod signals;
mod step_logs;
mod telemetry;
mod trigger_schedules;
mod versioning;
mod wake;
mod workers;

pub use approval_progress::PgApprovalProgressStore;
pub use batch::PgBatchStore;
/// The statements of a batch selector by business-id prefix, exposed so a test can ask the planner about the very text they run.
#[doc(hidden)]
pub use batch::{
    PREVIEW_BY_IDS_SQL, PREVIEW_BY_PREFIX_SQL, SELECTION_BY_IDS_SQL, SELECTION_BY_PREFIX_SQL,
};
pub use capacity_acquire::PgCapacityAcquireStore;
pub use capacity_finish::PgCapacityFinishStore;
pub use capacity_vacate::PgCapacityVacateStore;
pub use chain_progress::{PgChainProgressStore, initialize_chain_in_transaction};
pub use clock::DatabaseClock;
pub use declared_operations::PgDeclaredOperationStore;
pub use definitions::{
    PgDefinitionStore, StoredVersion, schedules_exist, stored_versions_page, version_still_started,
};
/// The scan of the pending resets whose source did not end within the window, exposed so a test can check its plan.
#[doc(hidden)]
pub use execution::EXPIRED_RESETS_SQL;
pub use execution::{PgRunStore, PgRunTx};
pub use handover_auto::{
    AuditCompleted, AutoActivated, AutoAsk, HANDOVER_ROLE, HandoverDbError,
    ROUND_STATEMENT_TIMEOUT, Retirement, Round, RoundOutcome, complete_handover_audit,
    connect_handover, handover_activate, handover_note, handover_round, last_attempt,
    may_auto_hand_over, read_handover_mode, retire_handover_role,
};
pub use handover_role::{
    HANDOVER_ROLE_LOCK, LoginSet, RoleEnsured, RoleGrants, ensure_handover_role, is_scram_verifier,
    set_handover_floor, set_handover_login,
};
pub use identity::PgIdentityStore;
pub use instances::{
    CapabilityCensus, FOLLOWED_REQUIREMENT_MISSING, FeatureStep, OperatorBounds, PgInstanceStore,
    capability_census, census_step, may_activate, requirement_recorded,
};
pub use leaf_certification::PgLeafCollectionSuccessStore;
pub use loop_progress::PgLoopProgressStore;
pub use operations::{MONITOR_LEASE, READ_AUDIT_SQL};
pub use pool::{
    APPLICATION_NAME_PREFIX, BeginSafely, PoolConfig, PoolName, connect, spawn_pool_metrics,
    step_log_wait_slots, step_log_wait_slots_for,
};
pub use primitives::PgCollectionStore;
pub use privilege::{LeastPrivilegeError, PrivilegeFinding};
pub use reveal_grants::has_effective_payload_reveal_grant;
pub use schedules::PgScheduleStore;
pub use scoped_leaf_finish::PgScopedLeafFinishStore;
pub use security_audit::{MAX_PROBES_PER_CALLER, MAX_PROBES_PER_TENANT};
pub use sqlx::PgPool;
pub use step_logs::{
    PgStepLogStore, PgStepLogTx, STEP_LOG_LOCK_TIMEOUT, step_log_policy_fence_keys, stream_lock_key,
};
pub use telemetry::PROJECTOR_LEASE;
pub use trigger_schedules::{
    Census, HandoverWritten, complete_handover, engine_census, handover_step, may_hand_over,
    read_epoch, read_handover_row,
};
/// The query that finds the runs a worker may claim, exposed so a test can check its plan.
#[doc(hidden)]
pub use workers::CLAIMABLE as CLAIMABLE_SQL;

/// Embedded, ordered schema migrations (`migrations/<version>_<name>.{up,down}.sql`).
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Applies all pending migrations. Idempotent: applying twice is a no-op, and concurrent runners
/// are serialised by an advisory lock taken by sqlx.
///
/// # Errors
/// Any migration or connection failure.
///
/// After the migrations it ensures the role of the automatic handover, `sagat_handover`, and grants it again (ADR-0091 decision 1,
/// D2264): created `NOLOGIN` when it is missing and the migrating role may create roles, refused its grants when it is wider than
/// the design. Neither outcome fails the migration; each is logged with what the operator must do.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    apply_in_order(&MIGRATOR, pool).await?;
    let (ensured, granted) = ensure_handover_role(pool).await?;
    match ensured {
        RoleEnsured::Created => tracing::info!(
            role = HANDOVER_ROLE,
            "the role of the automatic handover was created without a login; give migrate SAGAT_HANDOVER_PASSWORD to let it log in"
        ),
        RoleEnsured::NotPermitted => tracing::warn!(
            role = HANDOVER_ROLE,
            "the role of the automatic handover does not exist and the migrating role may not create roles: create it once \
             (CREATE ROLE sagat_handover NOLOGIN) and run migrate again, or keep the handover manual (docs/runbooks/schedules.md, 6.1)"
        ),
        RoleEnsured::Exists => {}
    }
    if granted == RoleGrants::Wider {
        tracing::error!(
            role = HANDOVER_ROLE,
            "the role sagat_handover is wider than the automatic handover allows (an attribute beyond LOGIN, a membership in a \
             role, or an object it owns): it was given none of its grants, and the job cannot hand over until it is made narrow \
             (docs/runbooks/schedules.md, 6.1)"
        );
    }
    Ok(())
}

/// The header of a hotfix migration merged forward from a release (design 053, Requirement 053-009): its first line,
/// or its second after sqlx's `-- no-transaction`, which sqlx reads only on the first line.
const HOTFIX_HEADER: &str = "-- hotfix: ";

/// Whether a migration's text starts with [`HOTFIX_HEADER`], on its first line or after `-- no-transaction`.
fn is_hotfix(sql: &str) -> bool {
    let rest = sql
        .strip_prefix("-- no-transaction")
        .and_then(|rest| {
            rest.strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix('\n'))
        })
        .unwrap_or(sql);
    rest.starts_with(HOTFIX_HEADER)
}

/// Applies the pending migrations of `migrator`, and refuses, before applying any, a pending migration whose version is
/// below the newest applied one the binary knows (`MigrateError::VersionTooOld`). sqlx alone applies it after the newer
/// ones without a word; the database then holds a migration no release carries below that version, most often from a
/// branch build (runbook `control-plane.md`, section 2, Order; design 053, Requirement 053-004). A hotfix merged forward,
/// whose up file starts with [`HOTFIX_HEADER`], is exempt: `scripts/check-migration-order.py` admits that header only
/// on a file identical to the one at the release's tag.
///
/// The checks run under sqlx's migration lock, which `run_direct` then takes again (a PostgreSQL advisory lock is
/// counted per session), so no other runner applies a version between the check and the run. They come in sqlx's order:
/// a dirty version, an applied version the binary lacks, an applied version whose up file changed, then the order. The
/// connection is closed
/// when the call ends, never returned to the pool, so that no lock it still holds after an error, or after the call is
/// dropped, outlives the call.
///
/// # Errors
/// `Dirty`, `VersionMissing`, `VersionMismatch`, `VersionTooOld(pending, newest applied)`, or any migration or
/// connection failure.
#[doc(hidden)]
pub async fn apply_in_order(
    migrator: &Migrator,
    pool: &PgPool,
) -> Result<(), sqlx::migrate::MigrateError> {
    use sqlx::migrate::{Migrate, MigrateError};

    let mut conn = pool.acquire().await?;
    conn.close_on_drop();
    async {
        conn.lock().await?;
        conn.ensure_migrations_table(&migrator.table_name).await?;
        if let Some(version) = conn.dirty_version(&migrator.table_name).await? {
            return Err(MigrateError::Dirty(version));
        }
        let applied = conn.list_applied_migrations(&migrator.table_name).await?;
        let ups: Vec<_> = migrator
            .iter()
            .filter(|m| !m.migration_type.is_down_migration())
            .collect();
        if !migrator.ignore_missing
            && let Some(done) = applied
                .iter()
                .find(|done| !ups.iter().any(|m| m.version == done.version))
        {
            return Err(MigrateError::VersionMissing(done.version));
        }
        let mut newest = None;
        for done in &applied {
            match ups.iter().find(|m| m.version == done.version) {
                Some(known) if known.checksum != done.checksum => {
                    return Err(MigrateError::VersionMismatch(done.version));
                }
                Some(_) => newest = newest.max(Some(done.version)),
                // a version the binary lacks, when the migrator ignores it
                None => {}
            }
        }
        if let Some(newest) = newest {
            let below = ups
                .iter()
                .filter(|m| m.version < newest)
                .filter(|m| !applied.iter().any(|a| a.version == m.version))
                .filter(|m| !is_hotfix(m.sql.as_str()))
                .map(|m| m.version)
                .min();
            if let Some(pending) = below {
                return Err(MigrateError::VersionTooOld(pending, newest));
            }
        }
        migrator.run_direct(None, &mut *conn, false).await?;
        conn.unlock().await
    }
    .await
}

#[cfg(test)]
mod hotfix_header_tests {
    use super::is_hotfix;

    #[test]
    fn the_header_is_the_first_line_or_the_second_after_no_transaction() {
        assert!(is_hotfix("-- hotfix: 0.3.1\nbody"));
        assert!(is_hotfix("-- no-transaction\n-- hotfix: 0.3.1\nbody"));
        assert!(is_hotfix("-- no-transaction\r\n-- hotfix: 0.3.1\r\n"));
        assert!(!is_hotfix("-- a comment\n-- hotfix: 0.3.1\n"));
        assert!(!is_hotfix(
            "-- no-transaction\n-- a comment\n-- hotfix: 0.3.1\n"
        ));
        assert!(!is_hotfix("body -- hotfix: 0.3.1"));
    }
}

mod blobs;

pub use blobs::PgBlobCatalog;

mod secret_cleanup;
