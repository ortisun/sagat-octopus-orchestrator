//! The API's single error envelope (FR-001-006).
//!
//! Handlers return [`ApiError`]; it carries everything except the trace id, which the
//! request-context middleware adds so the id in the body always equals the `X-Trace-Id` header.
//! The middleware also wraps framework-generated errors (unknown route, bad method, oversized
//! body, timeout, panic) in the same envelope, so a client never sees a different error shape.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sagat_application::approval_progress::ApprovalProgressError;
use sagat_application::classification::FindingSeverity;
use sagat_application::definitions::IrError;
use sagat_application::error::{AccessDenial, AppError, ConflictKind};
use sagat_domain::execution::ApprovalError;
use sagat_domain::scripts::ScriptError;
use sagat_domain::workflow::WorkflowError;
use serde::Serialize;
use serde_json::{Value, json};

use crate::auth::AuthError;

/// Stable, closed set of machine-readable codes (mirrors `Error.code` in the OpenAPI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    BadRequest,
    Unauthenticated,
    Forbidden,
    NotFound,
    Conflict,
    ValidationFailed,
    RateLimited,
    /// A limit of the tenant (or of the platform) was reached; unlike `RateLimited`, waiting does
    /// not help until something is released.
    QuotaExceeded,
    Unavailable,
    Internal,
}

