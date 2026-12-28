//! Audit trail records (FR-001-007).
//!
//! A record is always created from the acting [`Principal`]: the tenant and the actor are taken
//! from it, never from caller input, so an audit entry can only ever land in the actor's tenant.

use std::fmt;

use time::OffsetDateTime;

use crate::identity::{Principal, Subject, TenantId};

uuid_id!(
    /// Identifier of an [`AuditRecord`].
    AuditId
);

macro_rules! audit_actions {
    ($( $(#[$meta:meta])* $action:ident => $code:literal, )+) => {
        /// What happened.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum AuditAction {
            $( $(#[$meta])* $action, )+
        }

        impl AuditAction {
            /// Includes internal actions that are withheld from the tenant's trail.
            pub const ALL: &'static [Self] = &[$(Self::$action,)+];

            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$action => $code,)+
                }
            }
        }
    };
}

audit_actions! {
    /// A tenant was created by an operator or the development seed.
    TenantProvisioned => "tenant.provisioned",
    WorkspaceCreated => "workspace.created",
    NamespaceCreated => "namespace.created",
    MembershipGranted => "membership.granted",
    WorkflowCreated => "workflow.created",
    WorkflowDraftUpdated => "workflow.draft_updated",
    /// An immutable version was published (or an identical one was found to exist).
    WorkflowPublished => "workflow.published",
    RunStarted => "run.started",
    /// A quiescent run segment closed and atomically handed off to its successor.
    RunContinued => "run.continued",
    /// A run input was refused by its version's `inputSchema` where nobody waits for the answer (a trigger), or was
    /// reported and admitted in `report` mode (design 043). The reason names the closed refusal, never a value.
    RunInputRefused => "run.input_refused",
    /// A scheduler committed the terminal outcome of a run and its execution chain.
    RunFinished => "run.finished",
    /// A current member settled its capacity membership from the evidence required by its kind.
    CapacityMemberFinished => "capacity.member.finished",
    /// A quiescent ChildRoot retained membership but vacated possession.
    CapacityMemberVacated => "capacity.member.vacated",
    /// An active ChildRoot acquired vacant group possession, without leasing work.
    CapacityMemberAcquired => "capacity.member.acquired",
    /// An immutable ordinary leaf-path success fact was certified from committed source evidence.
    LeafCollectionSuccessCertified => "collection.leaf_success_certified",
    /// Retained workflow content exceeded the tenant storage ceiling and forced the run to stop.
    RunStorageQuotaExceeded => "run.storage_quota_exceeded",
    /// An output could not be retained under the run data ceiling.
    RunDataLimitExceeded => "run.data_limit_exceeded",
    /// A collection's operator chain failed at scope entry and stopped the run (design 042); the reason names the
    /// stage, the operator and the position, never a value.
    RunCollectionChainFailed => "run.collection_chain_failed",
    RunCancelRequested => "run.cancel_requested",
    RunPaused => "run.paused",
    RunResumed => "run.resumed",
    /// An authorized caller evaluated a declared Query. Arguments and results are never recorded.
    RunQueried => "run.queried",
    /// A reader read a run's step logs (feature 041, FR-041-013): at most once per subject and run
    /// in 300 seconds, whatever the filters.
    RunLogsRead => "run.logs_read",
    /// An administrator deleted a run's step logs (feature 041, FR-041-023), every time.
    RunLogsDeleted => "run.logs_deleted",
    /// A declared Update committed an applied or rejected receipt.
    RunUpdated => "run.updated",
    /// A workflow entered a durable human-approval wait.
    ApprovalOpened => "approval.opened",
    /// An eligible person committed the winning approval decision.
    ApprovalDecided => "approval.decided",
    /// The approval timer committed before a human decision.
    ApprovalExpired => "approval.expired",
    /// The enclosing run cancelled a still-pending approval.
    ApprovalCancelled => "approval.cancelled",
    /// A caller was not currently authorized or eligible to decide an approval.
    ApprovalDenied => "approval.denied",
    /// An operator inspected a payload's uniformly redacted structure.
    PayloadInspected => "payload.inspected",
    /// An authenticated caller without the dedicated permission tried to inspect a payload.
    PayloadInspectionDenied => "payload.inspection_denied",
    /// A disclosure returned at least one `internal` value. Carries no payload data or digest.
    PayloadDisclosed => "payload.disclosed",
    /// An explicit reveal returned at least one `pii` value. Every reveal keeps its own record.
    PayloadPiiRevealed => "payload.pii_revealed",
    /// An explicit reveal was refused because its namespace grant was absent.
    PayloadRevealDenied => "payload.reveal_denied",
    /// An administrator granted or revoked a subject's namespace-scoped PII reveal right.
    PayloadRevealGranted => "payload.reveal_granted",
    PayloadRevealRevoked => "payload.reveal_revoked",
    /// A signal was delivered to a waiting run.
    RunSignalled => "run.signalled",
    /// The caller asked for a resource that exists only in another tenant. Since gap G041-028 (feature 009, D60) it is
    /// the action of the platform's security audit ([`CrossTenantProbe`]), never of a tenant's trail; records of it
    /// written in a tenant's trail before that are withheld from the tenant ([`AuditAction::WITHHELD_FROM_TENANT`]).
    CrossTenantAccessDenied => "access.denied.cross_tenant",
    /// The caller named a resource by an identifier that names nothing in its tenant: it does not exist, or it is another
    /// tenant's, which this record never tells apart (feature 009, D60). It carries the kind of resource and no
    /// identifier, and is built only by [`BoundaryDenial`].
    ResourceNotFoundDenied => "access.denied.not_found",
    /// A known caller of the tenant was refused with a `403` / `PERMISSION_DENIED`: the role lacks
    /// a permission, or the identity is not allowed this work. One record per denial, bounded by
    /// the per-subject request budget that every call is charged to first. It names the call by its
    /// route template or RPC name, never by the path, the query or the body (G9).
    PermissionDenied => "access.denied.permission",
    /// A secret was created, or a new version of it was stored (rotation). Never carries a value.
    SecretStored => "secret.stored",
    SecretProvisioningStarted => "secret.provisioning_started",
    SecretProviderAbandoned => "secret.provider_abandoned",
    SecretProviderRetired => "secret.provider_retired",
    SecretAttemptPinsReleased => "secret.attempt_pins_released",
    DatabaseConnectionChanged => "database.connection_changed",
    DatabaseDenied => "database.denied",
    DatabaseResultRead => "database.result_read",
    /// A catalog was browsed (feature 035). It names the connection and the level asked for, never a table. Every
    /// browse is one row: it does not collapse repeats (D035-075).
    DatabaseCatalogBrowsed => "database.catalog_browsed",
    /// An operator retried, skipped or resolved a destination step (feature 035).
    DestinationDecided => "destination.decided",
    /// Someone asked for the commit of an Iceberg write to be reverted (feature 035).
    IcebergRevertRequested => "iceberg.revert_requested",
    /// An Iceberg write committed a snapshot (feature 035, FR-035-030): one record for each committed write, naming the node, the
    /// connection, the table and the snapshot, and never a value, a partition value or a location.
    IcebergWriteCommitted => "iceberg.write_committed",
    SecretDeleted => "secret.deleted",
    /// Someone was allowed to reference a secret from workflows, or no longer is.
    SecretAccessGranted => "secret.access_granted",
    SecretAccessRevoked => "secret.access_revoked",
    /// A worker received the value of a secret for one leased attempt.
    SecretResolved => "secret.resolved",
    /// A workflow referenced a secret its publisher may not use, or a lease asked for one it was
    /// not given.
    SecretDenied => "secret.denied",
    /// The worker pools allowed to receive a secret were replaced (G48).
    SecretPoolsChanged => "secret.pools_changed",
    /// A worker outside the pools of a secret was not handed a step that declares it, or asked for
    /// its value with a lease it holds. Written once per worker identity, run, node and attempt:
    /// a worker polls as often as it likes and the step stays available to others (G48).
    SecretDeliveryRefused => "secret.delivery_refused",
    QuotaChanged => "quota.changed",
    /// The egress policy of a namespace was replaced.
    EgressPolicyChanged => "egress.policy_changed",
    /// An outbound request was refused by the egress policy.
    EgressDenied => "egress.denied",
    /// A worker identity was bound to a namespace and activities, or unbound.
    WorkerBound => "worker.bound",
    WorkerUnbound => "worker.unbound",
    /// A worker asked to serve an activity its identity is not bound to.
    WorkerDenied => "worker.denied",
    /// An operator asked for another attempt of a step that waited for a decision.
    SagaStepRetried => "saga.step_retried",
    /// An operator gave up on a compensation, with a justification.
    SagaStepSkipped => "saga.step_skipped",
    /// An operator held a step that had not started for a person to decide.
    RunMarkedForReview => "run.marked_for_review",
    /// An operator started a new run from an ended one.
    RunRerun => "run.rerun",
    /// An administrator read the audit trail. Reading it again with the same filters adds nothing.
    AuditRead => "audit.read",
    /// An operator stopped a worker identity from taking new work, or let it take work again.
    WorkerDrained => "worker.drained",
    WorkerUndrained => "worker.undrained",
    /// An operator settled a step with an unknown outcome (or a compensation done elsewhere).
    SagaStepResolved => "saga.step_resolved",
    /// An administrator set how many approvals a namespace asks for before something is published.
    PublicationPolicyChanged => "publication.policy_changed",
    /// Someone asked for a publication to be approved, and what each person decided about it.
    PublicationRequested => "publication.requested",
    PublicationApproved => "publication.approved",
    PublicationRejected => "publication.rejected",
    PublicationWithdrawn => "publication.withdrawn",
    /// A request was ended because the draft it was about was saved again.
    PublicationSuperseded => "publication.superseded",
    /// Somebody tried to decide their own request, or to withdraw somebody else's. Written once
    /// per person, request and reason in a window: whoever can reach the endpoint can repeat it.
    PublicationDenied => "publication.denied",
    /// The pointer to the active version of a workflow moved without a publication: a rollback, or
    /// the way forward again.
    WorkflowActivated => "workflow.activated",
    /// A webhook endpoint was created, changed or deleted.
    EventEndpointCreated => "event.endpoint_created",
    EventEndpointChanged => "event.endpoint_changed",
    EventEndpointDeleted => "event.endpoint_deleted",
    /// A principal published an event through the API. Who did it is here and nowhere else: the
    /// runs the event starts are the engine's, and the inbox row is purged with its window.
    EventPublished => "event.published",
    /// A request to a webhook endpoint was refused (a signature that does not verify, a stale
    /// timestamp, an event id reused for another payload). Written once per endpoint and reason in
    /// a window: whoever can reach the endpoint can repeat it as often as they like.
    EventRejected => "event.rejected",
    /// An outbound webhook subscription was created, changed or deleted.
    WebhookSubscriptionCreated => "webhook.subscription_created",
    WebhookSubscriptionChanged => "webhook.subscription_changed",
    WebhookSubscriptionDeleted => "webhook.subscription_deleted",
    /// The platform switched a subscription off after too many deliveries were set aside.
    WebhookSubscriptionDisabled => "webhook.subscription_disabled",
    /// An operator put dead deliveries back in the queue.
    WebhookDeliveryRedriven => "webhook.delivery_redriven",
    /// An outbound broker subscription was created, changed, deleted or disabled.
    BrokerSubscriptionCreated => "broker.subscription_created",
    BrokerSubscriptionChanged => "broker.subscription_changed",
    BrokerSubscriptionDeleted => "broker.subscription_deleted",
    BrokerSubscriptionDisabled => "broker.subscription_disabled",
    /// An operator put dead broker deliveries back in the queue.
    BrokerDeliveryRedriven => "broker.delivery_redriven",
    /// A connector to a broker was created, changed or deleted.
    ConnectorCreated => "connector.created",
    ConnectorChanged => "connector.changed",
    ConnectorDeleted => "connector.deleted",
    /// An operator discarded or tried again a message a connector had set aside.
    ConnectorMessageDiscarded => "connector.message_discarded",
    ConnectorMessageRedriven => "connector.message_redriven",
    /// A script was created, its draft changed, or it was deleted.
    ScriptCreated => "script.created",
    ScriptChanged => "script.changed",
    ScriptDeleted => "script.deleted",
    /// A version of a script was published (its build queued).
    ScriptPublished => "script.published",
    /// The build of a version finished: the runner that made it is the actor.
    ScriptBuilt => "script.built",
    /// A draft was tried in the sandbox.
    ScriptTested => "script.tested",
    /// An administrator narrowed the languages or packages a namespace may use.
    ScriptPolicyChanged => "script.policy_changed",
    /// A script operation was refused by the namespace's language policy. Identical attempts by
    /// one actor against one resource and reason add no new evidence.
    ScriptPolicyDenied => "script.policy_denied",
    /// A script asked for something it may not have (a request the egress policy refuses, a secret
    /// it did not declare). Written once per script, kind and reason, and at most a hundred
    /// different ones per script: a script in a loop can ask as often as it likes.
    ScriptViolation => "script.violation",
    BlobUploaded => "blob.uploaded",
    BlobRead => "blob.read",
    BlobDeleted => "blob.deleted",
    /// A schedule (feature 018) was created, changed or deleted.
    ScheduleCreated => "schedule.created",
    ScheduleUpdated => "schedule.updated",
    ScheduleDeleted => "schedule.deleted",
    /// An operator paused or resumed a schedule, with a note.
    SchedulePaused => "schedule.paused",
    ScheduleResumed => "schedule.resumed",
    /// The platform paused a schedule: its authorizing subject lost access, or a run failed and the
    /// schedule asks to pause on failure.
    ScheduleAutoPaused => "schedule.auto_paused",
    /// A schedule was run by hand, outside its spec.
    ScheduleTriggered => "schedule.triggered",
    ScheduleBackfillRequested => "schedule.backfill_requested",
    ScheduleBackfillCancelled => "schedule.backfill_cancelled",
    /// The input of a schedule was shown to a reader, at the level their grants allow.
    ScheduleInputDisclosed => "schedule.input_disclosed",
    /// An operator handed the cron triggers over to the schedule pass (`FR-018-017`).
    /// A batch job was created, cancelled, or finished by itself.
    BatchCreated => "batch.created",
    BatchCancelled => "batch.cancelled",
    BatchFinished => "batch.finished",
    /// A new run was built from the journal prefix of another, or such a reset was requested and is
    /// waiting for its source to end.
    RunReset => "run.reset",
    RunResetRequested => "run.reset_requested",
    /// A start or a schedule's action was refused because its business identifier is held: an open execution holds it
    /// (`BUSINESS_ID_IN_USE`) or the reuse policy refuses a remembered one (`BUSINESS_ID_REUSE_REJECTED`). The reason is
    /// that closed word; the identifier is customer text and is never written (`FR-018-044`, `G2086`). A person can repeat
    /// the refused start at will, so the same refusal within five minutes is one record (D2221); the platform's records
    /// carry the time, the job or the entry they decide in their reason and are each their own (D2220).
    BusinessIdConflict => "business_id.conflict",
}

