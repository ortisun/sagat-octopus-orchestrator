//! Schedules (feature 018): the ports their use cases stand on.
//!
//! Only the calendar port exists so far. It is the one piece that needs a time-zone database, so
//! the domain keeps the declared spec and an adapter (`sagat-infra-ir`) makes it mean something,
//! the way it does for the cron triggers of feature 004 ([`crate::dispatch::CronSchedule`]).

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use sagat_domain::audit::{AuditAction, AuditRecord, ResourceType};
use sagat_domain::identity::{NamespaceId, Permission, Principal, TenantId};
use sagat_domain::quota::QuotaResource;
use sagat_domain::schedules::{
    ActionKind, Ceilings, Note, Origin, Outcome, Overlap, Policies, RemainingActions, ScheduleId,
    ScheduleName, ScheduleSpec, ScheduleTarget, actual_time, jitter_offset_ms, jitter_seed,
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::clock::Clock;
use crate::error::{AppError, StoreError};
use crate::identity::RequestContext;
use crate::quotas::QuotaLookup;
use crate::run_input::FieldPolicy;
use crate::schedule_codec::{CodecError, policies_from_json, spec_from_json, target_from_json};

/// How many occurrences a single call may be asked for. A caller that needs more asks again from
/// the last one it got.
pub const MAX_OCCURRENCES_PER_CALL: usize = 10_000;

/// How many of the next occurrences are compared with the minimum spacing when a spec is written.
pub const SPACING_WINDOW: usize = 1_000;

/// Why a spec could not be evaluated or was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CalendarFailure {
    #[error("the time zone is not a known IANA name")]
    TimeZone,
    #[error("a cron string is not valid")]
    Cron,
    /// `SCHEDULE_NEVER_FIRES`: nothing falls inside the bounds from now on.
    #[error("the spec has no occurrence inside its bounds")]
    NeverFires,
    /// `SCHEDULE_TOO_FREQUENT`: two of the next 1,000 occurrences are closer than the minimum spacing.
    #[error("two occurrences are closer than the minimum spacing")]
    TooFrequent,
    #[error("too many occurrences asked for in one call")]
    LimitTooLarge,
}

/// The calendar a spec is evaluated against. Implemented by `sagat-infra-ir`, which holds the
/// time-zone database. Occurrences are *nominal* times: jitter is added by the pass, not here.
pub trait ScheduleCalendar: Send + Sync {
    /// Whether the spec means something at `now`: the zone exists, the cron strings parse, at least
    /// one occurrence falls inside the bounds from `now` on, and no two of the next
    /// [`SPACING_WINDOW`] occurrences are closer than `ceilings.min_spacing_ms`.
    ///
    /// # Errors
    /// [`CalendarFailure`] naming what is wrong.
    fn validate(
        &self,
        spec: &ScheduleSpec,
        now: OffsetDateTime,
        ceilings: &Ceilings,
    ) -> Result<(), CalendarFailure>;

    /// The nominal times strictly after `after` (and at or after the spec's `startAt`, before its
    /// `endAt`), in ascending order, without duplicates, the exclusions removed. At most `limit`, and
    /// none after `until` (inclusive) when given. The result is a function of the spec, the time-zone
    /// database version and the arguments only.
    ///
    /// # Errors
    /// [`CalendarFailure::TimeZone`] and [`CalendarFailure::Cron`] for a spec that cannot be
    /// evaluated, [`CalendarFailure::LimitTooLarge`] over [`MAX_OCCURRENCES_PER_CALL`].
    fn occurrences(
        &self,
        spec: &ScheduleSpec,
        after: OffsetDateTime,
        until: Option<OffsetDateTime>,
        limit: usize,
    ) -> Result<Vec<OffsetDateTime>, CalendarFailure>;

    /// The first nominal time strictly after `after`, or `None` when the spec has ended.
    ///
    /// # Errors
    /// As [`ScheduleCalendar::occurrences`].
    fn next_after(
        &self,
        spec: &ScheduleSpec,
        after: OffsetDateTime,
    ) -> Result<Option<OffsetDateTime>, CalendarFailure> {
        Ok(self.occurrences(spec, after, None, 1)?.first().copied())
    }
}

// --- the schedule, as stored --------------------------------------------------------------------

/// Who owns a schedule: a person through the API, or a cron trigger of a published workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleOrigin {
    Api,
    Trigger,
}

impl ScheduleOrigin {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Api => "API",
            Self::Trigger => "TRIGGER",
        }
    }
}

impl std::str::FromStr for ScheduleOrigin {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "API" => Ok(Self::Api),
            "TRIGGER" => Ok(Self::Trigger),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleState {
    Active,
    Paused,
    /// A tombstone: the name is free, the history is kept.
    Deleted,
}

impl ScheduleState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Paused => "PAUSED",
            Self::Deleted => "DELETED",
        }
    }
}

impl std::str::FromStr for ScheduleState {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "ACTIVE" => Ok(Self::Active),
            "PAUSED" => Ok(Self::Paused),
            "DELETED" => Ok(Self::Deleted),
            _ => Err(()),
        }
    }
}

/// What a listing of schedules is narrowed to: every part that is given has to hold (`G1015`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScheduleFilter {
    /// Active or paused (a deleted schedule is never listed).
    pub state: Option<ScheduleState>,
    pub origin: Option<ScheduleOrigin>,
    /// The workflow the head revision of the schedule starts.
    pub workflow: Option<Uuid>,
    /// Names that start with this text.
    pub name_prefix: Option<String>,
}

/// A schedule with its head revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRecord {
    pub id: ScheduleId,
    pub tenant_id: TenantId,
    pub namespace_id: NamespaceId,
    pub name: ScheduleName,
    pub origin: ScheduleOrigin,
    /// The cron trigger of a `TRIGGER` schedule.
    pub trigger_id: Option<Uuid>,
    pub state: ScheduleState,
    /// The head revision; a revision never changes.
    pub revision: u32,
    /// Compare-and-swap token of every change of the schedule.
    pub state_version: u64,
    pub spec: ScheduleSpec,
    pub policies: Policies,
    pub target: ScheduleTarget,
    /// The input of the runs: a payload of the tenant, not part of the target.
    pub input_digest: Option<[u8; 32]>,
    pub note: Option<String>,
    pub note_by: Option<String>,
    pub note_at: Option<OffsetDateTime>,
    /// Whose `run:start` every action is checked against.
    pub authorized_by: String,
    pub remaining_actions: Option<u32>,
    /// The next nominal time, before jitter.
    pub next_action_at: Option<OffsetDateTime>,
    /// The instant that nominal time is acted on, jitter included.
    pub next_actual_at: Option<OffsetDateTime>,
    /// When a time that could not start is tried again.
    pub retry_at: Option<OffsetDateTime>,
    /// When the runs that hold back a waiting action are looked at again.
    pub recheck_at: Option<OffsetDateTime>,
    /// The recovery of an outage that is being carried out step by step, with the limits it was
    /// planned under (`FR-018-008`); `None` when the schedule is not in the middle of one.
    pub recovery: Option<sagat_domain::schedules::Recovery>,
    pub tracked_runs: Vec<Uuid>,
    pub buffered: u32,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

/// The shard lease a pass holds when it acts for a schedule. An HTTP command (trigger-now) holds
/// none: it does not invent a scheduler lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardFence {
    pub owner: String,
    pub lease: crate::shards::Lease,
}

/// Where a schedule goes once an action has started a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleAfter {
    pub next_action_at: Option<OffsetDateTime>,
    pub next_actual_at: Option<OffsetDateTime>,
    /// The new count of actions that may still start a run; `None` for a schedule with no limit.
    pub remaining_actions: Option<u32>,
    /// The recovery the schedule remembers after the action (`None`: none). An action that is not
    /// one of the schedule's own times (trigger-now, a backfill) leaves the stored one alone.
    pub recovery: Option<sagat_domain::schedules::Recovery>,
    /// Rows recorded in the same transaction: the summaries of the times a recovery did not act on.
    pub extra: Vec<RecordedAction>,
}

/// An action row that has no run: a skip, a wait, a drop, a summary or a revoked authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedAction {
    pub nominal_at: OffsetDateTime,
    pub kind: sagat_domain::schedules::ActionKind,
    pub revision: u32,
    pub outcome: sagat_domain::schedules::Outcome,
    /// The closed code that qualifies the outcome (`TRACKING_LIMIT`, `AUTHORITY_REVOKED`).
    pub reason: Option<&'static str>,
    /// How many times a summary stands for, and the last of them.
    pub summary: Option<(u32, OffsetDateTime)>,
    /// The run the action stands for when it started none of its own: the one a trigger-owned schedule found already
    /// started by the legacy cron pass (`ALREADY_ACTED`).
    pub run: Option<Uuid>,
}

/// The `Idempotency-Key` of a manual action, recorded in the transaction that makes the action: a
/// request sent again finds it and is answered with what the first one did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDedupe {
    pub idempotency: crate::definitions::Idempotency,
    /// The identity of the action the key stands for (`manual-{epoch µs}`).
    pub resource: String,
}