impl ErrorCode {
    /// What a person (or a program) can do about it, in a sentence that names no data. The same for
    /// every error of the code, refined by the `reason` the error carries when that changes what to
    /// do: a closed table, so that what a failure tells a caller can be reviewed in one place and
    /// can never carry a payload, a secret or another tenant's name (SC-008-004).
    #[must_use]
    pub fn remediation(self, reason: Option<&str>) -> &'static str {
        match (self, reason.unwrap_or_default()) {
            (Self::ValidationFailed, "UNSUPPORTED_NODE") => {
                "Check the node kind and enable its required platform capabilities before publishing."
            }
            (Self::ValidationFailed, "AI_MODEL_NOT_ALLOWED") => {
                "Choose a model allowed by the pinned provider revision."
            }
            (Self::ValidationFailed, "UNPRICED_MODEL") => {
                "Set the model's prices in the budget currency before setting a cost limit."
            }
            (Self::ValidationFailed, "PROMPT_CLASSIFICATION_EXCEEDED") => {
                "Remove fields above the provider's classification limit from the prompt and context."
            }
            (Self::ValidationFailed, "MCP_ARGUMENT_CLASSIFICATION_EXCEEDED") => {
                "Use a tool whose server can receive the transcript's classification."
            }
            (Self::ValidationFailed, "CLASSIFICATION_LOOSENED") => {
                "Keep the highest classification inherited from fields used by this output."
            }
            (Self::ValidationFailed, "SECRET_TOOL_INPUT") => {
                "Remove secret values from tool arguments. Bind credentials through a declared secret."
            }
            (Self::ValidationFailed, "WRITE_TOOL_APPROVAL_REQUIRED" | "UNATTENDED_WRITE_TOOL") => {
                "Require approval before every reachable tool that can write, including tools in child workflows."
            }
            (Self::Conflict, "AI_DESTINATION_RESTRICTED") => {
                "Review the destination and its classification policy before publishing a new revision."
            }
            (Self::Forbidden, "APPROVAL_INPUT_WITHHELD") => {
                "Ask an approver with permission to view all the tool arguments to review the request."
            }
            (
                Self::ValidationFailed,
                "AI_CREDENTIAL_MODE_UNAVAILABLE" | "MCP_AUTH_MODE_UNAVAILABLE",
            ) => "Choose a credential mode supported by this deployment.",
            (Self::ValidationFailed, "RESERVED_ACTIVITY_NAME") => {
                "Choose an activity name outside the reserved sagat.ai. prefix."
            }
            (Self::ValidationFailed, "MCP_OAUTH_ENDPOINT_REQUIRED") => {
                "Record the trusted issuer and token endpoint in the MCP server revision."
            }
            (Self::Forbidden, "SECRET_NOT_USABLE") => {
                "Check your permission to use the declared secret in this namespace."
            }
            (Self::Forbidden, "REVEAL_GRANT_REQUIRED") => {
                "Ask a holder of the namespace reveal grant to review the data policy."
            }
            (Self::ValidationFailed, "ENCODING") => {
                "Remove references to encoded fields that the service cannot read."
            }
            (Self::ValidationFailed, "SCHEMA_NOT_CLOSED") => {
                "Declare all object fields, forbid additional properties and stay within the schema limits."
            }
            (Self::ValidationFailed, "INVALID_TOOL") => {
                "Give each tool a unique name using letters, digits, underscores or hyphens."
            }
            (Self::ValidationFailed, "MCP_TOOL_NOT_ALLOWED") => {
                "Choose a tool with a closed schema from the approved snapshot."
            }
            (Self::ValidationFailed, "MCP_RESULT_CLASSIFICATION_EXCEEDED") => {
                "Project only fields within the exposure's classification limit and exclude all secrets."
            }
            (Self::ValidationFailed, "INVALID_DATA_POLICY") => {
                "Declare a classification limit of public, internal or pii."
            }
            (Self::ValidationFailed, "CREDENTIAL_IN_SETTINGS") => {
                "Remove credentials from settings and URLs. Use a secret reference."
            }
            (Self::Conflict, "AI_PROVIDER_PAUSED" | "MCP_SERVER_PAUSED") => {
                "Ask an administrator to review the paused resource before resuming it."
            }
            (Self::Conflict, "IDEMPOTENCY_KEY_REUSED") => {
                "Use a new Idempotency-Key for a different request, or send the same request again with its key."
            }
            (Self::Conflict, "REVISION_CONFLICT") => {
                "Read the resource again, apply your change to what is there now and send it with the new revision."
            }
            (Self::Conflict, "APPROVAL_REQUIRED") => {
                "This namespace asks for approvals: open a publication request for the draft, ask someone else to approve it, and publish the request."
            }
            (Self::Conflict, "BREAKING_CHANGE") => {
                "Read the findings: if callers and emitters of the workflow may fail and you accept that, send the call again with acceptBreaking set; otherwise choose another version."
            }
            (Self::Conflict, "ACTIVE_VERSION_CHANGED") => {
                "Read the workflow again: the active version moved while you were deciding."
            }
            (Self::Conflict, "REQUEST_OPEN") => {
                "Decide or withdraw the request that is open for this workflow before opening another."
            }
            (Self::Conflict, "DRAFT_HAS_CHANGES") => {
                "The workflow in the target namespace has a draft with changes that were not published: publish or discard them, then promote again."
            }
            (Self::Conflict, "REQUEST_NOT_APPROVED") => {
                "The request stopped being approved while it was being published (decided, withdrawn, superseded, or the namespace asks for more): read it again."
            }
            (Self::Conflict, "REQUEST_STATE" | "ALREADY_DECIDED") => {
                "Read the request again: it is in a state that does not allow this, or you have already decided it."
            }
            (Self::Conflict, "NOT_ENOUGH_APPROVALS") => {
                "Ask for the approvals the namespace requires now, then publish the request."
            }
            (Self::Forbidden, "AUTHOR_CANNOT_DECIDE") => {
                "Ask another person who may approve publications to decide this request."
            }
            (Self::Forbidden, "NOT_THE_AUTHOR") => "Only the author of a request takes it back.",
            (Self::Conflict, "STATE_CONFLICT") => {
                "Read the resource again: someone else may have already done this, or it is in a state that does not allow it."
            }
            (Self::ValidationFailed, "CLASSIFICATION") => {
                "Use the reported schema paths to correct classification levels and keep annotations inside supported carriers."
            }
            (Self::ValidationFailed, "INVALID_SCOPE") => {
                "Keep the referenced node inside its declared body and remove recursive or overlapping scope paths."
            }
            (Self::ValidationFailed, "INVALID_OPERATION_STATE") => {
                "Use the declared bounded state schema and return a value that matches it."
            }
            (Self::ValidationFailed, "UPDATE_REJECTED") => {
                "Change the update arguments so they satisfy the declared business validator."
            }
            (Self::ValidationFailed, "INVALID_ARGUMENTS") => {
                "Send arguments that match the argument schema the operation declares."
            }
            (Self::ValidationFailed, "INVALID_URI") => {
                "Send an http or https address with a host, and no space or control character."
            }
            (Self::ValidationFailed, "PLAIN_HTTP_OUTSIDE_LOOPBACK") => {
                "Use an https address. Plain http is only for a development fixture on the same machine, named localhost, 127.0.0.1 or ::1: no other http address can run."
            }
            (Self::ValidationFailed, "CREDENTIAL_IN_URI") => {
                "Remove the user name, the password and the query from the address: a credential belongs in a secret, which the connection refers to by name."
            }
            (Self::ValidationFailed, "INVALID_CATALOG") => {
                "Check the catalog settings: the REST warehouse and prefix, the Glue region and catalog id, 1 to 4 thrift:// addresses for Hive, or the JDBC target."
            }
            (Self::ValidationFailed, "INVALID_STORAGE") => {
                "Check the storage settings: the region, the account name and the endpoint of the storage type."
            }
            (Self::ValidationFailed, "VENDED_NEEDS_DELEGATION") => {
                "Vended credentials need a REST catalog whose accessDelegation is vended-credentials; otherwise use static credentials."
            }
            (Self::ValidationFailed, "STORAGE_SECRET_WITH_VENDED") => {
                "Remove the storage secret: with vended credentials the catalog supplies them and the platform never holds them."
            }
            (Self::ValidationFailed, "STORAGE_SECRET_REQUIRED") => {
                "Name the secret that holds the storage credentials, or use vended credentials with a REST catalog that delegates access."
            }
            (Self::ValidationFailed, "CATALOG_SECRET_REQUIRED") => {
                "Name the secret that holds the catalog credentials."
            }
            (Self::ValidationFailed, "CATALOG_SECRET_FORBIDDEN") => {
                "Remove the catalog secret: a Hive metastore has no credentials."
            }
            (Self::ValidationFailed, "INVALID_LOCATIONS") => {
                "Send 1 to 16 distinct warehouse locations, each without a query, a fragment, user information or a .. segment."
            }
            (Self::ValidationFailed, "LOCATION_SCHEME_MISMATCH") => {
                "Use the scheme of the storage type for every warehouse location: s3:// for S3, gs:// for GCS, abfss:// for ADLS."
            }
            (Self::ValidationFailed, "INVALID_MODES") => {
                "Allow at least one of append, overwrite and upsert, each once."
            }
            (Self::ValidationFailed, "INVALID_LIMITS") => {
                "Keep each limit inside its range, or leave it out; zero does not mean unlimited."
            }
            (Self::ValidationFailed, "UNAUTHENTICATED_METASTORE_NOT_ALLOWED") => {
                "This deployment does not allow a Hive metastore without TLS: use tls required, or ask the operator to allow it."
            }
            (Self::ValidationFailed, "INVALID_UPDATE_KEY") => {
                "Use an update key of 1 to 128 printable ASCII characters without spaces, and keep it for retries."
            }
            (Self::ValidationFailed, "INVALID_DECISION_KEY") => {
                "Use a decision key of 1 to 128 permitted ASCII characters, and keep it for retries."
            }
            (Self::ValidationFailed, "INVALID_REASON_CODE") => {
                "Send a reason code of 1 to 64 machine characters, or none; free text is not accepted."
            }
            (Self::Forbidden, "NOT_ELIGIBLE") => {
                "Ask an eligible decision maker with the approval permission to decide this request."
            }
            (Self::Forbidden, "INITIATOR_CANNOT_DECIDE") => {
                "Ask a different eligible person to decide this approval request."
            }
            (Self::Conflict, "CHAIN_HEAD_CHANGED") => {
                "Read the chain head again and retry only if that run is still the intended target."
            }
            (Self::Conflict, "RUN_NOT_MUTABLE") => {
                "Read the run status and submit the update only while it is running or waiting."
            }
            (Self::Conflict, "RUN_CONTINUED") => {
                "Address the current chain head explicitly if the update is meant for its successor."
            }
            // feature 018: the sentences of `docs/specs/018-schedules-bulk-operations/contracts/errors.md`,
            // which a contract test keeps equal to this table
            (Self::ValidationFailed, "SCHEDULE_NAME_RESERVED") => {
                "The name is one a schedule of a cron trigger has or may fall back to (`trigger-` and 32 hex digits, optionally `-` and digits); choose another."
            }
            (Self::ValidationFailed, "SCHEDULE_SPEC_INVALID") => {
                "A spec field is outside its domain or ceiling; `details.field` names the JSON pointer."
            }
            (Self::ValidationFailed, "SCHEDULE_NEVER_FIRES") => {
                "The spec has no occurrence between `startAt` and `endAt`."
            }
            (Self::ValidationFailed, "SCHEDULE_TOO_FREQUENT") => {
                "Two occurrences are closer than the minimum spacing; widen the spec."
            }
            (Self::ValidationFailed, "SCHEDULE_ZONE_UNKNOWN") => {
                "Use an IANA zone name known to the platform."
            }
            (Self::ValidationFailed, "SCHEDULE_INPUT_INVALID") => {
                "The input does not match the target version's input schema (no excerpt)."
            }
            (Self::ValidationFailed, "NOMINAL_TIME_FIELD_INVALID") => {
                "The field is not a declared top-level string property of the input schema."
            }
            // design 043: the sentences of `docs/specs/043-run-input-validation/contracts/errors.md`
            (Self::ValidationFailed, "RUN_INPUT_INVALID") => {
                "Fix the input at `details.field`: `details.rule` names the keyword of the input schema it fails (no excerpt)."
            }
            (Self::ValidationFailed, "RUN_INPUT_SCHEMA_UNUSABLE") => {
                "The version's input schema is outside the supported subset; publish a version within it (`control-plane input-schema-inventory` lists them)."
            }
            (Self::ValidationFailed, "BACKFILL_RANGE_INVALID") => {
                "`start` must be before `end` and `end` not after now."
            }
            (Self::ValidationFailed, "BACKFILL_LIMIT") => {
                "The range holds more nominal times than one backfill may act on; split it."
            }
            (Self::Conflict, "SCHEDULE_TRIGGER_OWNED") => {
                "Change the cron trigger in the workflow definition and publish it."
            }
            (Self::Conflict, "SCHEDULE_TRIGGER_GONE") => {
                "The cron trigger of this schedule is no longer in force; the schedule is removed with it. Publish the trigger again to have it back."
            }
            (Self::Conflict, "SCHEDULE_TRIGGER_HANDOVER_PENDING") => {
                "The legacy cron pass still runs; the operator completes the handover once every engine is upgraded."
            }
            (
                Self::QuotaExceeded,
                "SCHEDULE_LIMIT" | "BACKFILL_CONCURRENCY" | "BATCH_LIMIT" | "PENDING_RESET_LIMIT",
            ) => "A namespace or tenant ceiling is reached; free capacity or ask an administrator.",
            (Self::ValidationFailed, "BUSINESS_ID_INVALID") => "1 to 200 visible ASCII characters.",
            (Self::Conflict, "BUSINESS_ID_IN_USE") => {
                "Another open execution holds this id; `details.runId` names it when the caller may read runs."
            }
            (Self::Conflict, "BUSINESS_ID_REUSE_REJECTED") => {
                "The reuse policy forbids a new run while the previous one is remembered; `details.reusableAfter` says until when."
            }
            (Self::ValidationFailed, "START_DELAY_INVALID") => "1 ms to 366 days.",
            (Self::ValidationFailed, "START_DELAY_WITH_SIGNAL") => {
                "A delayed run cannot accept a signal at creation; start, then signal later."
            }
            (Self::Conflict, "NOT_WAITING") => {
                "No step of the run waits for this signal now; signals are never buffered."
            }
            (Self::Conflict, "SIGNAL_NOT_ACCEPTED_AT_START") => {
                "The workflow's entry does not wait for this signal, or feature 022 would queue the new run; nothing was created."
            }
            (Self::ValidationFailed, "BATCH_SELECTOR_INVALID") => {
                "The filter or run-id list is malformed or over its ceiling."
            }
            (Self::ValidationFailed, "QUERY_UNSUPPORTED_OPERATOR") => "Use the structured filter.",
            (Self::ValidationFailed, "BATCH_ACTION_UNAVAILABLE") => {
                "Enable the feature or choose another action."
            }
            (Self::ValidationFailed, "BATCH_LIMITS_INVALID") => {
                "`maxItems` is 1 to 100,000 and `itemsPerSecond` above 0 and at most 200."
            }
            (Self::ValidationFailed, "BATCH_REASON_INVALID") => {
                "The reason is 8 to 2,000 characters of plain text once trimmed: no control character, a new line included."
            }
            (Self::ValidationFailed, "BATCH_PAYLOAD_INVALID" | "BATCH_PAYLOAD_TOO_LARGE") => {
                "The payload must be a JSON object (a signal) and at most 256 KiB."
            }
            (Self::ValidationFailed, "BATCH_SELECTOR_UNSUPPORTED") => {
                "This deployment cannot evaluate that selector; select by the other filters or by run ids."
            }
            (Self::ValidationFailed, "BATCH_ACTION_PARAMETERS") => {
                "The action needs (or refuses) `stepId`, `signal` or `update`; a signal name is 1 to 128 characters of letters, digits and `_ . : -`; a step id is a step of the workflow."
            }
            (Self::Conflict, "BATCH_NOT_CANCELLABLE") => "The job already ended.",
            (Self::ValidationFailed, "RESET_NOT_SUPPORTED_FOR_SOURCE") => {
                "Child runs, members of a continuation chain and runs of a database execution cannot be reset in this version."
            }
            (Self::ValidationFailed, "RESET_POINT_NOT_ELIGIBLE") => {
                "Choose a sequence listed by `listResetPoints`."
            }
            (Self::ValidationFailed, "RESET_PREFIX_TOO_LONG") => {
                "The prefix exceeds the reset ceiling; choose an earlier point."
            }
            (Self::ValidationFailed, "RESET_REEXECUTION_NOT_ACKNOWLEDGED") => {
                "Steps that completed in the source, or that are in flight in a run being cancelled, will run again; set `acknowledgeReexecution`."
            }
            (Self::Conflict, "RESET_SOURCE_NOT_TERMINAL") => {
                "Wait for the run to end, or ask for `sourcePolicy: CANCEL_SOURCE` to cancel it and have the run created when it has ended."
            }
            (Self::ValidationFailed, "RESET_CANCEL_SOURCE_NOT_AVAILABLE") => {
                "Wait for the run to end and reset it then, or ask the operator of the platform to enable resets that cancel their source."
            }
            (Self::ValidationFailed, "RESET_RULE_MISSING") => {
                "Reset to an earlier point; the owning feature must declare the rule."
            }
            (Self::ValidationFailed, "RESET_REAPPLY_NOT_AVAILABLE") => {
                "Ask for `reapply: NONE`, or ask the operator of the platform to enable reset reapply."
            }
            (Self::ValidationFailed, "RESET_REAPPLY_TOO_MANY") => {
                "The run received more than 256 signals and retained Updates after that point; choose a later point or `reapply: NONE`."
            }
            (Self::NotFound, "ROUTE_NOT_FOUND") | (Self::BadRequest, "METHOD_NOT_ALLOWED") => {
                "This server does not have that call: check the path and method, and the version of the API it speaks."
            }
            (Self::BadRequest, _) => {
                "Correct the request (headers, body, query) and send it again."
            }
            (Self::Unauthenticated, _) => {
                "Send a valid bearer token issued for this platform, and check that it has not expired."
            }
            (Self::Forbidden, _) => {
                "Ask an administrator of the tenant for the permission the call needs."
            }
            (Self::NotFound, _) => {
                "Check the identifier and the namespace; a resource of another tenant is not visible."
            }
            (Self::Conflict, _) => {
                "Read the resource again and decide again: it is not in the state this call assumed."
            }
            (Self::ValidationFailed, _) => {
                "Correct what `details` names (a problem, a path) and send the request again."
            }
            (Self::RateLimited, _) => "Wait for the time in Retry-After and send fewer requests.",
            (Self::QuotaExceeded, _) => {
                "Release something the limit counts, or ask an administrator to raise the limit."
            }
            (Self::Unavailable, "BINARY_CAPABILITY_MISSING") => {
                "The service cannot serve this call now: try again. If it keeps happening, tell the operator of the platform."
            }
            (Self::Unavailable, _) => {
                "Try again with a growing pause; if it lasts, check the platform's readiness and report the trace id."
            }
            (Self::Internal, _) => {
                "Try again once; if it happens again, report the trace id to the operator of the platform."
            }
        }
    }
}