impl AuditAction {
    /// Actions that are kept for whoever runs the platform and never read back by the tenant they
    /// are written on. A denial is recorded only when the resource exists in another tenant, so a
    /// trail that listed it would tell anyone who can read it whether an identifier they tried
    /// exists elsewhere, which the `404` is careful not to say. Nothing writes it in a tenant's trail any more (D60); the
    /// records written before stay withheld.
    pub const WITHHELD_FROM_TENANT: &'static [Self] = &[Self::CrossTenantAccessDenied];

    /// Whether doing the same thing again, to the same resource and for the same stated reason, adds
    /// nothing to the trail. These events are driven by a caller who can repeat them as often as
    /// they like (a worker asking again for the secrets of the attempt it holds), so the trail keeps
    /// the first and not every repeat: its growth is then bounded by what actually happened (one
    /// per run, node and attempt), not by how many times somebody asked.
    #[must_use]
    pub const fn collapses_repeats(self) -> bool {
        matches!(
            self,
            Self::BlobRead
                | Self::SecretResolved
                | Self::SecretDenied
                | Self::SecretDeliveryRefused
                | Self::DatabaseDenied
                | Self::EventRejected
                | Self::ScriptViolation
                | Self::ScriptPolicyDenied
                | Self::AuditRead
                | Self::PublicationDenied
                | Self::PayloadInspected
                | Self::PayloadInspectionDenied
                | Self::PayloadDisclosed
                | Self::PayloadRevealDenied
                | Self::RunQueried
                | Self::RunLogsRead
                | Self::ApprovalDenied
                | Self::ScheduleInputDisclosed
                | Self::BusinessIdConflict
        )
    }