/// A decision that starts no run, committed with the new state of the schedule (`FR-018-005`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleDecision {
    pub tenant_id: TenantId,
    pub schedule: ScheduleId,
    /// The state version the decision was made on.
    pub expected_state_version: u64,
    pub fence: Option<ShardFence>,
    pub actions: Vec<RecordedAction>,
    pub after: ScheduleAfter,
    /// When the schedule stops: its authority was revoked, or a run failed and it asks to pause.
    pub pause: Option<AutoPause>,
    pub at: OffsetDateTime,
    /// Set by a manual action (trigger-now).
    pub dedupe: Option<ActionDedupe>,
    /// Set by a step of a backfill: where it got to, committed with the decision.
    pub backfill: Option<BackfillProgress>,
    /// The open runs a `CANCEL_OTHER` action that waits owes an ordinary cancellation, recorded in
    /// the same transaction as the waiting action (`FR-018-006`).
    pub obligations: Vec<NewObligation>,
}

/// A cancellation that a waiting action owes an open run, recorded with that action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewObligation {
    pub run: Uuid,
    /// The idempotency key of the cancel, [`obligation_key`], so that paying twice cancels once.
    pub key: String,
}

/// A cancellation owed, as the pass reads it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    /// The nominal time of the action that waits, with the run: the identity of the debt.
    pub nominal_at: OffsetDateTime,
    pub run: Uuid,
    pub key: String,
}

/// The key under which `run` is cancelled for the action that waits at `nominal`: the same however
/// many times, and by however many processes, the debt is paid.
#[must_use]
pub fn obligation_key(schedule: ScheduleId, nominal: OffsetDateTime, run: Uuid) -> String {
    format!(
        "schedule:{schedule}:cancel:{}:{run}",
        nominal.unix_timestamp_nanos().div_euclid(1_000)
    )
}

/// A pause the platform makes, with the system note that says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoPause {
    pub note: String,
}

/// Tracked runs that have ended, to forget, and whether their ending pauses the schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconcile {
    pub tenant_id: TenantId,
    pub schedule: ScheduleId,
    pub expected_state_version: u64,
    pub fence: Option<ShardFence>,
    pub forget: Vec<Uuid>,
    pub pause: Option<AutoPause>,
    pub at: OffsetDateTime,
}

/// A schedule whose time has come, as the due scan sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueSchedule {
    pub tenant_id: TenantId,
    pub id: ScheduleId,
}

/// A waiting action, the oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferedAction {
    pub nominal_at: OffsetDateTime,
    pub kind: sagat_domain::schedules::ActionKind,
    pub revision: u32,
}

/// `CANCEL_OTHER` cancels runs, so whoever writes the rule, resumes the schedule or asks for it by a
/// request holds `run:operate`, as one who cancels a run by hand does; a developer, who does not,
/// may write every other rule (D1953). The authority is looked at again at every action.
///
/// # Errors
/// [`AppError::Forbidden`] without `run:operate` when the rule is `CANCEL_OTHER`.
pub fn authorize_cancelling(principal: &Principal, overlap: Overlap) -> Result<(), AppError> {
    if overlap == Overlap::CancelOther {
        principal.authorize(Permission::RunOperate)?;
    }
    Ok(())
}

/// Refuses the control of a trigger-owned schedule (pause, resume, trigger-now, backfill) until the cron triggers have
/// been handed over to the schedule pass: `SCHEDULE_TRIGGER_HANDOVER_PENDING`. A schedule of another origin is not
/// asked about.
///
/// # Errors
/// [`AppError::ScheduleConflict`] while the handover has not happened, and the store's errors.
pub async fn require_handover<S: ScheduleStore>(
    store: &S,
    record: &ScheduleRecord,
) -> Result<(), AppError> {
    if record.origin != ScheduleOrigin::Trigger {
        return Ok(());
    }
    if store.trigger_control_open().await? {
        Ok(())
    } else {
        Err(AppError::ScheduleConflict {
            reason: "SCHEDULE_TRIGGER_HANDOVER_PENDING",
        })
    }
}

/// The reason the admission of a schedule's run is refused when the subject it acts for no longer
/// holds the authority (`FR-018-015`): a [`StoreError::StateConflict`](crate::error::StoreError) with
/// this text, which the firing tells apart from "another process acted first".
pub const AUTHORITY_REVOKED: &str = "the subject the action acts for no longer holds its authority";

/// What a transaction that is fenced by the lease of a shard is refused with when the lease is no longer held (it ran
/// out, or another replica took the shard over): an ordinary race, after which nothing has changed. The passes that
/// are fenced (schedules, batch jobs, pending resets) read it by this text, and no other.
pub const SHARD_LEASE_LOST: &str = "the shard lease is no longer held";

/// An action of a schedule that starts a run (`FR-018-005`). It rides on the creation of the run, so
/// the fence check, the compare-and-swap on the schedule, the run, the action row and the new state
/// of the schedule commit together or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleAdmission {
    pub schedule: ScheduleId,
    /// The subject whose authority the action acts under: `authorizedBy` for a scheduled time, the
    /// requester of a backfill, the caller of trigger-now. The transaction that admits the run locks
    /// its membership and checks `run:start` again (and, for a workflow with managed database steps,
    /// its feature 017 authority), so a revocation that has returned stops the run (`FR-018-015`).
    pub authority: String,
    /// With the origin of `kind`, the identity of the action: at most one per schedule.
    pub nominal_at: OffsetDateTime,
    pub kind: sagat_domain::schedules::ActionKind,
    /// The revision the action is taken under.
    pub revision: u32,
    /// The state version the decision was made on: any other change in between refuses the
    /// admission, and the pass decides again.
    pub expected_state_version: u64,
    pub fence: Option<ShardFence>,
    pub after: ScheduleAfter,
    /// Set by a manual action (trigger-now): the key it was asked under, and the audit of the
    /// caller's request, committed with the run.
    pub manual: Option<ManualRequest>,
    /// Set by a step of a backfill: where it got to, committed with the run.
    pub backfill: Option<BackfillProgress>,
    /// Set when the schedule is a cron trigger's (`TRIGGER` origin): the run has the identity feature 004 gave the
    /// tick, so that the legacy cron pass and this one start one run between them.
    pub trigger: Option<crate::schedule_triggers::TriggerTick>,
}

/// What rides with a manual action when it starts a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualRequest {
    pub dedupe: ActionDedupe,
    pub audit: AuditRecord,
}

impl ScheduleAdmission {
    /// The identity of the run when the schedule is a cron trigger's and the time is one of its own (scheduled or
    /// backfilled): feature 004's, scope `trigger:{id}` and key `cron-{epoch}`, so that it is the same run whichever
    /// pass or backfill reaches the tick. `None` for every other action: the scope `schedule:{id}` and
    /// [`Self::run_key`], as ever.
    #[must_use]
    pub fn tick(&self) -> Option<crate::schedule_triggers::TickIdentity> {
        let tick = self.trigger?;
        (self.kind.origin() == Origin::Spec)
            .then(|| crate::schedule_triggers::tick_identity(tick.trigger, self.nominal_at))
    }

    /// The key the run is admitted under, within the scope `schedule:{id}`: `nominal-{epoch ms}` for
    /// a scheduled or backfilled time and `manual-{epoch µs}` for trigger-now, so a manual action
    /// never shares an identity with a scheduled time.
    #[must_use]
    pub fn run_key(&self) -> String {
        match self.kind.origin() {
            sagat_domain::schedules::Origin::Spec => {
                format!(
                    "nominal-{}",
                    self.nominal_at.unix_timestamp_nanos().div_euclid(1_000_000)
                )
            }
            sagat_domain::schedules::Origin::Manual => {
                format!(
                    "manual-{}",
                    self.nominal_at.unix_timestamp_nanos().div_euclid(1_000)
                )
            }
        }
    }
}

/// The payload of a schedule's input: what the store keeps beside the revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredInput {
    pub digest: [u8; 32],
    pub bytes: Vec<u8>,
}

/// A schedule to create, with its first revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSchedule {
    /// Revision 1, state version 1.
    pub record: ScheduleRecord,
    /// The bytes of `record.input_digest`, when the schedule has an input.
    pub input: Option<StoredInput>,
    pub request_id: Option<String>,
}

/// A new revision of a schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revise {
    /// The desired content: `revision` is `expected_revision + 1`, `state` is `Active` or `Paused`,
    /// `authorized_by` is the updater, and the next times are recomputed from the new spec.
    pub record: ScheduleRecord,
    /// The head revision the caller saw. A different head is a conflict, not an overwrite.
    pub expected_revision: u32,
    /// With no replacement the record must keep the input reference of the locked revision.
    pub input: Option<StoredInput>,
    pub request_id: Option<String>,
}

/// The note that comes with a pause or a resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateNote {
    pub text: String,
    pub by: String,
    pub at: OffsetDateTime,
}

/// A pause or a resume: not a revision of the schedule, a change of its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChange {
    pub tenant_id: TenantId,
    pub id: ScheduleId,
    /// `Active` or `Paused`.
    pub state: ScheduleState,
    pub note: Option<StateNote>,
    /// The resumer becomes the authority of the schedule; a pause leaves it alone.
    pub authorized_by: Option<String>,
    /// The next times, recomputed by a resume; a pause clears them.
    pub next_action_at: Option<OffsetDateTime>,
    pub next_actual_at: Option<OffsetDateTime>,
    pub updated_at: OffsetDateTime,
}

