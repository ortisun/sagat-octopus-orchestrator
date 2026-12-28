//! Worker sessions and the index queries behind task claiming.

use crate::pool::BeginSafely;
use std::time::Duration;

use sagat_application::error::StoreError;
use sagat_application::worker::{CapacityWindow, NewSession, SessionRecord, WorkerStore};
use sagat_domain::audit::AuditRecord;
use sagat_domain::binding::{ActivityPattern, first_uncovered};
use sagat_domain::execution::RunId;
use sagat_domain::identity::{NamespaceId, TenantId};
use uuid::Uuid;

use crate::execution::PgRunStore;
use crate::identity::{col, corrupt, store_error};
use crate::quotas::ensure_room_for_session;

/// True for a step that declares a secret listing worker pools none of which was granted to the
/// subject `$6` in the step's namespace (G48). A step that declares none (`secrets` NULL) is never
/// refused. The claim transaction judges the same condition again on the rows it locks.
macro_rules! pool_refused {
    () => {
        "(st.secrets IS NOT NULL AND EXISTS ( \
            SELECT 1 FROM secrets sec \
            WHERE sec.tenant_id = st.tenant_id AND sec.namespace_id = st.namespace_id \
              AND sec.name = ANY(st.secrets) \
              AND EXISTS (SELECT 1 FROM secret_pools p \
                          WHERE p.tenant_id = sec.tenant_id AND p.secret_id = sec.id) \
              AND NOT EXISTS (SELECT 1 FROM secret_pools p \
                              JOIN worker_binding_pools g \
                                ON g.tenant_id = p.tenant_id AND g.pool = p.pool \
                               AND g.namespace_id = sec.namespace_id AND g.subject = $6 \
                              WHERE p.tenant_id = sec.tenant_id AND p.secret_id = sec.id)))"
    };
}

/// Capacity part of the candidate window, selected by `$7` (ADR-0075, G715): 0 every run (the
/// legacy window), 1 the runs the ChildRoot possession prerequisite does not certainly refuse,
/// 2 the runs it certainly refuses: an ACTIVE ChildRoot member that is not the holder of its group.
///
/// A hint, never stricter than `worker_capacity::available`, which stays the authority: the
/// stale-head, finished-history and `SCOPED_PATH` refusals are not repeated here, so those runs
/// stay in the eligible part and the claim refuses them. Plain reads, no row lock.
macro_rules! capacity_window {
    () => {
        "AND ($7 = 0 OR (($7 = 2) = EXISTS (SELECT 1 FROM chain_segments cs \
            JOIN capacity_group_members cm ON cm.tenant_id = cs.tenant_id \
             AND cm.namespace_id = cs.namespace_id AND cm.chain_id = cs.chain_id \
            JOIN capacity_groups cg ON cg.tenant_id = cm.tenant_id AND cg.group_id = cm.group_id \
            WHERE cs.tenant_id = st.tenant_id AND cs.namespace_id = st.namespace_id \
              AND cs.run_id = st.run_id \
              AND cm.member_kind = 'CHILD_ROOT' AND cm.state = 'ACTIVE' \
              AND (cg.possession <> 'HELD' OR cg.holder_member_id IS DISTINCT FROM cm.member_id)))) "
    };
}