    /// How long an identical event is taken as the same one, for the actions that collapse repeats:
    /// `None` for ever (what a worker asks again is the same ask), or a period after which the same
    /// thing done again is a new event. Reading the trail is the second kind: an administrator who
    /// exports it every day leaves a record every day, not one record for good.
    #[must_use]
    pub const fn repeat_window(self) -> Option<std::time::Duration> {
        match self {
            Self::AuditRead
            | Self::PublicationDenied
            | Self::DatabaseDenied
            | Self::PayloadInspected
            | Self::PayloadInspectionDenied
            | Self::PayloadDisclosed
            | Self::PayloadRevealDenied
            | Self::RunQueried
            | Self::RunLogsRead
            | Self::ScheduleInputDisclosed
            | Self::BusinessIdConflict => Some(std::time::Duration::from_secs(300)),
            Self::ApprovalDenied => Some(std::time::Duration::from_secs(300)),
            _ => None,
        }
    }

    /// How many different events of this action one actor may have on one resource before the
    /// rest are not recorded: `None` for no limit. The text of an event can be chosen by whoever
    /// causes it, so "once per distinct text" alone does not bound the trail.
    #[must_use]
    pub const fn distinct_cap(self) -> Option<u32> {
        match self {
            Self::ScriptViolation | Self::SecretDeliveryRefused => Some(100),
            _ => None,
        }
    }
}