/// Whether what a schedule would start exists in its namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetCheck {
    Found,
    WorkflowMissing,
    /// The workflow exists but not the pinned version of it.
    VersionMissing,
}

/// Where a backfill is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackfillState {
    Pending,
    Running,
    Completed,
    Cancelled,
}

impl BackfillState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Running => "RUNNING",
            Self::Completed => "COMPLETED",
            Self::Cancelled => "CANCELLED",
        }
    }

    /// Whether it still has times to act on.
    #[must_use]
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Running)
    }
}

impl std::str::FromStr for BackfillState {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "PENDING" => Ok(Self::Pending),
            "RUNNING" => Ok(Self::Running),
            "COMPLETED" => Ok(Self::Completed),
            "CANCELLED" => Ok(Self::Cancelled),
            _ => Err(()),
        }
    }
}

/// A request to act on the nominal times of a past range that have no action yet (`FR-018-011`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackfillRequest {
    pub start: OffsetDateTime,
    /// Exclusive, and not after now.
    pub end: OffsetDateTime,
    /// `BUFFER_ALL` when absent.
    pub overlap: Option<Overlap>,
}

/// A backfill, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackfillRecord {
    pub id: Uuid,
    pub tenant_id: TenantId,
    pub schedule: ScheduleId,
    pub start: OffsetDateTime,
    pub end: OffsetDateTime,
    /// The last nominal time acted on (or found already acted on): a crash resumes after it.
    pub cursor: Option<OffsetDateTime>,
    pub overlap: Overlap,
    pub state: BackfillState,
    pub requested_by: String,
    /// How many times of each outcome, `ALREADY_ACTED` included.
    pub counters: BTreeMap<String, u64>,
    pub created_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
}

/// A backfill to store, with the limits it is admitted under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBackfill {
    pub record: BackfillRecord,
    pub namespace: NamespaceId,
    /// Backfills that may be active in the namespace.
    pub namespace_limit: u64,
    /// Backfills that may be active on the schedule.
    pub per_schedule_limit: u32,
}

/// A backfill with a time to act on, found by a pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueBackfill {
    pub tenant_id: TenantId,
    pub schedule: ScheduleId,
    pub id: Uuid,
}

/// How a step moved a backfill, committed in the transaction of the step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackfillProgress {
    pub id: Uuid,
    /// The nominal time the step dealt with.
    pub cursor: OffsetDateTime,
    /// The outcome to count (`STARTED`, `BUFFERED`, `ALREADY_ACTED`, ...); none for the step that
    /// finds no time left.
    pub outcome: Option<&'static str>,
    /// There is no time left: the backfill is complete.
    pub finished: bool,
    /// The backfill ends `CANCELLED` with this decision: the input of its action was refused (design 043, `FR-043-006`).
    pub cancelled: bool,
}

/// A decision of a schedule, as read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionView {
    pub nominal_at: OffsetDateTime,
    pub actual_at: Option<OffsetDateTime>,
    pub kind: ActionKind,
    pub origin: Origin,
    pub revision: u32,
    /// A closed vocabulary that only grows: a reader treats an unknown value as another outcome.
    pub outcome: String,
    pub reason: Option<String>,
    pub run_id: Option<Uuid>,
    pub backfill_id: Option<Uuid>,
    /// How many times a `COALESCED` or `MISSED_CATCHUP_WINDOW` summary stands for.
    pub summary_count: Option<u32>,
    pub summary_last_nominal_at: Option<OffsetDateTime>,
    pub decided_at: OffsetDateTime,
}

/// Where a page of decisions stopped: the instant of the decision, then the key of the action
/// (its origin and nominal time), the order the newest-first listing is kept in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionCursor {
    pub decided_at: OffsetDateTime,
    pub origin: Origin,
    pub nominal_at: OffsetDateTime,
}

impl ActionCursor {
    /// The cursor that continues after `action`.
    #[must_use]
    pub const fn after(action: &ActionView) -> Self {
        Self {
            decided_at: action.decided_at,
            origin: action.origin,
            nominal_at: action.nominal_at,
        }
    }

    /// `{decided}.{S|M}.{nominal}`, the instants in microseconds since the epoch.
    #[must_use]
    pub fn encode(&self) -> String {
        let micros = |at: OffsetDateTime| at.unix_timestamp_nanos() / 1_000;
        let origin = match self.origin {
            Origin::Spec => 'S',
            Origin::Manual => 'M',
        };
        format!(
            "{}.{origin}.{}",
            micros(self.decided_at),
            micros(self.nominal_at)
        )
    }

    /// The cursor `text` stands for, or `None` for a string this build did not hand out.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let (decided, origin, nominal) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let instant = |micros: &str| {
            let micros: i128 = micros.parse().ok()?;
            OffsetDateTime::from_unix_timestamp_nanos(micros.checked_mul(1_000)?).ok()
        };
        Some(Self {
            decided_at: instant(decided)?,
            origin: match origin {
                "S" => Origin::Spec,
                "M" => Origin::Manual,
                _ => return None,
            },
            nominal_at: instant(nominal)?,
        })
    }
}

/// The counters of a schedule and its latest decisions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScheduleActivity {
    pub counters: BTreeMap<String, u64>,
    pub recent: Vec<ActionView>,
}

/// A schedule as `describe` shows it: the record, the times it will act on next and what it has done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleDescription {
    /// The schedule as stored, except that `tracked_runs` lists only the runs that are still open when it is read.
    pub record: ScheduleRecord,
    /// `(nominal, actual)` of the next times; empty while the schedule is paused or exhausted.
    pub next: Vec<(OffsetDateTime, OffsetDateTime)>,
    pub activity: ScheduleActivity,
}