/// The runs with the oldest ready steps for some activity of the session.
///
/// Per activity it walks `steps_ready_idx` (tenant, namespace, activity, ready_at) in order and
/// stops after `$4` qualifying rows, so its cost is bounded by the answer and not by the backlog (an
/// aggregate over all ready steps cost 209 ms with 200 000 of them). Paused and stopping runs are
/// skipped by a primary-key probe each.
///
/// A step that declares a secret restricted to worker pools the subject (`$6`) holds none of is left
/// out of the candidate window: enough of them ahead of the rest would otherwise fill it and starve
/// a general worker of unrestricted work. Four of them per activity and kind are still read (the
/// `LIMIT 4` branches), so that the claim transaction refuses and audits them: the audit samples
/// the oldest refused steps instead of writing one row per step per poll.
///
/// Compensations have an index of their own (`steps_ready_compensation_idx`), and the branch that
/// reads it is gated by the circuit breaker of the activity with a condition that does not depend on
/// the rows: when the breaker is open the planner does not enter that branch at all. An outage can
/// leave very many compensations READY behind an open breaker, and neither the claim of forward
/// work nor the claim of the compensations of a healthy provider walks them.
// The activity quota is only a candidate-selection hint: it prevents a capped oldest backlog
// from hiding other activities behind the global LIMIT. The transaction rechecks the exact quota
// under its admission locks. With no configured override/ceiling, leave the default to that gate.
// OFFSET/LIMIT stops after the configured number of active leases; it never aggregates READY rows.
macro_rules! claimable_query {
    ($tail:literal, $exclude:literal) => { concat!(
    "WITH candidates AS (SELECT s.run_id,s.instance_path_nodes,s.instance_path_indices,s.ready_at FROM unnest($3::text[]) AS a(activity) \
     CROSS JOIN LATERAL ( \
       SELECT least( \
         coalesce( \
           (SELECT max_inflight FROM activity_quota_limits WHERE tenant_id = $1 AND namespace_id = $2 AND activity = a.activity), \
           (SELECT max_value FROM quota_limits WHERE tenant_id = $1 AND namespace_id = $2 AND resource = 'activity_concurrency'), \
           (SELECT max_value FROM quota_limits WHERE tenant_id = $1 AND namespace_id IS NULL AND resource = 'activity_concurrency'), \
           (SELECT max_value FROM quota_ceilings WHERE tenant_id = $1 AND resource = 'activity_concurrency')), \
         (SELECT max_value FROM quota_ceilings WHERE tenant_id = $1 AND resource = 'activity_concurrency')) AS max_inflight \
     ) quota \
     CROSS JOIN LATERAL ( \
         (SELECT st.run_id, st.ready_at,st.instance_path_nodes,st.instance_path_indices FROM steps st \
          JOIN runs r ON r.tenant_id = st.tenant_id AND r.id = st.run_id \
          WHERE st.tenant_id = $1 AND st.namespace_id = $2 AND st.activity = a.activity \
            AND st.status = 'READY'", $exclude, " \
            AND ($5 >= 5 OR cardinality(st.instance_path_nodes) = 0) \
            AND st.kind <> 'COMPENSATION' AND NOT r.paused \
            AND (r.stop_reason IS NULL OR st.kind <> 'FORWARD') \
            AND ($5 >= 3 OR (r.input_blob_id IS NULL AND NOT EXISTS ( \
                SELECT 1 FROM blobs blob \
                WHERE blob.tenant_id = r.tenant_id AND blob.namespace_id = r.namespace_id \
                  AND blob.run_id = r.id AND blob.purpose = 'STEP_OUTPUT' \
                  AND blob.state = 'COMMITTED'))) \
            AND NOT ",
    pool_refused!(),
    " ",
    capacity_window!(),
    " \
          ORDER BY st.ready_at LIMIT $4) \
         UNION ALL \
         (SELECT st.run_id, st.ready_at,st.instance_path_nodes,st.instance_path_indices FROM steps st \
          JOIN runs r ON r.tenant_id = st.tenant_id AND r.id = st.run_id \
          WHERE st.tenant_id = $1 AND st.namespace_id = $2 AND st.activity = a.activity \
            AND st.status = 'READY'", $exclude, " AND st.kind <> 'COMPENSATION' AND NOT r.paused \
            AND ($5 >= 5 OR cardinality(st.instance_path_nodes) = 0) \
            AND (r.stop_reason IS NULL OR st.kind <> 'FORWARD') \
            AND ($5 >= 3 OR (r.input_blob_id IS NULL AND NOT EXISTS ( \
                SELECT 1 FROM blobs blob \
                WHERE blob.tenant_id = r.tenant_id AND blob.namespace_id = r.namespace_id \
                  AND blob.run_id = r.id AND blob.purpose = 'STEP_OUTPUT' \
                  AND blob.state = 'COMMITTED'))) \
            AND ",
    pool_refused!(),
    " ",
    capacity_window!(),
    " \
          ORDER BY st.ready_at LIMIT 4) \
         UNION ALL \
         (SELECT st.run_id, st.ready_at,st.instance_path_nodes,st.instance_path_indices FROM steps st \
          JOIN runs r ON r.tenant_id = st.tenant_id AND r.id = st.run_id \
          WHERE st.tenant_id = $1 AND st.namespace_id = $2 AND st.activity = a.activity \
            AND st.status = 'READY'", $exclude, " AND st.kind = 'COMPENSATION' \
            AND ($5 >= 5 OR cardinality(st.instance_path_nodes) = 0) \
            AND NOT r.paused \
            AND ($5 >= 3 OR (r.input_blob_id IS NULL AND NOT EXISTS ( \
                SELECT 1 FROM blobs blob \
                WHERE blob.tenant_id = r.tenant_id AND blob.namespace_id = r.namespace_id \
                  AND blob.run_id = r.id AND blob.purpose = 'STEP_OUTPUT' \
                  AND blob.state = 'COMMITTED'))) \
            AND NOT EXISTS (SELECT 1 FROM compensation_breakers b \
                WHERE b.tenant_id = $1 AND b.namespace_id = $2 AND b.activity = a.activity \
                  AND b.opened_until > clock_timestamp()) \
            AND NOT ",
    pool_refused!(),
    " ",
    capacity_window!(),
    " \
          ORDER BY st.ready_at LIMIT $4) \
         UNION ALL \
         (SELECT st.run_id, st.ready_at,st.instance_path_nodes,st.instance_path_indices FROM steps st \
          JOIN runs r ON r.tenant_id = st.tenant_id AND r.id = st.run_id \
          WHERE st.tenant_id = $1 AND st.namespace_id = $2 AND st.activity = a.activity \
            AND st.status = 'READY'", $exclude, " \
            AND ($5 >= 5 OR cardinality(st.instance_path_nodes) = 0) \
            AND st.kind = 'COMPENSATION' \
            AND NOT r.paused \
            AND ($5 >= 3 OR (r.input_blob_id IS NULL AND NOT EXISTS ( \
                SELECT 1 FROM blobs blob \
                WHERE blob.tenant_id = r.tenant_id AND blob.namespace_id = r.namespace_id \
                  AND blob.run_id = r.id AND blob.purpose = 'STEP_OUTPUT' \
                  AND blob.state = 'COMMITTED'))) \
            AND NOT EXISTS (SELECT 1 FROM compensation_breakers b \
                WHERE b.tenant_id = $1 AND b.namespace_id = $2 AND b.activity = a.activity \
                  AND b.opened_until > clock_timestamp()) \
            AND ",
    pool_refused!(),
    " ",
    capacity_window!(),
    " \
          ORDER BY st.ready_at LIMIT 4) \
     ) s \
     WHERE quota.max_inflight IS NULL OR (quota.max_inflight > 0 AND NOT EXISTS ( \
         SELECT 1 FROM steps active \
         WHERE active.tenant_id = $1 AND active.namespace_id = $2 AND active.activity = a.activity \
           AND active.status IN ('LEASED', 'RUNNING') AND active.lease_expires_at > clock_timestamp() \
         OFFSET greatest(quota.max_inflight - 1, 0) LIMIT 1 \
     )) \
     ORDER BY s.ready_at, s.run_id LIMIT $4) ", $tail
    ) };
}