/// Closed reason vocabulary for a [`AuditAction::RunDataLimitExceeded`] record.
///
/// These names distinguish the fact that selected a collection boundary without recording output
/// bytes, sizes, digests or caller-controlled text in the audit trail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunDataLimitAuditReason {
    /// A terminal collection aggregate could not be retained.
    Aggregate,
    /// The run's freshly recomputed effective retained outputs already exceed the ceiling.
    ExistingOutputs,
    /// The persisted run stop already records `FAILED` / `RUN_DATA_LIMIT`.
    StoppedForRunDataLimit,
    /// A successful scoped worker report was preserved without retaining its refused output.
    SuccessfulScopedOutputRefused,
}

impl RunDataLimitAuditReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Aggregate => "aggregate",
            Self::ExistingOutputs => "existing_outputs",
            Self::StoppedForRunDataLimit => "stopped_for_run_data_limit",
            Self::SuccessfulScopedOutputRefused => {
                "successful scoped output refused by run data limit"
            }
        }
    }
}

impl fmt::Display for RunDataLimitAuditReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for AuditAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Kind of resource an audit record refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType {
    Blob,
    Tenant,
    Workspace,
    Namespace,
    Membership,
    Workflow,
    WorkflowVersion,
    Run,
    CapacityGroup,
    /// Immutable source metadata, identified as namespace/run/root-owner/iteration-index.
    LeafCollectionSuccess,
    Secret,
    DatabaseConnection,
    Quota,
    EgressPolicy,
    WorkerBinding,
    /// A worker identity, as `namespace-id/subject`.
    Worker,
    EventEndpoint,
    /// An event admitted to the inbox, as `source/id`.
    Event,
    WebhookSubscription,
    BrokerSubscription,
    Connector,
    /// A schedule of feature 018.
    Schedule,
    /// A batch job of feature 018.
    BatchJob,
    Script,
    /// A version of a script, as `script-id/number`.
    ScriptVersion,
    /// A request to publish a workflow into a namespace that asks for approvals.
    PublicationRequest,
    /// A durable human decision request owned by one workflow step instance.
    ApprovalRequest,
    /// A namespace-scoped PII reveal grant, identified as `namespace-id/subject`.
    PayloadRevealGrant,
    /// A call of the API, as `METHOD /route/{template}` or `grpc Service/Method`: a fixed set of the
    /// server's own names, never something the caller wrote.
    Endpoint,
}