/// The `details.reason` of a refusal at one of the ceilings feature 018 adds; the other limits carry
/// only `details.limit`.
fn quota_reason(limit: &str) -> Option<&'static str> {
    use sagat_domain::quota::QuotaResource;
    // The label is the one the refusing store passes: a resource's `limit_name`, or the one ceiling of
    // a backfill per schedule, which is not a resource of its own.
    if limit == QuotaResource::Schedules.limit_name() {
        Some("SCHEDULE_LIMIT")
    } else if limit == QuotaResource::ScheduleBackfills.limit_name()
        || limit == "schedule_backfills_per_schedule"
    {
        Some("BACKFILL_CONCURRENCY")
    } else if limit == QuotaResource::BatchJobs.limit_name()
        || limit == QuotaResource::TenantBatchJobs.limit_name()
    {
        Some("BATCH_LIMIT")
    } else if limit == QuotaResource::PendingResets.limit_name() {
        Some("PENDING_RESET_LIMIT")
    } else {
        None
    }
}

/// An error before the trace id is attached. Travels in the response extensions.
#[derive(Debug, Clone)]
pub struct ErrorParts {
    pub status: StatusCode,
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    pub details: Option<Value>,
}

impl ErrorParts {
    /// Envelope for an error that no handler produced (router, layers).
    pub(crate) fn synthesized(status: StatusCode) -> Self {
        let (code, message, retryable) = match status.as_u16() {
            404 => (ErrorCode::NotFound, "resource not found", false),
            405 => (ErrorCode::BadRequest, "method not allowed", false),
            408 | 502..=504 => (
                ErrorCode::Unavailable,
                "service temporarily unavailable",
                true,
            ),
            413 => (ErrorCode::BadRequest, "request body is too large", false),
            415 => (ErrorCode::BadRequest, "unsupported media type", false),
            422 => (
                ErrorCode::ValidationFailed,
                "request could not be processed",
                false,
            ),
            400..=499 => (ErrorCode::BadRequest, "bad request", false),
            _ => (ErrorCode::Internal, "internal error", false),
        };
        // A call the server does not have says so, so that an SDK newer than the server can tell "this call
        // does not exist here" from "this run does not exist" (SDK SPEC §9).
        let details = match status.as_u16() {
            404 => Some(serde_json::json!({"reason": "ROUTE_NOT_FOUND"})),
            405 => Some(serde_json::json!({"reason": "METHOD_NOT_ALLOWED"})),
            _ => None,
        };
        Self {
            status,
            code,
            message: message.to_owned(),
            retryable,
            details,
        }
    }
}