/// Storage port of the schedules. Implemented by `sagat-infra-postgres`.
pub trait ScheduleStore: Send + Sync {
    /// Whether the namespace exists in `tenant`.
    fn namespace_exists(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// Whether the workflow (and the pinned version, if any) of a target exists in the namespace.
    fn target_check(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        target: &ScheduleTarget,
    ) -> impl Future<Output = Result<TargetCheck, StoreError>> + Send;

    /// The version a target would start now (the pinned one, or the workflow's active one) and its stored document, for
    /// the check of a schedule's input at write (design 043, row 14). `None` when there is none.
    fn target_version(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        target: &ScheduleTarget,
    ) -> impl Future<
        Output = Result<Option<(sagat_domain::definition::WorkflowVersionId, Vec<u8>)>, StoreError>,
    > + Send;

    /// Stores a new schedule and its first revision with its audit record, counting it against the
    /// namespace's quota (`limit`, active and paused ones). `Conflict(ScheduleName)` when the name
    /// is taken in the namespace; `QuotaExceeded` when the namespace is full.
    fn create_schedule(
        &self,
        new: &NewSchedule,
        limit: u64,
        audit: &AuditRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// The schedule with its head revision. A deleted one is still returned (the caller decides).
    fn schedule(
        &self,
        tenant: TenantId,
        id: ScheduleId,
    ) -> impl Future<Output = Result<Option<ScheduleRecord>, StoreError>> + Send;

    /// The schedules of a namespace that have not been deleted and match `filter`, newest first (ids
    /// are time-ordered), those after `after` in that order when given. The filter does not change
    /// the order, so a page ends where the next begins whatever it is.
    fn schedules(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
        filter: &ScheduleFilter,
        after: Option<ScheduleId>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<ScheduleRecord>, StoreError>> + Send;

    /// Adds a revision and moves the head to it, with its audit record. `None` when the schedule
    /// does not exist for the tenant or was deleted; `RevisionConflict` when the head is not
    /// `expected_revision`; `Conflict(ScheduleName)` when a rename takes a name that is in use.
    fn revise_schedule(
        &self,
        revise: &Revise,
        audit: &AuditRecord,
    ) -> impl Future<Output = Result<Option<ScheduleRecord>, StoreError>> + Send;

    /// Pauses or resumes. `None` when the schedule does not exist for the tenant or was deleted.
    fn set_schedule_state(
        &self,
        change: &StateChange,
        audit: &AuditRecord,
    ) -> impl Future<Output = Result<Option<ScheduleRecord>, StoreError>> + Send;

    /// The schedules of the window's shards whose wake time has come by the database clock, the
    /// earliest first, leaving out the tenants the window excludes (those that already have their
    /// share of the pass). Only active schedules are due.
    fn due_schedules(
        &self,
        window: &crate::maintenance::Window,
    ) -> impl Future<Output = Result<Vec<DueSchedule>, StoreError>> + Send;

    /// The status of each of the given runs of a tenant (a run that is gone is absent).
    fn run_statuses(
        &self,
        tenant: TenantId,
        runs: &[Uuid],
    ) -> impl Future<Output = Result<Vec<(Uuid, sagat_domain::execution::RunStatus)>, StoreError>> + Send;

    /// How many of the actions of the schedule that are waiting are scheduled ones: the only kind that uses a remaining action
    /// up, so the only one that keeps one for itself (D2190).
    fn waiting_scheduled(
        &self,
        tenant: TenantId,
        id: ScheduleId,
    ) -> impl Future<Output = Result<u32, StoreError>> + Send;

    /// The oldest action of the schedule that is still waiting.
    fn oldest_buffered(
        &self,
        tenant: TenantId,
        id: ScheduleId,
    ) -> impl Future<Output = Result<Option<BufferedAction>, StoreError>> + Send;

    /// The bytes of a payload of the tenant (the input of a schedule), by digest.
    fn input(
        &self,
        tenant: TenantId,
        digest: &[u8; 32],
    ) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send;

    /// The slug of a namespace.
    fn namespace_slug(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
    ) -> impl Future<Output = Result<Option<String>, StoreError>> + Send;

    /// Records a decision that starts no run, with the new state of the schedule and its audit
    /// records (none, the request of a trigger-now, the conflict of a held business id), in one
    /// transaction under the fence and the compare-and-swap. A change in between, or a lost lease,
    /// is a `StateConflict` and commits nothing.
    fn record_decision(
        &self,
        decision: &ScheduleDecision,
        audits: &[&AuditRecord],
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// The oldest cancellation the schedule still owes, if any.
    fn pending_obligation(
        &self,
        tenant: TenantId,
        id: ScheduleId,
    ) -> impl Future<Output = Result<Option<Obligation>, StoreError>> + Send;

    /// Records a cancellation as paid, under the fence of the shard. Paying is idempotent (the
    /// cancel is keyed), so a lost lease costs a repeated cancel, not a second one: a stale fence is
    /// a `StateConflict` and the new owner pays again.
    fn complete_obligation(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        obligation: &Obligation,
        fence: Option<&ShardFence>,
        at: OffsetDateTime,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Forgets tracked runs that ended and pauses the schedule when asked, under the same fence.
    fn reconcile_schedule(
        &self,
        reconcile: &Reconcile,
        audit: Option<&AuditRecord>,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Asks to look at the schedule again at `at` (a waiting action is held back by an open run),
    /// or clears the request with `None`.
    fn recheck_schedule(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        expected_state_version: u64,
        at: Option<OffsetDateTime>,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Keeps a time owed after an admission refusal: the schedule tries it again at `retry_at`,
    /// under the same key, with the time and its state unchanged.
    fn defer_schedule(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        expected_state_version: u64,
        retry_at: OffsetDateTime,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Whether the control of trigger-owned schedules is open: the cron triggers were handed over and the engines have had time
    /// to learn of it ([`crate::schedule_triggers::HandoverCache::CONTROL_WAIT_SECONDS`] after the commit, by the database's
    /// clock). One row.
    fn trigger_control_open(&self) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// The cron trigger `trigger` is now: the workflow and the version in force. `None` when the trigger is gone (an
    /// older control plane dropped it) or is not a cron trigger.
    fn trigger_source(
        &self,
        tenant: TenantId,
        trigger: Uuid,
    ) -> impl Future<Output = Result<Option<crate::schedule_triggers::TriggerSource>, StoreError>> + Send;

    /// The run the tick `epoch` of `trigger` already started under feature 004's key, if one did (the legacy cron
    /// pass, or this pass before a crash): what makes the second pass to reach a tick record `ALREADY_ACTED`.
    fn tick_run(
        &self,
        tenant: TenantId,
        trigger: Uuid,
        nominal: OffsetDateTime,
    ) -> impl Future<Output = Result<Option<Uuid>, StoreError>> + Send;

    /// Removes the schedule of a trigger that is gone, as a tombstone, under the fence and the compare-and-swap of a
    /// step of the pass. `StateConflict` when either no longer holds.
    fn remove_trigger_schedule(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        expected_state_version: u64,
        fence: Option<&ShardFence>,
        now: OffsetDateTime,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Deletes: the schedule stays as a tombstone, its name is free, its waiting actions become
    /// `DROPPED_DELETED`, its runs are untouched. `false` when there was nothing to delete.
    /// `RevisionConflict` when `expected_revision` is given and the head is another one.
    fn delete_schedule(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        expected_revision: Option<u32>,
        now: OffsetDateTime,
        audit: &AuditRecord,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// The action a manual request (trigger-now) made, if the key was used before. A request that
    /// differs from the first one is `IdempotencyKeyReused`.
    fn trigger_replay(
        &self,
        tenant: TenantId,
        idempotency: &crate::definitions::Idempotency,
    ) -> impl Future<Output = Result<Option<ActionView>, StoreError>> + Send;

    /// Stores a backfill with its audit record. `MissingReference` when the schedule is not there or
    /// was deleted; `QuotaExceeded` when the schedule or the namespace has its backfills running.
    fn create_backfill(
        &self,
        new: &NewBackfill,
        audit: &AuditRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Whether the schedule already has an action for the nominal time of that origin.
    fn action_exists(
        &self,
        tenant: TenantId,
        schedule: ScheduleId,
        origin: Origin,
        nominal_at: OffsetDateTime,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// The backfills of a schedule, newest first (at most 100).
    fn backfills(
        &self,
        tenant: TenantId,
        schedule: ScheduleId,
    ) -> impl Future<Output = Result<Vec<BackfillRecord>, StoreError>> + Send;

    /// One backfill of a schedule.
    fn backfill(
        &self,
        tenant: TenantId,
        schedule: ScheduleId,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<BackfillRecord>, StoreError>> + Send;

    /// Stops a backfill that is still active (the audit record is written only then); one that has
    /// ended is returned as it is. `None` when there is no such backfill.
    fn cancel_backfill(
        &self,
        tenant: TenantId,
        schedule: ScheduleId,
        id: Uuid,
        now: OffsetDateTime,
        audit: &AuditRecord,
    ) -> impl Future<Output = Result<Option<BackfillRecord>, StoreError>> + Send;

    /// The active backfills of schedules in the given shards, the oldest first.
    fn due_backfills(
        &self,
        shards: &[sagat_domain::sharding::Shard],
        limit: u32,
    ) -> impl Future<Output = Result<Vec<DueBackfill>, StoreError>> + Send;

    /// What a schedule has done: its counters and its `recent` latest decisions, newest first.
    fn activity(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        recent: u32,
    ) -> impl Future<Output = Result<ScheduleActivity, StoreError>> + Send;

    /// The decisions of a schedule, newest first, optionally of one outcome, after `after`.
    fn actions(
        &self,
        tenant: TenantId,
        id: ScheduleId,
        outcome: Option<Outcome>,
        after: Option<ActionCursor>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<ActionView>, StoreError>> + Send;
}

// --- the service --------------------------------------------------------------------------------

/// Largest input of a schedule by default; 256 KiB is the hard ceiling of a run input.
pub const MAX_INPUT_BYTES: usize = 64 * 1024;

/// What a caller writes to create or replace a schedule.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleWrite<I = Value> {
    pub name: ScheduleName,
    pub spec: ScheduleSpec,
    pub policies: Policies,
    pub target: ScheduleTarget,
    /// Creation requires an object. Only an update may reuse the current revision's input.
    pub input: I,
    /// Create or leave the schedule paused: it acts on no time until it is resumed.
    pub paused: bool,
    pub note: Option<Note>,
    pub remaining_actions: Option<RemainingActions>,
}

/// The first nominal time after `after` and the instant it is acted on (jitter included). The
/// jitter is the digest of the schedule and the nominal time, bounded by the gap to the next nominal
/// time, so every engine process computes the same instant.
///
/// # Errors
/// [`CalendarFailure`] when the spec cannot be evaluated.
pub fn next_times<K: ScheduleCalendar>(
    calendar: &K,
    id: ScheduleId,
    spec: &ScheduleSpec,
    after: OffsetDateTime,
) -> Result<(Option<OffsetDateTime>, Option<OffsetDateTime>), CalendarFailure> {
    let Some(nominal) = calendar.next_after(spec, after)? else {
        return Ok((None, None));
    };
    let gap_ms = calendar
        .next_after(spec, nominal)?
        .and_then(|following| u64::try_from((following - nominal).whole_milliseconds()).ok());
    Ok((Some(nominal), actual_instant(id, spec, nominal, gap_ms)))
}

/// The instant `nominal` is acted on: the jitter of the schedule and the time, bounded by the gap to
/// the next nominal time.
fn actual_instant(
    id: ScheduleId,
    spec: &ScheduleSpec,
    nominal: OffsetDateTime,
    gap_ms: Option<u64>,
) -> Option<OffsetDateTime> {
    let digest: [u8; 32] = Sha256::digest(jitter_seed(id.as_uuid(), nominal)).into();
    let offset = jitter_offset_ms(&digest, spec.jitter_ms(), gap_ms);
    actual_time(nominal, offset, spec.end_at())
}

/// The next `count` times after `after` as `(nominal, actual)`. A time whose jitter would pass the
/// end of the spec is not acted on and is left out.
///
/// # Errors
/// [`CalendarFailure`] when the spec cannot be evaluated.
pub fn upcoming<K: ScheduleCalendar>(
    calendar: &K,
    id: ScheduleId,
    spec: &ScheduleSpec,
    after: OffsetDateTime,
    count: usize,
) -> Result<Vec<(OffsetDateTime, OffsetDateTime)>, CalendarFailure> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let nominals = calendar.occurrences(spec, after, None, count + 1)?;
    Ok(nominals
        .iter()
        .take(count)
        .enumerate()
        .filter_map(|(i, &nominal)| {
            let gap_ms = nominals.get(i + 1).and_then(|following| {
                u64::try_from((*following - nominal).whole_milliseconds()).ok()
            });
            actual_instant(id, spec, nominal, gap_ms).map(|actual| (nominal, actual))
        })
        .collect())
}

fn invalid(reason: &'static str, field: &str) -> AppError {
    AppError::InvalidSchedule {
        reason,
        field: Some(field.to_owned()),
    }
}

fn calendar_error(error: CalendarFailure) -> AppError {
    match error {
        CalendarFailure::TimeZone => invalid("SCHEDULE_ZONE_UNKNOWN", "/spec/timezone"),
        CalendarFailure::Cron => invalid("SCHEDULE_SPEC_INVALID", "/spec/cron"),
        CalendarFailure::NeverFires => invalid("SCHEDULE_NEVER_FIRES", "/spec"),
        CalendarFailure::TooFrequent => invalid("SCHEDULE_TOO_FREQUENT", "/spec"),
        CalendarFailure::LimitTooLarge => {
            AppError::NotAllowed("too many occurrences were asked for at once")
        }
    }
}

/// Whether `schema` declares `name` as a top-level property whose `type` is or includes `"string"` (D043-008). The
/// declaration is read as the validator applies the schema: through the root's local `$ref`s and the members of its
/// `allOf`, and the property's own, so a field declared through a reference is declared (correctness review of
/// 2026-11-15, Major 3). Called only on a schema the gate accepted, whose references are local and acyclic; the
/// number of schemas it reads is bounded all the same.
fn declares_string(schema: &[u8], name: &str) -> bool {
    let Ok(root) = serde_json::from_slice::<Value>(schema) else {
        return false;
    };
    let mut budget = DECLARATION_READS;
    applied(&root, &root, &mut budget).into_iter().any(|node| {
        node.get("properties")
            .and_then(|properties| properties.get(name))
            .is_some_and(|property| {
                applied(&root, property, &mut budget)
                    .into_iter()
                    .any(|node| match node.get("type") {
                        Some(Value::String(kind)) => kind == "string",
                        Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind == "string"),
                        _ => false,
                    })
            })
    })
}

/// The most schemas [`declares_string`] reads.
const DECLARATION_READS: usize = 256;

/// The schemas that apply wherever `node` does, in its document `root`: `node`, its `$ref` target, and the members of
/// its `allOf`, followed down while `budget` lasts.
fn applied<'a>(root: &'a Value, node: &'a Value, budget: &mut usize) -> Vec<&'a Value> {
    let mut out = Vec::new();
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        out.push(node);
        if let Some(Value::String(reference)) = node.get("$ref")
            && let Some(target) = local_target(root, reference)
        {
            pending.push(target);
        }
        if let Some(Value::Array(members)) = node.get("allOf") {
            pending.extend(members.iter());
        }
    }
    out
}

/// The schema a local `$ref` (`#/...`, `~` and `%` escapes decoded) names in `root`.
fn local_target<'a>(root: &'a Value, reference: &str) -> Option<&'a Value> {
    let pointer = reference.strip_prefix('#')?;
    let mut bytes = Vec::with_capacity(pointer.len());
    let raw = pointer.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' {
            let hex = std::str::from_utf8(raw.get(i + 1..i + 3)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    let decoded = String::from_utf8(bytes).ok()?;
    if decoded.is_empty() {
        return Some(root);
    }
    root.pointer(&decoded)
}

enum InputSource<'a> {
    Supplied(&'a Value),
    Retained(&'a ScheduleRecord),
}

/// The input as the payload that is stored: an object of at most [`MAX_INPUT_BYTES`].
fn stored_input(input: &Value) -> Result<StoredInput, AppError> {
    if !input.is_object() {
        return Err(invalid("SCHEDULE_INPUT_INVALID", "/action/input"));
    }
    let bytes = serde_json::to_vec(input)
        .map_err(|_| invalid("SCHEDULE_INPUT_INVALID", "/action/input"))?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(AppError::PayloadTooLarge(
            "the input of a schedule is at most 64 KiB",
        ));
    }
    Ok(StoredInput {
        digest: Sha256::digest(&bytes).into(),
        bytes,
    })
}

/// What a caller sends to create or replace a schedule, before it is checked against the ceilings.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleDocument {
    pub name: String,
    pub spec: Value,
    /// Absent: every policy takes its default.
    pub policies: Option<Value>,
    /// The target (`workflowId`, ...) with the `input` of the runs.
    pub action: Value,
    pub paused: bool,
    pub note: Option<String>,
    pub remaining_actions: Option<u32>,
}

/// The JSON pointer of a dotted codec path: `spec.calendars[0].hour` is `/spec/calendars/0/hour`.
fn pointer(path: &str) -> String {
    let mut out = String::from("/");
    for c in path.chars() {
        match c {
            '.' | '[' => out.push('/'),
            ']' => {}
            other => out.push(other),
        }
    }
    out
}

fn codec_error(error: &CodecError) -> AppError {
    invalid("SCHEDULE_SPEC_INVALID", &pointer(&error.path))
}

/// Decodes a document against `ceilings`.
///
/// # Errors
/// [`AppError::InvalidSchedule`] naming the field as a JSON pointer.
pub fn decode_document(
    document: ScheduleDocument,
    ceilings: &Ceilings,
) -> Result<ScheduleWrite, AppError> {
    decode_write(document, ceilings, |action| {
        action
            .remove("input")
            .ok_or_else(|| invalid("SCHEDULE_INPUT_INVALID", "/action/input"))
    })
}

/// Only an explicit retention request may omit input. A JSON null is still a supplied value.
pub(crate) fn decode_update(
    document: ScheduleDocument,
    ceilings: &Ceilings,
) -> Result<ScheduleWrite<Option<Value>>, AppError> {
    decode_write(document, ceilings, |action| {
        match (action.remove("keepInput"), action.remove("input")) {
            (Some(Value::Bool(true)), None) => Ok(None),
            (None, Some(input)) => Ok(Some(input)),
            (None, None) => Err(invalid("SCHEDULE_INPUT_INVALID", "/action/input")),
            _ => Err(invalid("SCHEDULE_SPEC_INVALID", "/action/keepInput")),
        }
    })
}

fn decode_write<I>(
    document: ScheduleDocument,
    ceilings: &Ceilings,
    input_of: impl FnOnce(&mut serde_json::Map<String, Value>) -> Result<I, AppError>,
) -> Result<ScheduleWrite<I>, AppError> {
    let name =
        ScheduleName::new(&document.name).map_err(|_| invalid("SCHEDULE_SPEC_INVALID", "/name"))?;
    let spec = spec_from_json(&document.spec, ceilings).map_err(|e| codec_error(&e))?;
    let policies = policies_from_json(&document.policies.unwrap_or_else(|| json!({})), ceilings)
        .map_err(|e| codec_error(&e))?;
    let Value::Object(mut action) = document.action else {
        return Err(invalid("SCHEDULE_SPEC_INVALID", "/action"));
    };
    let input = input_of(&mut action)?;
    let target = target_from_json(&Value::Object(action)).map_err(|e| codec_error(&e))?;
    let note = document
        .note
        .as_deref()
        .map(Note::new)
        .transpose()
        .map_err(|_| invalid("SCHEDULE_SPEC_INVALID", "/note"))?;
    let remaining_actions = document
        .remaining_actions
        .map(RemainingActions::new)
        .transpose()
        .map_err(|_| invalid("SCHEDULE_SPEC_INVALID", "/remainingActions"))?;
    Ok(ScheduleWrite {
        name,
        spec,
        policies,
        target,
        input,
        paused: document.paused,
        note,
        remaining_actions,
    })
}

/// Administers schedules: who may do what, what a write is checked against, and what the next time
/// of a schedule is. The pass that acts on those times is the scheduler's.
pub struct ScheduleService<S, K, C> {
    store: S,
    calendar: K,
    clock: C,
    ceilings: Ceilings,
    /// Checks a schedule's input at write against the version it targets (design 043, row 14). The check at action time
    /// is the authority (D043-008); without this one a write is checked only there (D043-125).
    run_inputs: Option<(
        Arc<crate::run_input::RunInputGate>,
        crate::execution::DefinitionCache,
    )>,
}

impl<S, K, C> ScheduleService<S, K, C>
where
    S: ScheduleStore + QuotaLookup,
    K: ScheduleCalendar,
    C: Clock,
{
    #[must_use]
    pub fn new(store: S, calendar: K, clock: C, ceilings: Ceilings) -> Self {
        Self {
            store,
            calendar,
            clock,
            ceilings: ceilings.clamped(),
            run_inputs: None,
        }
    }

    /// Checks the input of every write against the version its target names, through `gate`, parsing the version with
    /// `definitions` (design 043, row 14).
    #[must_use]
    pub fn with_run_inputs(
        mut self,
        gate: Arc<crate::run_input::RunInputGate>,
        definitions: crate::execution::DefinitionCache,
    ) -> Self {
        self.run_inputs = Some((gate, definitions));
        self
    }

    /// The ceilings a document is decoded against.
    #[must_use]
    pub const fn ceilings(&self) -> &Ceilings {
        &self.ceilings
    }

    fn next_times(
        &self,
        id: ScheduleId,
        spec: &ScheduleSpec,
        after: OffsetDateTime,
    ) -> Result<(Option<OffsetDateTime>, Option<OffsetDateTime>), AppError> {
        next_times(&self.calendar, id, spec, after).map_err(calendar_error)
    }

    /// Everything a write is checked against before anything is stored.
    async fn check(
        &self,
        principal: &Principal,
        namespace: NamespaceId,
        target: &ScheduleTarget,
        spec: &ScheduleSpec,
        source: InputSource<'_>,
        now: OffsetDateTime,
    ) -> Result<StoredInput, AppError> {
        if !self
            .store
            .namespace_exists(principal.tenant_id(), namespace)
            .await?
        {
            return Err(AppError::NotFound);
        }
        match self
            .store
            .target_check(principal.tenant_id(), namespace, target)
            .await?
        {
            TargetCheck::Found => {}
            TargetCheck::WorkflowMissing => {
                return Err(invalid("SCHEDULE_SPEC_INVALID", "/action/workflowId"));
            }
            TargetCheck::VersionMissing => {
                return Err(invalid("SCHEDULE_SPEC_INVALID", "/action/versionId"));
            }
        }
        self.calendar
            .validate(spec, now, &self.ceilings)
            .map_err(calendar_error)?;
        let stored = match source {
            InputSource::Supplied(value) => stored_input(value)?,
            InputSource::Retained(current) => self.retained_input(current, target).await?,
        };
        // Classify the generated nominal time first. Only the caller's own input can
        // identify a failing property or validation rule in the response.
        self.check_input(principal, namespace, target, spec, &stored, now)
            .await
            .map_err(|error| match (&source, error) {
                (
                    InputSource::Retained(_),
                    AppError::InvalidRunInput {
                        reason: "SCHEDULE_INPUT_INVALID",
                        ..
                    },
                ) => AppError::InvalidRunInput {
                    reason: "SCHEDULE_INPUT_INVALID",
                    field: Some("/action/input".to_owned()),
                    rule: Some("other"),
                },
                (_, error) => error,
            })?;
        Ok(stored)
    }

    /// Design 043, row 14: the input is checked against the version the target names now, with `nominalTimeField` filled
    /// as an action fills it; `nominalTimeField` must be a declared top-level string property when the version has an
    /// `inputSchema` (`NOMINAL_TIME_FIELD_INVALID`, D043-008). The pointer of a refusal is under `/action/input`.
    async fn check_input(
        &self,
        principal: &Principal,
        namespace: NamespaceId,
        target: &ScheduleTarget,
        spec: &ScheduleSpec,
        stored: &StoredInput,
        now: OffsetDateTime,
    ) -> Result<(), AppError> {
        let Some((gate, definitions)) = &self.run_inputs else {
            return Ok(());
        };
        let Some((version, document)) = self
            .store
            .target_version(principal.tenant_id(), namespace, target)
            .await?
        else {
            // a workflow with no published version yet: the action is checked when it acts (D043-008)
            return Ok(());
        };
        let definition = definitions
            .get_or_parse(version, &document)
            .map_err(|error| {
                tracing::error!(%error, %version, "a stored version no longer parses");
                AppError::Internal
            })?;
        let Some(schema) = definition.input_schema() else {
            return Ok(());
        };
        let field = target.nominal_time_field();
        // the next nominal time, as the first action will fill it (D043-008): the instant of the write would refuse a
        // time-shaped `pattern` that every action passes (correctness review of 2026-11-15, Major 3)
        let nominal = self
            .calendar
            .next_after(spec, now)
            .map_err(calendar_error)?
            .unwrap_or(now);
        let input =
            crate::schedule_firing::with_nominal_time(stored.bytes.clone(), field, nominal)?;
        let checked = gate
            .check(
                principal.tenant_id(),
                version,
                &definition,
                input,
                crate::run_input::Creator::Schedule,
                FieldPolicy::Show,
            )
            .await;
        match checked {
            // the field is a declared string property of a schema the gate accepted (018's contract)
            Ok(_) => match field {
                Some(field) if !declares_string(schema.bytes(), field) => Err(invalid(
                    "NOMINAL_TIME_FIELD_INVALID",
                    "/action/nominalTimeField",
                )),
                _ => Ok(()),
            },
            Err(crate::run_input::InputRefusal::Invalid { field: at, rule }) => {
                let pointer = if at == "/" {
                    "/action/input".to_owned()
                } else {
                    format!("/action/input{at}")
                };
                let nominal =
                    field.map(|name| format!("/{}", name.replace('~', "~0").replace('/', "~1")));
                if nominal.as_deref() == Some(at.as_str()) {
                    return Err(invalid(
                        "NOMINAL_TIME_FIELD_INVALID",
                        "/action/nominalTimeField",
                    ));
                }
                Err(AppError::InvalidRunInput {
                    reason: "SCHEDULE_INPUT_INVALID",
                    field: Some(pointer),
                    rule: Some(rule.as_str()),
                })
            }
            Err(refusal) => Err(refusal.into()),
        }
    }

    fn audit(
        principal: &Principal,
        action: AuditAction,
        id: ScheduleId,
        reason: &str,
        ctx: &RequestContext,
        now: OffsetDateTime,
    ) -> AuditRecord {
        AuditRecord::by(
            principal,
            action,
            ResourceType::Schedule,
            id.to_string(),
            ctx.trace_id.clone(),
            now,
        )
        .with_reason(reason)
    }

    /// Creates a schedule. The caller becomes the subject whose `run:start` every action is checked
    /// against.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:write` and `run:start`; [`AppError::NotFound`] for a
    /// namespace that is not the tenant's; [`AppError::InvalidSchedule`] for a workflow that is not
    /// there, a spec the calendar refuses or an input that is not an object;
    /// [`AppError::PayloadTooLarge`]; [`AppError::Conflict`] for a name in use;
    /// [`AppError::QuotaExceeded`] for a full namespace.
    pub async fn create(
        &self,
        principal: &Principal,
        namespace: NamespaceId,
        write: ScheduleWrite,
        ctx: &RequestContext,
    ) -> Result<ScheduleRecord, AppError> {
        principal.authorize(Permission::ScheduleWrite)?;
        principal.authorize(Permission::RunStart)?;
        authorize_cancelling(principal, write.policies.overlap())?;
        if crate::schedule_triggers::is_reserved_name(write.name.as_str()) {
            return Err(invalid("SCHEDULE_NAME_RESERVED", "/name"));
        }
        let now = self.clock.now();
        let input = self
            .check(
                principal,
                namespace,
                &write.target,
                &write.spec,
                InputSource::Supplied(&write.input),
                now,
            )
            .await?;
        let id = ScheduleId::generate();
        let state = if write.paused {
            ScheduleState::Paused
        } else {
            ScheduleState::Active
        };
        let (next_action_at, next_actual_at) = if write.paused {
            (None, None)
        } else {
            self.next_times(id, &write.spec, now)?
        };
        let subject = principal.subject().as_str().to_owned();
        let record = ScheduleRecord {
            id,
            tenant_id: principal.tenant_id(),
            namespace_id: namespace,
            name: write.name,
            origin: ScheduleOrigin::Api,
            trigger_id: None,
            state,
            revision: 1,
            state_version: 1,
            spec: write.spec,
            policies: write.policies,
            target: write.target,
            input_digest: Some(input.digest),
            note_by: write.note.as_ref().map(|_| subject.clone()),
            note_at: write.note.as_ref().map(|_| now),
            note: write.note.map(|n| n.as_str().to_owned()),
            authorized_by: subject,
            remaining_actions: write.remaining_actions.map(RemainingActions::get),
            next_action_at,
            next_actual_at,
            retry_at: None,
            recheck_at: None,
            recovery: None,
            tracked_runs: Vec::new(),
            buffered: 0,
            created_at: now,
            updated_at: now,
        };
        let limit = self
            .store
            .effective_limit(
                principal.tenant_id(),
                Some(namespace),
                QuotaResource::Schedules,
            )
            .await?;
        let audit = Self::audit(
            principal,
            AuditAction::ScheduleCreated,
            id,
            "schedule created",
            ctx,
            now,
        );
        self.store
            .create_schedule(
                &NewSchedule {
                    record: record.clone(),
                    input: Some(input),
                    request_id: None,
                },
                limit,
                &audit,
            )
            .await?;
        Ok(record)
    }

    /// Reads a schedule. A deleted one, another tenant's and one that never existed are all
    /// [`AppError::NotFound`].
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:read`; [`AppError::NotFound`].
    pub async fn get(
        &self,
        principal: &Principal,
        id: ScheduleId,
    ) -> Result<ScheduleRecord, AppError> {
        principal.authorize(Permission::ScheduleRead)?;
        self.load(principal, id).await
    }

    /// A schedule with the next `next` times it will act on and its `recent` latest decisions.
    ///
    /// # Errors
    /// As [`Self::get`]; [`AppError::InvalidSchedule`] when the stored spec can no longer be evaluated.
    pub async fn describe(
        &self,
        principal: &Principal,
        id: ScheduleId,
        next: u32,
        recent: u32,
    ) -> Result<ScheduleDescription, AppError> {
        principal.authorize(Permission::ScheduleRead)?;
        let mut record = self.load(principal, id).await?;
        // The schedule forgets a run that ended at its next step (a paused one takes none until it is resumed), as the firing
        // already treats an ended run as closed; a description that listed it would call a finished run open.
        if !record.tracked_runs.is_empty() {
            let statuses = self
                .store
                .run_statuses(record.tenant_id, &record.tracked_runs)
                .await?;
            record.tracked_runs.retain(|run| {
                statuses
                    .iter()
                    .any(|(known, status)| known == run && !status.is_terminal())
            });
        }
        let now = self.clock.now();
        let next = if record.state == ScheduleState::Active {
            upcoming(
                &self.calendar,
                record.id,
                &record.spec,
                now,
                usize::try_from(next.min(100)).unwrap_or(0),
            )
            .map_err(calendar_error)?
        } else {
            Vec::new()
        };
        let activity = self
            .store
            .activity(principal.tenant_id(), id, recent.min(100))
            .await?;
        Ok(ScheduleDescription {
            record,
            next,
            activity,
        })
    }

    /// The decisions a schedule has made, newest first, a page after `after`, optionally of one
    /// outcome.
    ///
    /// # Errors
    /// As [`Self::get`].
    pub async fn actions(
        &self,
        principal: &Principal,
        id: ScheduleId,
        outcome: Option<Outcome>,
        after: Option<ActionCursor>,
        limit: u32,
    ) -> Result<Vec<ActionView>, AppError> {
        principal.authorize(Permission::ScheduleRead)?;
        // a schedule of another tenant is as absent as one that never existed
        self.load(principal, id).await?;
        Ok(self
            .store
            .actions(
                principal.tenant_id(),
                id,
                outcome,
                after,
                limit.clamp(1, 201),
            )
            .await?)
    }

    /// The namespace a schedule is in. The route has already admitted the caller to a namespace;
    /// this is what it compares with, so a schedule of another namespace is as absent as one of
    /// another tenant.
    ///
    /// # Errors
    /// [`AppError::NotFound`].
    pub async fn namespace_of(
        &self,
        principal: &Principal,
        id: ScheduleId,
    ) -> Result<NamespaceId, AppError> {
        Ok(self.load(principal, id).await?.namespace_id)
    }

    /// A trigger-owned schedule is paused, resumed, triggered and backfilled only once the operator has handed the cron
    /// triggers over (`FR-018-017`): until then the legacy cron pass fires them and ignores a pause. Read from the
    /// database, one row, only for a schedule a trigger owns; anything but `HANDED_OVER` refuses.
    async fn require_handover(&self, record: &ScheduleRecord) -> Result<(), AppError> {
        require_handover(&self.store, record).await
    }

    async fn load(
        &self,
        principal: &Principal,
        id: ScheduleId,
    ) -> Result<ScheduleRecord, AppError> {
        match self.store.schedule(principal.tenant_id(), id).await? {
            Some(record) if record.state != ScheduleState::Deleted => Ok(record),
            Some(_) | None => Err(AppError::NotFound),
        }
    }

    /// Whether the control of the schedules of cron triggers is open (D2046, D2053): the triggers were handed over and the
    /// engines have had time to learn of it. What the Studio asks before it offers pause, resume and run now; the refusal
    /// `SCHEDULE_TRIGGER_HANDOVER_PENDING` stays the authority.
    ///
    /// # Errors
    /// [`AppError::Unavailable`] or [`AppError::Internal`] when the store fails.
    pub async fn trigger_control_open(&self) -> Result<bool, AppError> {
        Ok(self.store.trigger_control_open().await?)
    }

    /// The schedules of a namespace, newest first, those after `after` in that order.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:read`; [`AppError::NotFound`] for a namespace that
    /// is not the tenant's.
    pub async fn list(
        &self,
        principal: &Principal,
        namespace: NamespaceId,
        filter: &ScheduleFilter,
        after: Option<ScheduleId>,
        limit: u32,
    ) -> Result<Vec<ScheduleRecord>, AppError> {
        principal.authorize(Permission::ScheduleRead)?;
        if !self
            .store
            .namespace_exists(principal.tenant_id(), namespace)
            .await?
        {
            return Err(AppError::NotFound);
        }
        Ok(self
            .store
            .schedules(
                principal.tenant_id(),
                namespace,
                filter,
                after,
                limit.clamp(1, 200),
            )
            .await?)
    }

    /// Reuse only the payload referenced by the authorised revision. The store checks the
    /// revision again under lock when committing the update.
    async fn retained_input(
        &self,
        current: &ScheduleRecord,
        target: &ScheduleTarget,
    ) -> Result<StoredInput, AppError> {
        if current.target.workflow() != target.workflow()
            || current.target.version() != target.version()
            || current.target.nominal_time_field() != target.nominal_time_field()
        {
            return Err(invalid("SCHEDULE_SPEC_INVALID", "/action/keepInput"));
        }
        let digest = current.input_digest.ok_or(AppError::Internal)?;
        let bytes = self
            .store
            .input(current.tenant_id, &digest)
            .await?
            .ok_or(AppError::Internal)?;
        if Sha256::digest(&bytes).as_slice() != digest.as_slice() {
            return Err(AppError::Internal);
        }
        Ok(StoredInput { bytes, digest })
    }

    /// Replaces a schedule with a new revision. The next time is the first one after the update; the
    /// updater becomes the authority of the schedule.
    ///
    /// # Errors
    /// As [`Self::create`], plus [`AppError::RevisionConflict`] when the head is not
    /// `expected_revision` and [`AppError::ScheduleConflict`] for a schedule a cron trigger owns.
    pub async fn update(
        &self,
        principal: &Principal,
        id: ScheduleId,
        write: ScheduleWrite<impl Into<Option<Value>>>,
        expected_revision: u32,
        ctx: &RequestContext,
    ) -> Result<ScheduleRecord, AppError> {
        principal.authorize(Permission::ScheduleWrite)?;
        principal.authorize(Permission::RunStart)?;
        authorize_cancelling(principal, write.policies.overlap())?;
        let current = self.load(principal, id).await?;
        if current.origin == ScheduleOrigin::Trigger {
            return Err(AppError::ScheduleConflict {
                reason: "SCHEDULE_TRIGGER_OWNED",
            });
        }
        // a schedule made before the names were reserved keeps its name and stays editable; it cannot be renamed to one (D2078)
        if write.name.as_str() != current.name.as_str()
            && crate::schedule_triggers::is_reserved_name(write.name.as_str())
        {
            return Err(invalid("SCHEDULE_NAME_RESERVED", "/name"));
        }
        if current.revision != expected_revision {
            return Err(AppError::RevisionConflict {
                current: u64::from(current.revision),
            });
        }
        let replacement = write.input.into();
        let source = match &replacement {
            Some(value) => InputSource::Supplied(value),
            None => InputSource::Retained(&current),
        };
        let now = self.clock.now();
        let input = self
            .check(
                principal,
                current.namespace_id,
                &write.target,
                &write.spec,
                source,
                now,
            )
            .await?;
        let state = if write.paused {
            ScheduleState::Paused
        } else {
            ScheduleState::Active
        };
        let (next_action_at, next_actual_at) = if write.paused {
            (None, None)
        } else {
            self.next_times(id, &write.spec, now)?
        };
        let mut desired = current;
        desired.name = write.name;
        desired.revision = expected_revision.saturating_add(1);
        desired.state = state;
        desired.spec = write.spec;
        desired.policies = write.policies;
        desired.target = write.target;
        desired.input_digest = Some(input.digest);
        desired.authorized_by = principal.subject().as_str().to_owned();
        desired.remaining_actions = write.remaining_actions.map(RemainingActions::get);
        desired.next_action_at = next_action_at;
        desired.next_actual_at = next_actual_at;
        desired.updated_at = now;
        let audit = Self::audit(
            principal,
            AuditAction::ScheduleUpdated,
            id,
            "schedule updated",
            ctx,
            now,
        );
        self.store
            .revise_schedule(
                &Revise {
                    record: desired,
                    expected_revision,
                    input: replacement.map(|_| input),
                    request_id: None,
                },
                &audit,
            )
            .await?
            .ok_or(AppError::NotFound)
    }

    /// Deletes a schedule: a tombstone that frees the name; its runs are left alone.
    ///
    /// # Errors
    /// [`AppError::Forbidden`]; [`AppError::NotFound`]; [`AppError::ScheduleConflict`] for a schedule
    /// a cron trigger owns.
    pub async fn delete(
        &self,
        principal: &Principal,
        id: ScheduleId,
        expected_revision: Option<u32>,
        ctx: &RequestContext,
    ) -> Result<(), AppError> {
        principal.authorize(Permission::ScheduleWrite)?;
        principal.authorize(Permission::RunStart)?;
        let current = self.load(principal, id).await?;
        if current.origin == ScheduleOrigin::Trigger {
            return Err(AppError::ScheduleConflict {
                reason: "SCHEDULE_TRIGGER_OWNED",
            });
        }
        let now = self.clock.now();
        let audit = Self::audit(
            principal,
            AuditAction::ScheduleDeleted,
            id,
            "schedule deleted",
            ctx,
            now,
        );
        if self
            .store
            .delete_schedule(principal.tenant_id(), id, expected_revision, now, &audit)
            .await?
        {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// Pauses a schedule with a note. No time is acted on while it is paused, and none is caught up
    /// afterwards.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:operate`; [`AppError::NotFound`];
    /// [`AppError::InvalidSchedule`] for an empty note; [`AppError::ScheduleConflict`] for a schedule
    /// a cron trigger owns before the trigger handover.
    pub async fn pause(
        &self,
        principal: &Principal,
        id: ScheduleId,
        note: Note,
        ctx: &RequestContext,
    ) -> Result<ScheduleRecord, AppError> {
        principal.authorize(Permission::ScheduleOperate)?;
        self.set_state(principal, id, ScheduleState::Paused, note, ctx)
            .await
    }

    /// Resumes a schedule. The caller becomes its authority, and it continues from the first time
    /// after the resume.
    ///
    /// # Errors
    /// As [`Self::pause`], and [`AppError::Forbidden`] without `run:start`.
    pub async fn resume(
        &self,
        principal: &Principal,
        id: ScheduleId,
        note: Note,
        ctx: &RequestContext,
    ) -> Result<ScheduleRecord, AppError> {
        principal.authorize(Permission::ScheduleOperate)?;
        principal.authorize(Permission::RunStart)?;
        self.set_state(principal, id, ScheduleState::Active, note, ctx)
            .await
    }

    async fn set_state(
        &self,
        principal: &Principal,
        id: ScheduleId,
        state: ScheduleState,
        note: Note,
        ctx: &RequestContext,
    ) -> Result<ScheduleRecord, AppError> {
        if note.as_str().is_empty() {
            return Err(invalid("SCHEDULE_SPEC_INVALID", "/note"));
        }
        let current = self.load(principal, id).await?;
        // trigger-owned schedules answer to the legacy cron pass until the operator hands over
        self.require_handover(&current).await?;
        let now = self.clock.now();
        let resuming = state == ScheduleState::Active;
        if resuming {
            authorize_cancelling(principal, current.policies.overlap())?;
        }
        let (next_action_at, next_actual_at) = if resuming {
            self.next_times(id, &current.spec, now)?
        } else {
            (None, None)
        };
        let subject = principal.subject().as_str().to_owned();
        let (action, text) = if resuming {
            (AuditAction::ScheduleResumed, "schedule resumed")
        } else {
            (AuditAction::SchedulePaused, "schedule paused")
        };
        let audit = Self::audit(principal, action, id, text, ctx, now);
        self.store
            .set_schedule_state(
                &StateChange {
                    tenant_id: principal.tenant_id(),
                    id,
                    state,
                    note: Some(StateNote {
                        text: note.as_str().to_owned(),
                        by: subject.clone(),
                        at: now,
                    }),
                    // the authority of a trigger-owned schedule is the engine's, whoever resumes it
                    authorized_by: (resuming && current.origin != ScheduleOrigin::Trigger)
                        .then_some(subject),
                    next_action_at,
                    next_actual_at,
                    updated_at: now,
                },
                &audit,
            )
            .await?
            .ok_or(AppError::NotFound)
    }

    /// Asks to act on the nominal times of a past range that have no action yet, one at a time and
    /// under an overlap rule of its own (`BUFFER_ALL` by default). The caller is whose authority the
    /// runs are started under. A schedule runs one backfill at a time and a namespace the number its
    /// `schedule_backfills` quota says.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:operate` and `run:start`; [`AppError::NotFound`];
    /// [`AppError::ScheduleConflict`] for a schedule a cron trigger owns;
    /// [`AppError::InvalidSchedule`] with `BACKFILL_RANGE_INVALID` or `BACKFILL_LIMIT`;
    /// [`AppError::QuotaExceeded`].
    pub async fn create_backfill(
        &self,
        principal: &Principal,
        id: ScheduleId,
        request: &BackfillRequest,
        ctx: &RequestContext,
    ) -> Result<BackfillRecord, AppError> {
        principal.authorize(Permission::ScheduleOperate)?;
        principal.authorize(Permission::RunStart)?;
        if let Some(overlap) = request.overlap {
            authorize_cancelling(principal, overlap)?;
        }
        let schedule = self.load(principal, id).await?;
        self.require_handover(&schedule).await?;
        let now = self.clock.now();
        if request.start >= request.end || request.end > now {
            return Err(invalid("BACKFILL_RANGE_INVALID", "/end"));
        }
        // the range holds its start and not its end
        let times = self
            .calendar
            .occurrences(
                &schedule.spec,
                request.start - time::Duration::milliseconds(1),
                Some(request.end - time::Duration::milliseconds(1)),
                MAX_BACKFILL_ACTIONS + 1,
            )
            .map_err(calendar_error)?;
        if times.len() > MAX_BACKFILL_ACTIONS {
            return Err(invalid("BACKFILL_LIMIT", "/start"));
        }
        let namespace_limit = self
            .store
            .effective_limit(
                principal.tenant_id(),
                Some(schedule.namespace_id),
                QuotaResource::ScheduleBackfills,
            )
            .await?;
        let record = BackfillRecord {
            id: Uuid::now_v7(),
            tenant_id: principal.tenant_id(),
            schedule: id,
            start: request.start,
            end: request.end,
            cursor: None,
            overlap: request.overlap.unwrap_or(Overlap::BufferAll),
            state: BackfillState::Pending,
            requested_by: principal.subject().as_str().to_owned(),
            counters: BTreeMap::new(),
            created_at: now,
            finished_at: None,
        };
        let audit = Self::audit(
            principal,
            AuditAction::ScheduleBackfillRequested,
            id,
            "backfill requested",
            ctx,
            now,
        );
        self.store
            .create_backfill(
                &NewBackfill {
                    record: record.clone(),
                    namespace: schedule.namespace_id,
                    namespace_limit,
                    per_schedule_limit: 1,
                },
                &audit,
            )
            .await?;
        Ok(record)
    }

    /// The backfills of a schedule, newest first.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:read`; [`AppError::NotFound`].
    pub async fn backfills(
        &self,
        principal: &Principal,
        id: ScheduleId,
    ) -> Result<Vec<BackfillRecord>, AppError> {
        principal.authorize(Permission::ScheduleRead)?;
        self.load(principal, id).await?;
        Ok(self.store.backfills(principal.tenant_id(), id).await?)
    }

    /// Stops a backfill: what it acted on stays acted on. Stopping one that has ended changes
    /// nothing.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `schedule:operate`; [`AppError::NotFound`].
    pub async fn cancel_backfill(
        &self,
        principal: &Principal,
        id: ScheduleId,
        backfill: Uuid,
        ctx: &RequestContext,
    ) -> Result<BackfillRecord, AppError> {
        principal.authorize(Permission::ScheduleOperate)?;
        self.load(principal, id).await?;
        let now = self.clock.now();
        let audit = Self::audit(
            principal,
            AuditAction::ScheduleBackfillCancelled,
            id,
            "backfill cancelled",
            ctx,
            now,
        );
        self.store
            .cancel_backfill(principal.tenant_id(), id, backfill, now, &audit)
            .await?
            .ok_or(AppError::NotFound)
    }
}

/// Most nominal times one backfill may hold (the hard ceiling is 10,000).
pub const MAX_BACKFILL_ACTIONS: usize = 1_000;

// --- the use cases, behind a trait object --------------------------------------------------------

/// The answer of a use case, boxed so the HTTP layer holds one `Arc<dyn ScheduleUseCase>` whatever
/// the store, the calendar and the clock behind it are.
pub type ScheduleFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// What the HTTP layer asks of the schedules. Implemented by [`ScheduleService`].
pub trait ScheduleUseCase: Send + Sync {
    /// Whether the control of the schedules of cron triggers is open ([`ScheduleService::trigger_control_open`]).
    fn trigger_control_open(&self) -> ScheduleFuture<'_, bool>;

    fn namespace_of<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
    ) -> ScheduleFuture<'a, NamespaceId>;

    fn create<'a>(
        &'a self,
        principal: &'a Principal,
        namespace: NamespaceId,
        document: ScheduleDocument,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, ScheduleRecord>;

    fn describe<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        next: u32,
        recent: u32,
    ) -> ScheduleFuture<'a, ScheduleDescription>;

    fn actions<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        outcome: Option<Outcome>,
        after: Option<ActionCursor>,
        limit: u32,
    ) -> ScheduleFuture<'a, Vec<ActionView>>;

    fn list<'a>(
        &'a self,
        principal: &'a Principal,
        namespace: NamespaceId,
        filter: &'a ScheduleFilter,
        after: Option<ScheduleId>,
        limit: u32,
    ) -> ScheduleFuture<'a, Vec<ScheduleRecord>>;

    fn update<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        document: ScheduleDocument,
        expected_revision: u32,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, ScheduleRecord>;

    fn delete<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        expected_revision: u32,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, ()>;

    fn pause<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        note: Note,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, ScheduleRecord>;

    fn resume<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        note: Note,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, ScheduleRecord>;

    /// Asks to act on the times of a past range that have no action yet (`FR-018-011`).
    fn create_backfill<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        request: BackfillRequest,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, BackfillRecord>;

    fn backfills<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
    ) -> ScheduleFuture<'a, Vec<BackfillRecord>>;

    fn cancel_backfill<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        backfill: Uuid,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, BackfillRecord>;

    /// Acts on the schedule now (`FR-018-010`); `overlap` replaces its rule for this action only.
    fn trigger<'a>(
        &'a self,
        principal: &'a Principal,
        id: ScheduleId,
        overlap: Option<Overlap>,
        key: &'a str,
        ctx: &'a RequestContext,
    ) -> ScheduleFuture<'a, ActionView>;
}