impl ResourceType {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Blob => "blob",
            Self::Tenant => "tenant",
            Self::Workspace => "workspace",
            Self::Namespace => "namespace",
            Self::Membership => "membership",
            Self::Workflow => "workflow",
            Self::WorkflowVersion => "workflow_version",
            Self::Run => "run",
            Self::CapacityGroup => "capacity_group",
            Self::LeafCollectionSuccess => "leaf_collection_success",
            Self::Secret => "secret",
            Self::DatabaseConnection => "database_connection",
            Self::Quota => "quota",
            Self::EgressPolicy => "egress_policy",
            Self::WorkerBinding => "worker_binding",
            Self::Worker => "worker",
            Self::EventEndpoint => "event_endpoint",
            Self::Event => "event",
            Self::WebhookSubscription => "webhook_subscription",
            Self::BrokerSubscription => "broker_subscription",
            Self::Connector => "connector",
            Self::Schedule => "schedule",
            Self::BatchJob => "batch_job",
            Self::Script => "script",
            Self::ScriptVersion => "script_version",
            Self::PublicationRequest => "publication_request",
            Self::ApprovalRequest => "approval_request",
            Self::PayloadRevealGrant => "payload_reveal_grant",
            Self::Endpoint => "endpoint",
        }
    }
}

impl fmt::Display for ResourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Immutable audit entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    id: AuditId,
    tenant_id: TenantId,
    actor: Subject,
    action: AuditAction,
    resource_type: ResourceType,
    resource_id: String,
    reason: Option<String>,
    trace_id: Option<String>,
    created_at: OffsetDateTime,
}