/// Error type of all handlers and extractors.
#[derive(Debug, Clone)]
pub struct ApiError {
    parts: ErrorParts,
    retry_after: Option<u32>,
    www_authenticate: Option<&'static str>,
    /// Why the call was refused with `403`, for the audit of the denial (gap G9). Never shown.
    denial: Option<AccessDenial>,
}

impl ApiError {
    fn new(status: StatusCode, code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            parts: ErrorParts {
                status,
                code,
                message: message.into(),
                retryable: false,
                details: None,
            },
            retry_after: None,
            www_authenticate: None,
            denial: None,
        }
    }

    /// No credentials at all.
    #[must_use]
    pub fn missing_credentials() -> Self {
        let mut e = Self::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthenticated,
            "authentication required",
        );
        e.www_authenticate = Some("Bearer realm=\"sagat-octopus-orchestrator\"");
        e
    }

    /// Credentials were presented but refused. The reason is deliberately not disclosed.
    #[must_use]
    pub fn invalid_credentials() -> Self {
        let mut e = Self::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthenticated,
            "authentication required",
        );
        e.www_authenticate =
            Some("Bearer realm=\"sagat-octopus-orchestrator\", error=\"invalid_token\"");
        e
    }

    /// A request to a public webhook URL that did not verify. Every reason looks the same, and
    /// there is no challenge: nothing the caller could present would be a bearer token.
    #[must_use]
    pub fn webhook_rejected() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthenticated,
            "the request could not be verified",
        )
    }

    #[must_use]
    pub fn bad_request(message: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, ErrorCode::BadRequest, message)
    }

    /// The request is well formed but conflicts with the current state of the resource (409).
    #[must_use]
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, message)
    }

    #[must_use]
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::ValidationFailed,
            message,
        )
    }

    #[must_use]
    pub fn not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            ErrorCode::NotFound,
            "resource not found",
        )
    }

    /// The tenant exceeded its request budget; `retry_after` is when a token will be available.
    #[must_use]
    pub fn rate_limited(retry_after: std::time::Duration) -> Self {
        let mut e = Self::new(
            StatusCode::TOO_MANY_REQUESTS,
            ErrorCode::RateLimited,
            "too many requests; slow down and retry",
        );
        e.parts.retryable = true;
        // Whole seconds, rounded up, never zero: a 0 would invite an immediate retry storm.
        e.retry_after = Some(
            u32::try_from(retry_after.as_secs_f64().ceil() as u64)
                .unwrap_or(u32::MAX)
                .max(1),
        );
        e
    }

    /// The client stopped sending its request body; it may retry.
    #[must_use]
    pub fn request_timeout() -> Self {
        let mut e = Self::new(
            StatusCode::REQUEST_TIMEOUT,
            ErrorCode::Unavailable,
            "the request body was not received in time",
        );
        e.parts.retryable = true;
        e
    }

    /// Dependency down; the client may retry.
    #[must_use]
    pub fn unavailable() -> Self {
        Self::unavailable_after(5)
    }

    /// Temporarily unable to serve; the client may retry after `seconds` (at least one).
    #[must_use]
    pub fn unavailable_after(seconds: u32) -> Self {
        let mut e = Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::Unavailable,
            "service temporarily unavailable",
        );
        e.parts.retryable = true;
        e.retry_after = Some(seconds.max(1));
        e
    }

    #[must_use]
    pub fn with_status(mut self, status: StatusCode) -> Self {
        self.parts.status = status;
        self
    }

    /// Names why in a form a client can branch on (`details.reason`).
    #[must_use]
    pub fn with_reason(mut self, reason: &'static str) -> Self {
        self.parts.details = Some(json!({ "reason": reason }));
        self
    }

    /// Attaches a handler-owned structured detail object. Callers must keep it free of request or
    /// workflow values unless the endpoint explicitly authorizes their disclosure.
    #[must_use]
    pub fn with_details(mut self, details: Value) -> Self {
        self.parts.details = Some(details);
        self
    }

    /// Adds one entry to the details of the error, keeping the ones it has.
    #[must_use]
    pub fn with_detail(mut self, key: &str, value: Value) -> Self {
        let mut details = match self.parts.details.take() {
            Some(Value::Object(map)) => map,
            _ => serde_json::Map::new(),
        };
        details.insert(key.to_owned(), value);
        self.parts.details = Some(Value::Object(details));
        self
    }

    /// The error as it will be reported, for transports other than HTTP (the gRPC adapter maps the
    /// same classification onto its own status codes, so both agree on what an error means).
    #[must_use]
    pub fn parts(&self) -> &ErrorParts {
        &self.parts
    }

    /// The closed rejection code of a refusal that has one: a `details.reason` of the contract's
    /// table, or the rate and quota codes. Any other failure is not a rejection, so a reason can
    /// never widen the metric label set.
    #[must_use]
    pub fn primitive_rejection(&self) -> Option<sagat_telemetry::WorkflowPrimitiveRejectionCode> {
        use sagat_telemetry::WorkflowPrimitiveRejectionCode as Code;
        self.parts
            .details
            .as_ref()
            .and_then(|details| details.get("reason"))
            .and_then(Value::as_str)
            .and_then(Code::from_reason)
            .or(match self.parts.code {
                ErrorCode::RateLimited => Some(Code::RateLimited),
                ErrorCode::QuotaExceeded => Some(Code::QuotaExceeded),
                _ => None,
            })
    }

    /// Why the caller was refused, when the answer is a `403` / `PERMISSION_DENIED`: what the audit
    /// of the denial records. Any `403` has one, so a refusal added later is audited too.
    #[must_use]
    pub fn access_denial(&self) -> Option<AccessDenial> {
        self.denial.or_else(|| {
            (self.parts.status == StatusCode::FORBIDDEN)
                .then_some(AccessDenial::Refused("FORBIDDEN"))
        })
    }

    /// Whole seconds after which the caller may retry, when the error says so.
    #[must_use]
    pub fn retry_after_seconds(&self) -> Option<u32> {
        self.retry_after
    }
}

impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        tracing::debug!(%error, "bearer token refused");
        metrics::counter!("auth_failures_total", "reason" => error.label()).increment(1);
        match error {
            AuthError::Unavailable => Self::unavailable(),
            AuthError::Malformed | AuthError::Expired | AuthError::Invalid(_) => {
                Self::invalid_credentials()
            }
        }
    }
}

impl From<sagat_application::error::Refusal> for ApiError {
    fn from(refusal: sagat_application::error::Refusal) -> Self {
        use sagat_application::error::Refusal;
        use sagat_domain::versioning::VersioningError;
        let conflict = |message: String, details: Value| {
            let mut e = Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, message);
            e.parts.details = Some(details);
            e
        };
        let refused = match refusal {
            Refusal::ApprovalRequired { required } => conflict(
                "publishing into this namespace needs approval".to_owned(),
                json!({ "reason": "APPROVAL_REQUIRED", "requiredApprovals": required }),
            ),
            Refusal::BreakingChange { findings, codes } => conflict(
                "the change breaks what callers and emitters of the workflow rely on".to_owned(),
                json!({ "reason": "BREAKING_CHANGE", "findings": findings, "codes": codes }),
            ),
            Refusal::ActiveChanged { current } => conflict(
                "the active version is not the one you saw".to_owned(),
                json!({ "reason": "ACTIVE_VERSION_CHANGED", "currentVersion": current }),
            ),
            Refusal::RequestOpen { request } => conflict(
                "a publication request is open for this workflow".to_owned(),
                json!({ "reason": "REQUEST_OPEN", "requestId": request.to_string() }),
            ),
            Refusal::DraftHasChanges => conflict(
                "the draft of the target has changes that were not published".to_owned(),
                json!({ "reason": "DRAFT_HAS_CHANGES" }),
            ),
            Refusal::Request(error) => match error {
                VersioningError::NotInState(state) => conflict(
                    format!("the request is {state}"),
                    json!({ "reason": "REQUEST_STATE", "state": state.as_str() }),
                ),
                VersioningError::AlreadyDecided => conflict(
                    "you have already decided this request".to_owned(),
                    json!({ "reason": "ALREADY_DECIDED" }),
                ),
                VersioningError::NotEnoughApprovals { have, need } => conflict(
                    format!("{have} of {need} approvals"),
                    json!({ "reason": "NOT_ENOUGH_APPROVALS", "approvals": have, "required": need }),
                ),
                VersioningError::AuthorCannotDecide => {
                    let mut e = Self::new(
                        StatusCode::FORBIDDEN,
                        ErrorCode::Forbidden,
                        "the author of a request cannot decide it",
                    );
                    e.parts.details = Some(json!({ "reason": "AUTHOR_CANNOT_DECIDE" }));
                    e
                }
                VersioningError::NotTheAuthor => {
                    let mut e = Self::new(
                        StatusCode::FORBIDDEN,
                        ErrorCode::Forbidden,
                        "only the author can withdraw a request",
                    );
                    e.parts.details = Some(json!({ "reason": "NOT_THE_AUTHOR" }));
                    e
                }
                VersioningError::PolicyOutOfRange => {
                    Self::validation("a policy asks for at most 3 approvals")
                }
            },
        };
        // The reasons are a closed set (the table above), so the label cannot grow with the data.
        let reason = refused
            .parts
            .details
            .as_ref()
            .and_then(|d| d.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("VALIDATION")
            .to_owned();
        metrics::counter!("publication_refusals_total", "reason" => reason).increment(1);
        refused
    }
}

impl From<AppError> for ApiError {
    fn from(error: AppError) -> Self {
        let denial = error.denial();
        let mut api = Self::from_app(error);
        api.denial = denial;
        api
    }
}