pub const CLAIMABLE: &str =
    claimable_query!("SELECT run_id FROM candidates ORDER BY ready_at,run_id", "");
const CLAIMABLE_PATHS: &str = claimable_query!(
    "SELECT run_id,instance_path_nodes,instance_path_indices FROM candidates ORDER BY ready_at,run_id",
    ""
);
// Exclude before each per-activity limit. Keep the common first scan unchanged.
const REFRESH_PATHS: &str = claimable_query!(
    "SELECT run_id,instance_path_nodes,instance_path_indices FROM candidates ORDER BY ready_at,run_id",
    " AND st.run_id <> ALL($8::uuid[])"
);

/// The `$7` of the candidate query (see `capacity_window!`).
const fn capacity_mode(window: CapacityWindow) -> i32 {
    match window {
        CapacityWindow::Any => 0,
        CapacityWindow::Eligible => 1,
        CapacityWindow::Ineligible => 2,
    }
}

fn micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

impl WorkerStore for PgRunStore {
    fn supports_database_worker_protocol(&self) -> bool {
        true
    }

    fn supports_scoped_worker_protocol(&self) -> bool {
        self.scoped_worker_protocol
    }

    /// The binary that carries this adapter carries the step-log migrations of task T041-5 (`20270210000000_step_logs`
    /// and its validation), which run before any engine serves, as for the database proof above.
    fn supports_step_log_protocol(&self) -> bool {
        true
    }