impl AuditRecord {
    /// Records `action` performed by `principal` on `resource_id`.
    #[must_use]
    pub fn by(
        principal: &Principal,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        trace_id: Option<String>,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id: AuditId::generate(),
            tenant_id: principal.tenant_id(),
            actor: principal.subject().clone(),
            action,
            resource_type,
            resource_id: resource_id.into(),
            reason: None,
            trace_id,
            created_at: now,
        }
    }

    /// A second record of the same transaction, about another resource, by the same actor at the
    /// same time and in the same trace: the requests that saving a draft ended, one for each.
    #[must_use]
    pub fn follow_up(
        &self,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            id: AuditId::generate(),
            tenant_id: self.tenant_id,
            actor: self.actor.clone(),
            action,
            resource_type,
            resource_id: resource_id.into(),
            reason: Some(reason.into()),
            trace_id: self.trace_id.clone(),
            created_at: self.created_at,
        }
    }

    /// Records a platform-level operation (no tenant principal) performed by an operator or the
    /// development seed. The actor is [`Subject::provisioning`].
    #[must_use]
    pub fn provisioning(
        tenant_id: TenantId,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        reason: impl Into<String>,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id: AuditId::generate(),
            tenant_id,
            actor: Subject::provisioning(),
            action,
            resource_type,
            resource_id: resource_id.into(),
            reason: Some(reason.into()),
            trace_id: None,
            created_at: now,
        }
    }

    /// Records something the execution engine did on its own initiative. The actor is
    /// [`Subject::engine`].
    #[must_use]
    pub fn engine(
        tenant_id: TenantId,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        reason: impl Into<String>,
        trace_id: Option<String>,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id: AuditId::generate(),
            tenant_id,
            actor: Subject::engine(),
            action,
            resource_type,
            resource_id: resource_id.into(),
            reason: Some(reason.into()),
            trace_id,
            created_at: now,
        }
    }

    /// Records something an unauthenticated caller attempted at a public endpoint. The actor is
    /// [`Subject::gateway`]; the tenant is the one that owns the endpoint.
    #[must_use]
    pub fn gateway(
        tenant_id: TenantId,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        reason: impl Into<String>,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id: AuditId::generate(),
            tenant_id,
            actor: Subject::gateway(),
            action,
            resource_type,
            resource_id: resource_id.into(),
            reason: Some(reason.into()),
            trace_id: None,
            created_at: now,
        }
    }

    /// Records something a platform operator did from the command line. The actor is
    /// [`Subject::operator`]; the operator authenticated to the host, not to the API.
    #[must_use]
    pub fn operator(
        tenant_id: TenantId,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        reason: impl Into<String>,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id: AuditId::generate(),
            tenant_id,
            actor: Subject::operator(),
            action,
            resource_type,
            resource_id: resource_id.into(),
            reason: Some(reason.into()),
            trace_id: None,
            created_at: now,
        }
    }

    /// Adds a human-readable reason (must not contain secrets or personal data).
    #[must_use]
    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Rebuilds a record from trusted storage.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn restore(
        id: AuditId,
        tenant_id: TenantId,
        actor: Subject,
        action: AuditAction,
        resource_type: ResourceType,
        resource_id: String,
        reason: Option<String>,
        trace_id: Option<String>,
        created_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            tenant_id,
            actor,
            action,
            resource_type,
            resource_id,
            reason,
            trace_id,
            created_at,
        }
    }

    #[must_use]
    pub const fn id(&self) -> AuditId {
        self.id
    }

    #[must_use]
    pub const fn tenant_id(&self) -> TenantId {
        self.tenant_id
    }

    #[must_use]
    pub const fn actor(&self) -> &Subject {
        &self.actor
    }

    #[must_use]
    pub const fn action(&self) -> AuditAction {
        self.action
    }

    #[must_use]
    pub const fn resource_type(&self) -> ResourceType {
        self.resource_type
    }

    #[must_use]
    pub fn resource_id(&self) -> &str {
        &self.resource_id
    }

    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    #[must_use]
    pub fn trace_id(&self) -> Option<&str> {
        self.trace_id.as_deref()
    }

    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
}