impl ApiError {
    fn from_app(error: AppError) -> Self {
        match error {
            AppError::Unauthenticated => Self::invalid_credentials(),
            AppError::Forbidden { permission } => {
                let mut e = Self::new(
                    StatusCode::FORBIDDEN,
                    ErrorCode::Forbidden,
                    "the caller's role does not allow this operation",
                );
                e.parts.details = Some(json!({ "requiredPermission": permission.as_str() }));
                e
            }
            AppError::NotFound => Self::not_found(),
            AppError::Versioning(refusal) => Self::from(refusal),
            AppError::SecretUnavailable { name } => {
                let mut e = Self::new(
                    StatusCode::FORBIDDEN,
                    ErrorCode::Forbidden,
                    "a secret does not exist or may not be used",
                );
                e.parts.details = Some(json!({ "reason": "SECRET_NOT_USABLE", "secret": name }));
                e
            }
            AppError::NotBound => {
                let mut e = Self::new(
                    StatusCode::FORBIDDEN,
                    ErrorCode::Forbidden,
                    "this identity is not bound to that namespace and activity",
                );
                e.parts.details = Some(json!({ "reason": "NOT_BOUND" }));
                e
            }
            AppError::Conflict(kind) => {
                let message = match kind {
                    ConflictKind::TenantSlug => "a tenant with this slug already exists",
                    ConflictKind::WorkspaceSlug => "a workspace with this slug already exists",
                    ConflictKind::NamespaceSlug => "a namespace with this slug already exists",
                    ConflictKind::WorkflowName => "a workflow with this name already exists",
                    ConflictKind::EventEndpointSlug => {
                        "an event endpoint with this slug already exists"
                    }
                    ConflictKind::EventIdReused => {
                        "this event id was already used for a different payload"
                    }
                    ConflictKind::WebhookSubscriptionName => {
                        "a webhook subscription with this name already exists"
                    }
                    ConflictKind::BrokerSubscriptionName => {
                        "an outbound broker subscription with this name already exists"
                    }
                    ConflictKind::ConnectorSlug => "a connector with this slug already exists",
                    ConflictKind::ScriptName => "a script with this name already exists",
                    ConflictKind::ScheduleName => "a schedule with this name already exists",
                    ConflictKind::RequestNotApproved => {
                        "the request is not approved with what the namespace asks for now"
                    }
                };
                let mut e = Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, message);
                e.parts.details = Some(match kind {
                    ConflictKind::WorkflowName
                    | ConflictKind::WebhookSubscriptionName
                    | ConflictKind::BrokerSubscriptionName
                    | ConflictKind::ScriptName
                    | ConflictKind::ScheduleName => {
                        json!({ "field": "name" })
                    }
                    ConflictKind::EventIdReused => json!({ "reason": "EVENT_ID_REUSED" }),
                    ConflictKind::RequestNotApproved => {
                        // It is a refusal of the publishing rules like the others, found by the
                        // transaction that would have made it instead of by the check before it.
                        metrics::counter!(
                            "publication_refusals_total",
                            "reason" => "REQUEST_NOT_APPROVED"
                        )
                        .increment(1);
                        json!({ "reason": "REQUEST_NOT_APPROVED" })
                    }
                    _ => json!({ "field": "slug" }),
                });
                e
            }
            AppError::RevisionConflict { current } => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    "the draft was changed since it was read; fetch it again and retry",
                );
                e.parts.details =
                    Some(json!({ "reason": "REVISION_CONFLICT", "currentRevision": current }));
                e
            }
            AppError::IdempotencyKeyReused => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    "this Idempotency-Key was already used for a different request",
                );
                e.parts.details = Some(json!({ "reason": "IDEMPOTENCY_KEY_REUSED" }));
                e
            }
            // design 043: the pre-check of the `inputSchema` had no permit within its wait, as a start's `Busy`
            AppError::InvalidDefinition(error) if matches!(*error, IrError::ValidatorBusy) => {
                Self::unavailable()
            }
            AppError::InvalidDefinition(error) => {
                let mut e = Self::validation(error.to_string());
                e.parts.details = Some(definition_details(&error));
                e
            }
            AppError::NotAllowed(message) => {
                let mut e = Self::validation(message);
                if message == sagat_application::worker::UNSUPPORTED_PROTOCOL {
                    e.parts.details = Some(json!({ "reason": "UNSUPPORTED_PROTOCOL" }));
                }
                e
            }
            AppError::StaleAttempt => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    "the attempt is no longer current",
                );
                e.parts.details = Some(json!({ "reason": "STALE_ATTEMPT" }));
                e
            }
            AppError::StateConflict(message) => {
                let mut e = Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, message);
                e.parts.details = Some(json!({ "reason": "STATE_CONFLICT" }));
                e
            }
            AppError::InvalidConnection { reason } => {
                let mut e = Self::validation(format!(
                    "the connection settings are not acceptable: {reason}"
                ));
                e.parts.details = Some(json!({ "reason": reason }));
                e
            }
            AppError::InvalidSchedule { reason, field } => {
                let mut e = Self::validation(format!("the schedule is not acceptable: {reason}"));
                e.parts.details = Some(match field {
                    Some(field) => json!({ "reason": reason, "field": field }),
                    None => json!({ "reason": reason }),
                });
                e
            }
            AppError::InvalidBatch { reason, field } => {
                let mut e =
                    Self::validation(format!("the batch operation is not acceptable: {reason}"));
                e.parts.details = Some(match field {
                    Some(field) => json!({ "reason": reason, "field": field }),
                    None => json!({ "reason": reason }),
                });
                e
            }
            // design 043: the reason, the pointer and the closed rule; never a value of the input
            AppError::InvalidRunInput {
                reason,
                field,
                rule,
            } => {
                let mut e = Self::validation(format!(
                    "the run input does not match the workflow's input schema: {reason}"
                ));
                let mut details = json!({ "reason": reason });
                if let Some(field) = field {
                    details["field"] = json!(field);
                }
                if let Some(rule) = rule {
                    details["rule"] = json!(rule);
                }
                e.parts.details = Some(details);
                e
            }
            AppError::InvalidStart { reason, field } => {
                let mut e =
                    Self::validation(format!("the start option is not acceptable: {reason}"));
                e.parts.details = Some(match field {
                    Some(field) => json!({ "reason": reason, "field": field }),
                    None => json!({ "reason": reason }),
                });
                e
            }
            // what a declared Update refuses before admission reads as it does on `updateRun`
            AppError::DeclaredUpdate(error) => crate::routes::declared_operations::store_error(
                error,
                sagat_domain::identity::Permission::RunUpdate,
            ),
            AppError::ResetRefused { reason, event_type } => {
                let mut e = if reason == "RESET_SOURCE_NOT_TERMINAL" {
                    Self::new(
                        StatusCode::CONFLICT,
                        ErrorCode::Conflict,
                        "the run has not ended: wait for it or reset it while cancelling it",
                    )
                } else {
                    Self::validation(format!("the reset cannot be made: {reason}"))
                };
                e.parts.details = Some(match event_type {
                    Some(event_type) => json!({ "reason": reason, "eventType": event_type }),
                    None => json!({ "reason": reason }),
                });
                e
            }
            AppError::SignalRefused { reason } => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    if reason == "NOT_WAITING" {
                        "the run is not waiting for that signal"
                    } else {
                        "the new run would not accept that signal: nothing was created"
                    },
                );
                e.parts.details = Some(json!({ "reason": reason }));
                e
            }
            // The holder is named by the route, and only to a caller who may read runs: this
            // conversion does not know who is asking.
            AppError::BusinessIdConflict {
                reason,
                reusable_after,
                ..
            } => {
                let message = if reason == "BUSINESS_ID_REUSE_REJECTED" {
                    "the reuse policy forbids a new run while the previous one is remembered"
                } else {
                    "another open execution holds this business identifier"
                };
                let mut e = Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, message);
                let after = reusable_after.and_then(|at| {
                    at.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                });
                e.parts.details = Some(match after {
                    Some(after) => json!({ "reason": reason, "reusableAfter": after }),
                    None => json!({ "reason": reason }),
                });
                e
            }
            AppError::ScheduleConflict { reason } => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    "the schedule is in a state that cannot take this request",
                );
                e.parts.details = Some(json!({ "reason": reason }));
                e
            }
            AppError::BatchConflict { reason } => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    "the batch operation is in a state that cannot take this request",
                );
                e.parts.details = Some(json!({ "reason": reason }));
                e
            }
            AppError::OutcomeUnresolved => {
                let mut e = Self::new(
                    StatusCode::CONFLICT,
                    ErrorCode::Conflict,
                    "the step's last outcome is unknown: settle it before it is repeated",
                );
                e.parts.details = Some(json!({ "reason": "OUTCOME_UNRESOLVED" }));
                e
            }
            AppError::Invalid(inner) => Self::validation(inner.to_string()),
            AppError::InvalidScript(inner) => {
                let mut e = Self::validation(inner.to_string());
                e.parts.details = Some(json!({ "reason": script_reason(inner) }));
                e
            }
            AppError::QuotaExceeded(what) => {
                // `what` is always a literal of this codebase, so the label set is closed.
                metrics::counter!("quota_exceeded_total", "limit" => what).increment(1);
                let mut e = Self::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    ErrorCode::QuotaExceeded,
                    "a limit was reached; release something and retry",
                );
                // the ceilings of feature 018 say which they are (`contracts/errors.md`)
                e.parts.details = Some(match quota_reason(what) {
                    Some(reason) => json!({ "limit": what, "reason": reason }),
                    None => json!({ "limit": what }),
                });
                e
            }
            AppError::Unavailable => Self::unavailable(),
            AppError::RegistrySilent => Self::unavailable_after(1)
                .with_reason(sagat_application::instances::REASON_REGISTRY_SILENT),
            AppError::PayloadTooLarge(what) => {
                let mut e = Self::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    ErrorCode::BadRequest,
                    "the payload is larger than this endpoint takes",
                );
                e.parts.details = Some(json!({ "reason": "PAYLOAD_TOO_LARGE", "limit": what }));
                e
            }
            AppError::Busy { retry_after_secs } => {
                let mut e = Self::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    ErrorCode::RateLimited,
                    "the platform is catching up on earlier events; retry later",
                );
                e.parts.retryable = true;
                e.parts.details = Some(json!({ "reason": "BACKLOG" }));
                e.retry_after = Some(retry_after_secs.max(1));
                e
            }
            AppError::Internal => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::Internal,
                "internal error",
            ),
        }
    }
}