    async fn bound_patterns(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        subject: &str,
    ) -> Result<Vec<String>, StoreError> {
        sqlx::query_scalar(
            "SELECT pattern FROM worker_bindings \
             WHERE tenant_id = $1 AND namespace_id = $2 AND subject = $3",
        )
        .bind(tenant.as_uuid())
        .bind(namespace.as_uuid())
        .bind(subject)
        .fetch_all(self.pool())
        .await
        .map_err(store_error)
    }

    async fn record_unbound(&self, audit: &AuditRecord) -> Result<(), StoreError> {
        sagat_application::runs::RunStore::record_denial(self, audit).await
    }

    async fn create_session(&self, session: &NewSession) -> Result<Option<Uuid>, StoreError> {
        // One session per (identity, worker name): registering again replaces the token (and keeps
        // the id). A new name is refused once the identity holds the maximum of live sessions; the
        // count is not serialised, so racing registrations can overshoot it by their own number.
        let mut tx = self.pool().begin_safely().await.map_err(store_error)?;
        // The lock that replacing a binding takes, then the binding itself: either this session is
        // stored before the replacement (which then finds it and closes it if it is no longer
        // covered) or it is judged against the new binding. Taken before the quota lock below, like
        // everywhere else (binding, then quota).
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!(
                "binding:{}:{}:{}",
                session.tenant_id, session.namespace_id, session.subject
            ))
            .execute(&mut *tx)
            .await
            .map_err(store_error)?;
        let bound_rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT pattern, profile FROM worker_bindings \
             WHERE tenant_id = $1 AND namespace_id = $2 AND subject = $3",
        )
        .bind(session.tenant_id.as_uuid())
        .bind(session.namespace_id.as_uuid())
        .bind(&session.subject)
        .fetch_all(&mut *tx)
        .await
        .map_err(store_error)?;
        // All the rows of an identity carry one profile; two would be a binding nobody wrote.
        let profiles: std::collections::BTreeSet<&str> = bound_rows
            .iter()
            .map(|(_, profile)| profile.as_str())
            .collect();
        let bound: Vec<&String> = bound_rows.iter().map(|(pattern, _)| pattern).collect();
        let patterns = bound
            .iter()
            .map(|text| ActivityPattern::parse(text))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StoreError::Internal {
                detail: "a stored binding pattern does not parse".into(),
            })?;
        if first_uncovered(&patterns, &session.activities).is_some() {
            return Ok(None);
        }
        // A cached principal or wildcard binding is not authority for managed execution.
        let current_role: Option<String> = sqlx::query_scalar(
            "SELECT role FROM public.sagat_lock_memberships($1, ARRAY[$2::text])",
        )
        .bind(session.tenant_id.as_uuid())
        .bind(&session.subject)
        .fetch_optional(&mut *tx)
        .await
        .map_err(store_error)?;
        let role = current_role
            .as_deref()
            .map(str::parse::<sagat_domain::identity::Role>)
            .transpose()
            .map_err(|_| corrupt("worker membership role"))?;
        let managed = session
            .activities
            .iter()
            .any(|a| a.starts_with(sagat_domain::database::MANAGED_DATABASE_PREFIX));
        // A dedicated runner registers only for the managed activities of the profile its binding carries (D035-057),
        // whatever its patterns cover: a runner bound to `*` is still of one profile.
        let profile_matches = !managed
            || (profiles.len() == 1
                && profiles
                    .iter()
                    .next()
                    .and_then(|text| sagat_domain::binding::BindingProfile::parse(text))
                    == sagat_application::worker::managed_profile(&session.activities));
        if !role.is_some_and(|role| role.grants(sagat_domain::identity::Permission::WorkerExecute))
            || !profile_matches
            || (managed && role != Some(sagat_domain::identity::Role::DatabaseRunner))
            || role.is_some_and(|role| {
                !sagat_application::worker::managed_capabilities_allowed(
                    role,
                    &session.activities,
                    session.accepted_protocol_minor,
                )
            })
        {
            return Ok(None);
        }
        // A worker that reconnects replaces its own session and is never "one more"; a new name has
        // to fit in the tenant's quota, counted under a lock (a security limit is not an estimate).
        let replacing: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM worker_sessions \
             WHERE tenant_id = $1 AND subject = $2 AND worker_name = $3)",
        )
        .bind(session.tenant_id.as_uuid())
        .bind(&session.subject)
        .bind(&session.worker_name)
        .fetch_one(&mut *tx)
        .await
        .map_err(store_error)?;
        if !replacing {
            ensure_room_for_session(&mut tx, session.tenant_id, session.tenant_limit).await?;
        }
        let stored: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO worker_sessions \
             (id, tenant_id, namespace_id, subject, worker_name, token_hash, activities, languages, \
              pools, max_inflight, accepted_protocol_minor, expires_at) \
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, \
                    $11, clock_timestamp() + $12 * interval '1 microsecond' \
             WHERE EXISTS (SELECT 1 FROM worker_sessions \
                           WHERE tenant_id = $2 AND subject = $4 AND worker_name = $5) \
                OR (SELECT count(*) FROM worker_sessions \
                    WHERE tenant_id = $2 AND subject = $4 AND expires_at > clock_timestamp()) < $13 \
             ON CONFLICT (tenant_id, subject, worker_name) DO UPDATE SET \
                    namespace_id = EXCLUDED.namespace_id, token_hash = EXCLUDED.token_hash, \
                    activities = EXCLUDED.activities, languages = EXCLUDED.languages, \
                    pools = EXCLUDED.pools, max_inflight = EXCLUDED.max_inflight, \
                    accepted_protocol_minor = EXCLUDED.accepted_protocol_minor, \
                    expires_at = EXCLUDED.expires_at \
             RETURNING id",
        )
        .bind(session.id)
        .bind(session.tenant_id.as_uuid())
        .bind(session.namespace_id.as_uuid())
        .bind(&session.subject)
        .bind(&session.worker_name)
        .bind(&session.token_hash)
        .bind(&session.activities)
        .bind(&session.languages)
        .bind(&session.pools)
        .bind(i32::try_from(session.max_inflight).map_err(|_| corrupt("max inflight"))?)
        .bind(
            i32::try_from(session.accepted_protocol_minor)
                .map_err(|_| corrupt("accepted protocol minor"))?,
        )
        .bind(micros(session.ttl))
        .bind(i64::from(sagat_application::worker::MAX_SESSIONS_PER_IDENTITY))
        .fetch_optional(&mut *tx)
        .await
        .map_err(store_error)?;
        let id = stored.ok_or(StoreError::QuotaExceeded {
            what: "worker sessions of one identity",
        })?;
        tx.commit().await.map_err(store_error)?;
        Ok(Some(id))
    }

    async fn use_session(
        &self,
        tenant: TenantId,
        id: Uuid,
        token_hash: &[u8],
        ttl: Duration,
    ) -> Result<Option<SessionRecord>, StoreError> {
        let mut tx = self.pool().begin_safely().await.map_err(store_error)?;
        metrics::counter!("worker_poll_statements_total").increment(1);
        let expires_at: Option<time::OffsetDateTime> = sqlx::query_scalar(
            "SELECT expires_at FROM worker_sessions \
             WHERE tenant_id = $1 AND id = $2 AND token_hash = $3 FOR UPDATE",
        )
        .bind(tenant.as_uuid())
        .bind(id)
        .bind(token_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(store_error)?;
        let Some(expires_at) = expires_at else {
            return Ok(None);
        };
        metrics::counter!("worker_poll_statements_total").increment(1);
        let now: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&mut *tx)
            .await
            .map_err(store_error)?;
        if expires_at <= now {
            return Ok(None);
        }
        metrics::counter!("worker_poll_statements_total").increment(1);
        let row = sqlx::query(
            "UPDATE worker_sessions SET expires_at = clock_timestamp() + $4 * interval '1 microsecond' \
             WHERE tenant_id = $1 AND id = $2 AND token_hash = $3 AND expires_at > clock_timestamp() \
             RETURNING id, tenant_id, namespace_id, subject, worker_name, activities, max_inflight, \
                       accepted_protocol_minor, expires_at, \
                       EXISTS (SELECT 1 FROM worker_drains d \
                               WHERE d.tenant_id = worker_sessions.tenant_id \
                                 AND d.namespace_id = worker_sessions.namespace_id \
                                 AND d.subject = worker_sessions.subject) AS draining, \
                       CASE WHEN $5 THEN (SELECT count(*) FROM steps s \
                           WHERE s.tenant_id = worker_sessions.tenant_id \
                             AND s.leased_by = worker_sessions.id::text \
                             AND s.status IN ('LEASED','RUNNING')) >= max_inflight \
                       ELSE false END AS session_full",
        )
        .bind(tenant.as_uuid())
        .bind(id)
        .bind(token_hash)
        .bind(micros(ttl))
        .bind(self.wake_enabled())
        .fetch_optional(&mut *tx)
        .await
        .map_err(store_error)?;
        let session = row
            .map(|row| {
                let inflight: i32 = col(&row, "max_inflight")?;
                let protocol_minor: i32 = col(&row, "accepted_protocol_minor")?;
                Ok(SessionRecord {
                    id: col(&row, "id")?,
                    tenant_id: TenantId::new(col::<Uuid>(&row, "tenant_id")?),
                    namespace_id: NamespaceId::new(col::<Uuid>(&row, "namespace_id")?),
                    subject: col(&row, "subject")?,
                    worker_name: col(&row, "worker_name")?,
                    activities: col(&row, "activities")?,
                    max_inflight: u32::try_from(inflight).map_err(|_| corrupt("max inflight"))?,
                    accepted_protocol_minor: u32::try_from(protocol_minor)
                        .map_err(|_| corrupt("accepted protocol minor"))?,
                    expires_at: col(&row, "expires_at")?,
                    draining: col(&row, "draining")?,
                    full: col(&row, "session_full")?,
                })
            })
            .transpose()?;
        tx.commit().await.map_err(store_error)?;
        Ok(session)
    }

    #[allow(clippy::too_many_arguments)] // mirrors the trait's discovery window
    async fn claimable_paths(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        activities: &[String],
        limit: u32,
        accepted_protocol_minor: u32,
        subject: &str,
        capacity: CapacityWindow,
        excluded: &[RunId],
    ) -> Result<Vec<(RunId, sagat_domain::execution::InstancePath)>, StoreError> {
        let query = sqlx::query(if excluded.is_empty() {
            CLAIMABLE_PATHS
        } else {
            REFRESH_PATHS
        })
        .bind(tenant.as_uuid())
        .bind(namespace.as_uuid())
        .bind(activities)
        .bind(i64::from(limit.min(64)))
        .bind(
            i32::try_from(accepted_protocol_minor)
                .map_err(|_| corrupt("accepted protocol minor"))?,
        )
        .bind(subject)
        .bind(capacity_mode(capacity));
        let query = if excluded.is_empty() {
            query
        } else {
            query.bind(excluded.iter().map(|run| run.as_uuid()).collect::<Vec<_>>())
        };
        metrics::counter!("worker_poll_statements_total").increment(1);
        let rows = query.fetch_all(self.pool()).await.map_err(store_error)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut candidates = Vec::new();
        for row in rows {
            let run = RunId::new(col::<Uuid>(&row, "run_id")?);
            let path = crate::execution::step_instance_path(&row)?;
            if seen.insert((run, path.clone())) {
                candidates.push((run, path));
            }
        }
        Ok(candidates)
    }

    #[allow(clippy::too_many_arguments)] // mirrors the trait's discovery window
    async fn claimable_runs(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        activities: &[String],
        limit: u32,
        accepted_protocol_minor: u32,
        subject: &str,
        capacity: CapacityWindow,
    ) -> Result<Vec<RunId>, StoreError> {
        let rows: Vec<Uuid> = sqlx::query_scalar(CLAIMABLE)
            .bind(tenant.as_uuid())
            .bind(namespace.as_uuid())
            .bind(activities)
            .bind(i64::from(limit))
            .bind(
                i32::try_from(accepted_protocol_minor)
                    .map_err(|_| corrupt("accepted protocol minor"))?,
            )
            .bind(subject)
            .bind(capacity_mode(capacity))
            .fetch_all(self.pool())
            .await
            .map_err(store_error)?;
        // A run may have several ready steps: keep each run once, oldest first.
        let mut seen = std::collections::BTreeSet::new();
        Ok(rows
            .into_iter()
            .filter(|run| seen.insert(*run))
            .map(RunId::new)
            .collect())
    }
}