/// A lookup by an identifier the caller gave that found nothing in the caller's tenant (feature 009, D60; gap G041-028).
///
/// The caller's tenant gets [`Self::tenant_record`], which is the same whether the identifier names nothing or another
/// tenant's resource: the kind of resource, no identifier, a fixed reason. Only when it is another tenant's does the
/// denial carry a [`CrossTenantProbe`] for the platform's security audit, which no tenant reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryDenial {
    tenant_record: AuditRecord,
    probe: Option<CrossTenantProbe>,
}

impl BoundaryDenial {
    /// The reason of the tenant's record: one text for every case, so that it says nothing the `404` does not.
    pub const TENANT_REASON: &'static str =
        "no such resource in this tenant: it does not exist or is not accessible";

    /// The denial of `principal`'s lookup of `resource_id`, a `resource_type`; `elsewhere` when the identifier names a
    /// resource of another tenant.
    #[must_use]
    pub fn new(
        principal: &Principal,
        resource_type: ResourceType,
        resource_id: impl Into<String>,
        elsewhere: bool,
        trace_id: Option<String>,
        now: OffsetDateTime,
    ) -> Self {
        let tenant_record = AuditRecord::by(
            principal,
            AuditAction::ResourceNotFoundDenied,
            resource_type,
            String::new(),
            trace_id.clone(),
            now,
        )
        .with_reason(Self::TENANT_REASON);
        let probe = elsewhere.then(|| CrossTenantProbe {
            id: AuditId::generate(),
            caller_tenant_id: principal.tenant_id(),
            actor: principal.subject().clone(),
            resource_type,
            resource_id: resource_id.into(),
            trace_id,
            created_at: now,
        });
        Self {
            tenant_record,
            probe,
        }
    }

    /// The record for the caller's tenant: the same for a missing and a foreign identifier.
    #[must_use]
    pub const fn tenant_record(&self) -> &AuditRecord {
        &self.tenant_record
    }

    /// The record for the platform's security audit, when the identifier names another tenant's resource.
    #[must_use]
    pub const fn probe(&self) -> Option<&CrossTenantProbe> {
        self.probe.as_ref()
    }
}

/// A lookup that named another tenant's resource, for the platform's security audit (`security_audit_records`), which no
/// tenant reads: who asked, from which tenant, for what. The tenant that owns the resource is read by the store that
/// writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossTenantProbe {
    id: AuditId,
    caller_tenant_id: TenantId,
    actor: Subject,
    resource_type: ResourceType,
    resource_id: String,
    trace_id: Option<String>,
    created_at: OffsetDateTime,
}

impl CrossTenantProbe {
    #[must_use]
    pub const fn id(&self) -> AuditId {
        self.id
    }

    /// Always [`AuditAction::CrossTenantAccessDenied`].
    #[must_use]
    pub const fn action(&self) -> AuditAction {
        AuditAction::CrossTenantAccessDenied
    }

    #[must_use]
    pub const fn caller_tenant_id(&self) -> TenantId {
        self.caller_tenant_id
    }

    #[must_use]
    pub const fn actor(&self) -> &Subject {
        &self.actor
    }

    #[must_use]
    pub const fn resource_type(&self) -> ResourceType {
        self.resource_type
    }

    #[must_use]
    pub fn resource_id(&self) -> &str {
        &self.resource_id
    }

    #[must_use]
    pub fn trace_id(&self) -> Option<&str> {
        self.trace_id.as_deref()
    }

    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
}