impl From<ApprovalProgressError> for ApiError {
    fn from(error: ApprovalProgressError) -> Self {
        match error {
            ApprovalProgressError::NotFound => Self::not_found(),
            ApprovalProgressError::Approval(error) => Self::from(error),
            ApprovalProgressError::Storage(error) => Self::from(AppError::from(error)),
            ApprovalProgressError::RuntimeUnavailable => Self::unavailable(),
            ApprovalProgressError::AuditMismatch
            | ApprovalProgressError::CorruptProjection
            | ApprovalProgressError::SchedulerFenceLost => {
                tracing::error!(%error, "workflow approval operation failed internally");
                Self::from(AppError::Internal)
            }
        }
    }
}

impl From<ApprovalError> for ApiError {
    fn from(error: ApprovalError) -> Self {
        match error {
            ApprovalError::InvalidDecisionKey => Self::validation(
                "decisionKey must be 1..128 printable ASCII characters without spaces",
            )
            .with_reason("INVALID_DECISION_KEY"),
            ApprovalError::InvalidReasonCode => {
                Self::validation("reasonCode must be a 1..64 character machine code")
                    .with_reason("INVALID_REASON_CODE")
            }
            ApprovalError::Forbidden => Self::new(
                StatusCode::FORBIDDEN,
                ErrorCode::Forbidden,
                "the caller is not eligible to decide this approval",
            )
            .with_reason("NOT_ELIGIBLE"),
            ApprovalError::InitiatorCannotDecide => Self::new(
                StatusCode::FORBIDDEN,
                ErrorCode::Forbidden,
                "the initiating identity cannot decide this approval",
            )
            .with_reason("INITIATOR_CANNOT_DECIDE"),
            ApprovalError::IdempotencyKeyReused => Self::new(
                StatusCode::CONFLICT,
                ErrorCode::Conflict,
                "this decision key was already used for different request content",
            )
            .with_reason("IDEMPOTENCY_KEY_REUSED"),
            ApprovalError::AlreadyDecided => Self::new(
                StatusCode::CONFLICT,
                ErrorCode::Conflict,
                "the approval already has a committed outcome",
            )
            .with_reason("ALREADY_DECIDED"),
            ApprovalError::EmptyPolicy
            | ApprovalError::TooManyPolicyEntries
            | ApprovalError::DuplicateEligibleSubject
            | ApprovalError::DuplicateEligibleRole
            | ApprovalError::IneligiblePolicyRole(_)
            | ApprovalError::ExpiryNotDue
            | ApprovalError::InvalidStoredApproval => {
                tracing::error!(%error, "workflow approval operation failed internally");
                Self::from(AppError::Internal)
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = Response::new(Body::empty());
        *response.status_mut() = self.parts.status;
        if let Some(challenge) = self.www_authenticate {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static(challenge),
            );
        }
        if let Some(seconds) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if let Some(denial) = self.access_denial() {
            response
                .extensions_mut()
                .insert(crate::denial::Denied(denial));
        }
        response.extensions_mut().insert(self.parts);
        response
    }
}

/// The stable reason a script was refused, for a client to branch on.
const fn script_reason(error: ScriptError) -> &'static str {
    match error {
        ScriptError::AboveCeiling => "ABOVE_CEILING",
        ScriptError::LanguageNotBuilt => "LANGUAGE_NOT_BUILT",
        ScriptError::InvalidSchema => "SCHEMA",
        ScriptError::InvalidSource | ScriptError::InvalidLockfile => "SOURCE",
        ScriptError::InvalidMemory
        | ScriptError::InvalidCpu
        | ScriptError::InvalidWallTime
        | ScriptError::InvalidProcesses
        | ScriptError::InvalidOutputLimit
        | ScriptError::InvalidScratch
        | ScriptError::InvalidPolicy => "LIMIT",
        ScriptError::InvalidRetention => "RETENTION",
        ScriptError::UnknownLanguage => "LANGUAGE",
        ScriptError::InvalidDigest | ScriptError::InvalidVersion => "IDENTIFIER",
        ScriptError::NotATrustedArtifact => "UNTRUSTED_ARTIFACT",
        ScriptError::BundleMismatch => "BUNDLE_MISMATCH",
    }
}

/// The most refused fields one answer lists; the count of the rest is in `omitted`.
const MAX_REFUSED_FIELDS: usize = 20;

/// `details` of a refused Apache Iceberg write: the reason, the node, and the mode or the paths and classes of the
/// fields, never a value (FR-035-025).
fn lake_refusal_details(node: &str, refusal: &sagat_domain::database::LakeRefusal) -> Value {
    use sagat_domain::database::{EgressRefusal, LakeRefusal};
    match refusal {
        LakeRefusal::ModeNotAllowed(mode) => {
            json!({ "reason": "MODE_NOT_ALLOWED", "node": node, "mode": mode.as_str() })
        }
        LakeRefusal::Egress(refusals) => {
            let fields: Vec<Value> = refusals
                .iter()
                .filter_map(|each| match each {
                    EgressRefusal::Field { path, level } => {
                        Some(json!({ "path": path, "level": level.as_str() }))
                    }
                    EgressRefusal::NotComputed => None,
                })
                .collect();
            let unclassified = refusals
                .iter()
                .any(|each| matches!(each, EgressRefusal::NotComputed));
            let omitted = fields.len().saturating_sub(MAX_REFUSED_FIELDS);
            let mut details = json!({
                "reason": "CLASSIFICATION_EGRESS_REFUSED",
                "node": node,
                "fields": fields.into_iter().take(MAX_REFUSED_FIELDS).collect::<Vec<_>>(),
            });
            if unclassified {
                details["unclassified"] = json!(true);
            }
            if omitted > 0 {
                details["omitted"] = json!(omitted);
            }
            details
        }
    }
}

/// Structured detail for a rejected workflow document: paths and node ids, never document values
/// beyond the clipped fragments the codec already limited.
fn definition_details(error: &IrError) -> Value {
    match error {
        IrError::Classification(findings) => {
            // Only the errors that refused the document: warnings belong to the validate report.
            let mut issues: Vec<Value> = findings
                .iter()
                .filter(|finding| finding.code.severity() == FindingSeverity::Error)
                .take(20)
                .map(|finding| {
                    json!({
                        "code": finding.code.as_str(), "path": finding.path.as_str(),
                        "message": finding.code.message(),
                    })
                })
                .collect();
            if issues.is_empty() {
                // The findings were capped before any error fit: say what `problems_of` says.
                issues.push(json!({
                    "code": "CLASSIFICATION_TOO_COMPLEX",
                    "message": "classification carrier exceeds a fixed complexity bound",
                }));
            }
            json!({ "reason": "CLASSIFICATION", "issues": issues })
        }
        IrError::Schema(issues) => json!({
            "reason": "SCHEMA",
            "issues": issues
                .iter()
                .map(|i| json!({ "path": i.path, "message": i.message }))
                .collect::<Vec<_>>(),
        }),
        IrError::Unsupported { node, kind, .. } => {
            json!({ "reason": "UNSUPPORTED_NODE", "node": node, "kind": kind })
        }
        IrError::Pending {
            node,
            kind,
            dependency,
            ..
        } => {
            json!({ "reason": "UNSUPPORTED_NODE", "node": node, "kind": kind, "dependency": dependency })
        }
        IrError::UnsupportedDeclaration { field, .. } => {
            json!({ "reason": "UNSUPPORTED_NODE", "path": format!("/{field}") })
        }
        IrError::Expression { node, field, .. } => {
            json!({ "reason": "EXPRESSION", "node": node, "field": field })
        }
        IrError::LakeDisabled { node } => json!({ "reason": "LAKE_DISABLED", "node": node }),
        IrError::CollectionOperatorsDisabled { node, .. } => {
            json!({ "reason": "COLLECTION_OPERATORS_DISABLED", "node": node })
        }
        IrError::Operator {
            node,
            stage,
            operator,
            refusal,
            ..
        } => json!({
            "reason": "INVALID_OPERATOR",
            "node": node,
            "stage": stage,
            "operator": operator,
            "refusal": refusal.as_str(),
        }),
        IrError::LakeWriteRefused { node, refusal } => lake_refusal_details(node, refusal),
        IrError::NameMismatch { .. } => json!({ "reason": "NAME_MISMATCH" }),
        IrError::UnknownScript { digest } => {
            json!({ "reason": "UNKNOWN_SCRIPT", "artifactDigest": digest })
        }
        // Design 043: the closed issue, the keyword and its pointer, as a schema problem of the document.
        IrError::InputSchema {
            issue,
            keyword,
            path,
        } => json!({
            "reason": "SCHEMA",
            "issues": [{
                "code": issue.as_str(), "keyword": keyword, "path": path, "message": error.to_string(),
            }],
        }),
        // answered `503` before the details are built (`AppError::InvalidDefinition` above)
        IrError::ValidatorBusy => json!({ "reason": "VALIDATOR_BUSY" }),
        IrError::TooLarge => json!({ "reason": "TOO_LARGE" }),
        IrError::Malformed => json!({ "reason": "MALFORMED" }),
        IrError::EscapingBodyEdge { body, from, .. } => {
            json!({ "reason": "INVALID_SCOPE", "body": body.as_str(), "node": from.as_str() })
        }
        IrError::InvalidBody { rule, .. } => definition_details(&IrError::Invalid(rule.clone())),
        IrError::Invalid(WorkflowError::IcebergNodeNotRoot) => {
            json!({ "reason": "ICEBERG_NODE_NOT_ROOT" })
        }
        IrError::Invalid(WorkflowError::InvalidIcebergNode) => {
            json!({ "reason": "INVALID_ICEBERG_NODE" })
        }
        IrError::Invalid(WorkflowError::ExpressionByteLimit { node, limit }) => {
            json!({ "reason": "EXPRESSION", "node": node.as_str(), "limit": limit })
        }
        IrError::Invalid(
            WorkflowError::InvalidScope { .. }
            | WorkflowError::RecursiveBody(_)
            | WorkflowError::UnknownBody { .. }
            | WorkflowError::Cycle(_)
            | WorkflowError::BranchOverlap { .. }
            | WorkflowError::BranchBoundary { .. }
            | WorkflowError::SagaBoundary { .. }
            | WorkflowError::EndInsideBranch { .. }
            | WorkflowError::EndInsideSaga { .. }
            | WorkflowError::BodyDepthExceeded(_),
        ) => json!({ "reason": "INVALID_SCOPE" }),
        IrError::Invalid(_) => json!({ "reason": "GRAPH" }),
    }
}
