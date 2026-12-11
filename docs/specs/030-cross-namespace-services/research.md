---
title: "Feature 030 — Baseline, sources, decisions, gaps and owner questions"
type: record
area: specs
date: 2026-10-27
---

# Feature 030 — Baseline, sources, decisions, gaps and owner questions

Baseline investigation: 2026-10-26, on branch `feature/018-032-parity-specs` cut from `origin/develop`
at `70f09435` (release 0.2.0). Nothing of this feature is implemented. Identifier ranges allocated to
this feature: Decision 1480–Decision 1519, Gap 1480–Gap 1519, Owner question 1480–Owner question 1519; Architecture decision 0065.

## Repository evidence (verified paths)

| Observation | Where | Consequence for 030 |
|---|---|---|
| The `child` node starts a workflow "of the same namespace", resolved in the parent's namespace | `crates/domain/src/workflow.rs` (`NodeKind::Child`), `contracts/workflow.schema.json` (`$defs.child`), D36 in `docs/specs/002-durable-execution/research.md` | No cross-namespace start exists; the child protocol (reserve, create under the parent's lock, flags written by the parent) is the precedent but not reusable as is across namespaces |
| A child is created by the scheduler under the **parent's** shard; "a child that ended is reported to its parent, so its shard is the parent's" | `crates/scheduler/src/passes.rs` (`start_child`), Architecture decision 0020 §1 | Notifications to the caller are processed under the caller run's shard; admission under the handler run's shard (Decision 1501) |
| No transaction holds two run locks; the parent writes child flags under its own lock | `docs/specs/002-durable-execution/data-model.md` (lock order), Architecture decision 0030 §18–19, Architecture decision 0037 | Two-sided records with messages (Decision 1482, Architecture decision 0065) |
| Memberships are tenant-wide: one role per subject per tenant | `crates/infra-postgres/migrations/20261008000000_identity.up.sql` (`memberships` PK `(tenant_id, subject)`), `crates/domain/src/identity.rs` (`Principal`) | Roles cannot separate namespaces; the endpoint allow-list of namespaces is the crossing authority (Decision 1486) |
| The permission catalog has 48 entries and seven built-in roles | `crates/domain/src/identity.rs` (`Permission::ALL`, `Role::permissions`), Architecture decision 0036 §5 | Four additive permissions; roles unchanged (Decision 1499) |
| Errors use a closed `Error.code` of ten values refined by `details.reason`; step failures use `FailureCode` strings such as `CHILD_FAILED`, `CHILD_QUOTA_EXCEEDED` | `contracts/openapi.yaml` (`Error`), `sdks/error-catalog.json`, `crates/domain/src/execution/event.rs` | New reasons and `OPERATION_*` step codes only (Decision 1506) |
| Declared Query/Update results use a closed `resultSchema` and `disclosure: declared-business-result-v1`; classification annotations are refused there | `workflow.schema.json` (`$defs.query`, `$defs.resultSchema`), Architecture decision 0031, Requirement 016-016 | Service results need their own declaration that *is* a classification carrier (Decision 1489) |
| Classification carriers are a closed set (workflow input/output, `outputSchema` of activity, script, waitEvent, child) | Requirement 016-002 in `docs/specs/016-payload-classification/spec.md` | The `serviceCall` node must be added as a carrier, which is 016's to accept (Gap 1493) |
| A run result is stored at `end` and handed to a parent as `steps.<child>.output` | G21 in `docs/specs/002-durable-execution/research.md`, `runs.result_digest` | The handler run result is the operation result |
| Payloads are content-addressed per tenant (`payloads` PK `(tenant_id, digest)`, ≤ 256 KiB) | `crates/infra-postgres/migrations/20261009000100_execution.up.sql` | Input and result are shared by digest inside the tenant, charged once (Architecture decision 0027) |
| Durable rate buckets exist for `api_requests_per_second` and `events_per_second`, with a source kind | `quota_rate_buckets` in `crates/infra-postgres/migrations/20261024000000_durable_quotas.up.sql` | An additive resource `service_starts_per_second` with source kind `SERVICE_ENDPOINT` (Decision 1500) |
| "Endpoint" already names webhook endpoints (`/namespaces/{namespaceId}/event-endpoints`) and an audit resource type for API routes | `openapi.yaml`, `crates/domain/src/audit.rs` (`ResourceType::Endpoint`) | Use `service-endpoints` in paths and `ServiceEndpoint` in types (Decision 1498) |
| `/runs/{runId}/operations` (`operateRun`, `OperationRequest`) and "declared operations" (Query/Update) already use the word "operation" | `openapi.yaml`, `crates/application/src/declared_operations.rs` | Prefix every new type and route with `service` (Decision 1498) |
| A compensation circuit breaker exists per tenant, namespace and activity | `crates/infra-postgres/src/breaker.rs` (Requirement 003-003) | Not reused: start refusals here are local admission decisions, not remote faults (Decision 1493) |
| Internal NATS hints are AsyncAPI channels such as `sagat.v1.chain.finished.{tenant}` | `contracts/events.asyncapi.yaml`, `docs/architecture/event-schema-evolution.md` | Two additive hint channels; messages only grow |
| The SDK builder surface is in one shared spec and five builders | `sdks/SPEC.md` §7, `sdks/typescript/src/workflow.ts`, `sdks/go/workflow/workflow.go`, `sdks/python/sagat_octopus_orchestrator/workflow.py`, `sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/Workflows/Flow.cs`, `sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/workflow/WorkflowBuilder.java` | `.callService(...)` and a `service(...)` contract builder in all five |
| One conformance suite with scenario and golden files | `tests/contract/sdk-conformance/README.md`, `scenarios/`, `expected/` | New `service-*` scenarios (contracts/conformance.md) |
| Managed database nodes are root-only until per-instance pins are proven | Architecture decision 0036 §3 | Same restriction for `serviceCall` in the first increment (Decision 1496) |
| Unknown outcomes already have a vocabulary: failure code `OUTCOME_UNKNOWN`, `MARKED_FOR_REVIEW`, journal `step.needs_review`, operator `RETRY_STEP` and `RESOLVE_STEP` (`saga:override`) | `crates/domain/src/execution/event.rs`, `operateRun` in `openapi.yaml` | Effect-possible call outcomes reuse manual review and these actions (Decision 1512) |

## External semantics consulted (2026-10-26)

- Temporal Nexus overview, <https://docs.temporal.io/nexus>: a service is a named collection of
  operations; async operations start a workflow and return an operation token; sync operations must
  finish within a **10-second handler deadline**; an endpoint is a reverse proxy routing to a target
  namespace and task queue, managed in a registry; async schedule-to-close maximum **60 days** in
  Temporal Cloud; runtime access is controlled by an **endpoint allowlist of caller namespaces**.
- Nexus operations, <https://docs.temporal.io/nexus/operations>: lifecycle Scheduled → Started →
  Completed/Failed/Canceled/TimedOut; sync operations have no Started event; completion callbacks are
  attached to the handler workflow and delivered to the caller; cancelling the caller propagates to
  pending operations; schedule-to-close, schedule-to-start and start-to-close timeouts; at-least-once
  handler execution with retries; a per (caller namespace, endpoint) circuit breaker opening after 5
  consecutive retryable errors for 60 s.
- Nexus security, <https://docs.temporal.io/nexus/security>: the caller namespace is verified against
  the allowlist before routing; endpoints are reachable only inside one account; payload codecs apply.
- Nexus execution debugging, <https://docs.temporal.io/nexus/execution-debugging>: bi-directional links
  between caller and handler histories; pending operations and callbacks visible; tracing via
  interceptors.
- Cancellation types, <https://python.temporal.io/temporalio.workflow.NexusOperationCancellationType.html>:
  `ABANDON`, `TRY_CANCEL`, `WAIT_REQUESTED`, `WAIT_COMPLETED`.
- Windmill was not consulted for this feature: no equivalent of cross-workspace service contracts was
  identified, and none is claimed.

Mapping: Nexus endpoint → service endpoint; handler task queue → handler workflow binding; operation
token → derived operation id; completion callback → `COMPLETED` message; `ABANDON` → `abandon`;
`TRY_CANCEL` → `request_cancel`; `WAIT_COMPLETED` → `wait_cancelled`; `WAIT_REQUESTED` → not offered
(Gap 1494); schedule-to-close → `timeoutMs`; schedule-to-start → `startTimeoutMs`; start-to-close → not
separate (the handler run's own timeout); circuit breaker → deferral without attempts (Decision 1493).

## Decisions

- **Decision 1480 — One tenant.** Calls never cross tenants; the schema makes it unrepresentable
  (Architecture decision 0065 §1). A Nexus-like cross-account path is a different product decision.
- **Decision 1481 — Every handler is a workflow run.** Both modes are backed by a handler run of the handler
  namespace. `sync` is a contract class: pinned flat handler, timeout ≤ 60 s (default 10 s, after
  Nexus), fixed `request_cancel`. Activity, Query/Update or signal handlers would need 022 standalone
  steps or 018 business ids (Owner question 1480, Gap 1483).
- **Decision 1482 — Two-sided records and durable messages.** Caller-side and handler-side records each change
  only under their own run; messages are the shared rows (Architecture decision 0065 §2–3).
- **Decision 1483 — Derived ids.** Operation id from (tenant, caller run, node instance, call attempt); handler
  run id from the operation id; uniqueness enforced by primary keys. The call attempt (Decision 1513) lets an
  operator retry start a new operation without colliding with the first.
- **Decision 1484 — Pin the contract at publication, resolve routing at admission.** The caller's downstream
  expressions are typed by the contract; routing may change under the binding policy. An endpoint
  serves at most four revisions so that a handler team can publish a new revision while callers move.
- **Decision 1485 — Schema compatibility is canonical equality.** The operation's input and output schemas must
  equal the handler version's (classification annotations included). Equality is checkable and makes
  "no looser classification across the boundary" trivially true; subtyping is Gap 1485.
- **Decision 1486 — Explicit allow-list.** Namespace ids of the same tenant, no wildcard, empty denies, checked
  at publication, admission and completion (Architecture decision 0065 §6). Same-namespace calls need the namespace
  listed (Decision 1507).
- **Decision 1487 — Fail closed after revocation.** Removing a caller namespace or deleting the endpoint makes
  completions of operations in flight carry `OPERATION_ACCESS_REVOKED` and no value; pausing does not.
  The handler's effect class still crosses (it is metadata, not a value), so an `applied` effect goes to
  compensation or manual review (Decision 1512). Recommended default of Owner question 1481.
- **Decision 1488 — Authority.** The caller version's publisher must hold `service:call` at publication and
  when the call is scheduled (current membership, read under a share lock as in feature 017). The run
  initiator's `run:start` already authorizes running the published calls and is not rechecked. The
  handler run acts with its own version publisher's authority and the system actor
  `system:service-operation`, as event-started runs do; it gains nothing from the caller.
- **Decision 1489 — Declared, classified result.** `disclosure: "declared-service-result-v1"` on every
  operation; the output schema is closed and bounded (Architecture decision 0031 §4) and is a classification carrier,
  unlike a Query/Update result; `secret` is refused in it.
- **Decision 1490 — Failure codes.** A declared code crosses verbatim as the caller step's failure code;
  undeclared codes become `OPERATION_FAILED`; `OPERATION_*`, `CHILD_*` and platform codes cannot be
  declared.
- **Decision 1491 — Cancellation policies.** `abandon` (like the child `detach`), `request_cancel` (default, like
  the child `propagate`), `wait_cancelled` (like the child `request_cancel`). A pending `START` is
  withdrawn whatever the policy, so no orphan handler run starts after a cancellation. The IR spells
  the values in snake_case, as the child and saga policies do.
- **Decision 1492 — Deadlines.** Optional `timeoutMs` (the operation's `defaultMs`, itself 10 s for sync and
  24 h for async when the contract omits it); optional `startTimeoutMs`; ceilings 60 s (sync) and
  60 days (async); the handler run's deadline equals the operation deadline; database clock.
  Revised 2026-11-24: the node fields are named `scheduleToCloseMs` and `scheduleToStartMs`, the names
  design 045 gives the same deadlines of a leased step (Decision 030-002).
- **Decision 1493 — Deferral, no circuit breaker.** Refusals for room (paused endpoint, quotas, rate,
  concurrency) defer without consuming attempts, as Architecture decision 0012 does for events waiting for room, with a
  1 s doubling backoff capped at 60 s; non-retryable refusals end the call. A breaker protects remote
  providers; here every refusal is a local, already-known database decision.
- **Decision 1494 — Dead notifications.** Twelve failed applications (the Architecture decision 0025 attempt ceiling) make a
  notification or `CANCEL` `DEAD`, visible, alerted and redrivable. A `START` never goes dead: the
  caller's deadline withdraws it.
- **Decision 1495 — Call depth.** A `service_call_depth` on runs, inherited by children; default 4, hard 8,
  mirroring the child depth limit of D37 (feature 002), because handler runs start new trees and would
  otherwise escape the 1,024-run tree budget.
- **Decision 1496 — First-increment shape.** Root-path `serviceCall` only (`UNSUPPORTED_NODE` with dependency
  `SCOPED_SERVICE_CALL` inside bodies); handler versions with `continueAsNew` are refused for binding;
  a caller run with a call in flight cannot continue (Architecture decision 0030 §16 quiescence).
- **Decision 1497 — Trace.** Continue the caller's trace (as a child run does, Architecture decision 0017 §3) and add reciprocal
  OTel links between the computed service-call span and the handler run span; resolving a link in the
  Studio needs the viewer's own authorization in the other namespace.
- **Decision 1498 — Names.** `service`, `service endpoint`, `service call`, `operation execution`, `operation
  message`; routes under `service-endpoints`, `service-operations`; schema and type names prefixed
  `Service`.
- **Decision 1499 — Permissions.** `service:read` (admin, developer, operator, viewer), `service:publish` (admin,
  developer), `service:endpoint:manage` (admin), `service:call` (admin, developer); catalog 48 → 52;
  roles stay seven. Endpoint and allow-list changes open a path into a namespace, so they are admin-only
  like database catalog management in feature 017.
- **Decision 1500 — Quotas reuse 009/ADR-0027 machinery.** New count resources in `quota_limits` and one rate
  resource in `quota_rate_buckets`; operator ceilings bound tenant and namespace settings.
- **Decision 1501 — Shards.** `START` and `CANCEL` are processed under the shard of the handler run id;
  `STARTED`, `START_REFUSED` and `COMPLETED` under the caller run's shard (Architecture decision 0020 §1, §3).
- **Decision 1502 — Retention.** Settled messages are purged 7 days after settlement (configurable up to 30);
  records follow the retention of their runs; tombstones for services and endpoints.
- **Decision 1503 — Paused caller.** A completion is applied to a paused caller run (the step settles, its
  output is retained) but no next work is scheduled until resume, following existing pause semantics.
- **Decision 1504 — Binding policy and activation.** `active` bindings are rechecked at every admission; an
  incompatible active version refuses new starts with `OPERATION_HANDLER_UNAVAILABLE` and the endpoint
  reports the binding as incompatible. Feature 011's activation path is not changed, so no lock edge is
  added between activation and endpoints. Production endpoints are advised to pin.
- **Decision 1505 — Compensation (P3).** `compensateWith: {operation, input}` on the same pinned contract; the
  compensation is a derived `serviceCall` under Architecture decision 0010; `wait_cancelled` is required inside a saga so
  that a cancellation learns the handler outcome before the saga plans. It does not cover deadlines,
  invalid results or revocations: those settle with an effect class, and an effect-possible class is
  compensated (Decision 1512). (Corrected after the 2026-10-27 review, which found the earlier wording claimed
  more than `wait_cancelled` gives.)
- **Decision 1506 — Errors.** No new `Error.code`; new `details.reason` values and `OPERATION_*` step failure
  codes ([contracts/errors.md](contracts/errors.md)).
- **Decision 1507 — Same-namespace calls.** Allowed when the namespace allow-lists itself; useful for
  decoupling teams that share an environment.
- **Decision 1508 — No worker protocol change.** The caller node is executed by the engine; the handler is an
  ordinary workflow. No protobuf minor is allocated; SDK workers are unchanged.
- **Decision 1509 — Contract document.** A separate `kind: Service` document under the same `apiVersion`, with
  its own canonical schema file; publication is idempotent by digest.
- **Decision 1510 — Input is explicit.** `input` is required on `serviceCall` (a child defaults to the parent's
  input; crossing a boundary should not).

Decisions added after the independent review of 2026-10-27 and the coordinator decisions C1, C4, C6,
C7, C8, C10 and C13:

- **Decision 1511 — Notifications in any order.** A `COMPLETED` can be applied before its `STARTED` (same pass,
  concurrent candidates, backoff or a dead `STARTED`). CP6 therefore applies from `SCHEDULED`, deriving
  the handler run id, and a later or redriven `STARTED` is a no-op `APPLIED`. Only `COMPLETED` and
  `START_REFUSED` can be `DISCARDED`. Fixes review blocking finding 1.
- **Decision 1512 — Effect classes (constitution III).** Every settlement records `none`, `failed`, `applied`,
  `partial` or `unknown`. A caller deadline after admission first looks the outcome up: it sends
  `CANCEL` and waits at most the outcome lookup window (default 60 s, hard 15 min; the handler run's
  deadline is the same instant, so its outcome normally follows at once). An effect-possible failure is
  compensated in a saga or enters the existing manual review outside one; it never follows `onError`.
  A discarded late `COMPLETED` writes its code and class once to the call record for lookup; the record's
  state stays terminal. Fixes review should-fix 2.
- **Decision 1513 — Call attempts.** `RETRY_STEP` on a call in manual review starts call attempt n+1 with a new
  operation id; the earlier operation keeps its records and outcome. Without it a retry would collide
  with the first operation's unique handler run id.
- **Decision 1514 — Input disclosure.** `inputDisclosure: "declared-service-input-v1"` is required on the node;
  for a direct path input, publication compares each operation input field's level with its caller
  source and refuses a looser one (`INPUT_CLASSIFICATION_LOOSENED`); a source outside any carrier counts
  as `pii`; a computed expression is not compared (Gap 1496). Fixes review should-fix 3.
- **Decision 1515 — Feature 031 interplay (C7).** Registered in 031's encoded-field registry with 031's codes
  only. Superseded in substance by Decision 1661 after 031's final text: nothing encoded crosses.
- **Decision 1661 — Encoded values are refused, not carried (031 Decision 1556, Decision 1667).** A v1 envelope binds tenant,
  namespace and location in its authenticated `ctx`, so bytes made in the caller namespace cannot be
  valid in the handler namespace, and no platform component may re-encode. The operation schemas refuse
  `x-sagat-encoding` (`ENCODING_NOT_APPLICABLE`); no handler version declaring encoding can be bound;
  `serviceCall.input`/`compensateWith.input` from an encoded source are refused at publication
  (`ENCODING_CARRIAGE_MISMATCH`); an envelope at an undeclared location is refused at admission and
  withheld from a result at runtime (`ENCODING_CARRIAGE_MISMATCH` or `ENVELOPE_CONTEXT_MISMATCH`; a
  withheld result has effect class `applied`). This replaces the carriage design of the first review
  round. Fixes review should-fix 4 and aligns with 031's registry rows for 030.
- **Decision 1516 — Reset rules (C1).** `service_call.*` of finished calls `COPY` (operation id kept as
  provenance, no side rows re-created because the reset run never calls), of open calls `REFUSE`;
  `service_operation.cancel_requested` and `.completed` `EXCLUDE`; the handler `run.started` cause is
  copied as provenance and the reset run backs no operation (Requirement 030-018). 018's eligibility rule (no
  waiting step) already excludes an open call; `REFUSE` makes it explicit.
- **Decision 1517 — Lock-order slots (C4).** Aligned on 2026-10-27 to Architecture decision 0050 decision 7 as written by 018:
  handler admission takes its shard fence and the `START` row in slot 3, the handler version's
  namespace fences and memberships in 4a, the handler version's pins and then the service-endpoint
  head and allow-list entries at the end of 4b (binding resolved from an unlocked read and rechecked
  under the locks), secrets in 5, the new run and its rows in 6, usage in 8b. Caller publication takes
  memberships (4a) before the endpoint head (4b). Transitions start at 3R. The earlier text put the
  endpoint head before memberships and the `START` row in slot 2; both are corrected in the plan and
  Architecture decision 0065 decision 3.
- **Decision 1660 — One exception to decision 7.** The caller's deadline or cancellation (CP7) locks its own
  existing `START` row (slot 3) after its run (3R). Safe because the `START` row's order-(a)
  transaction (admission) never locks an existing run; listed for Architecture decision 0050 decision 7 / 018's Gap 1605.
- **Decision 1518 — Registries of 020 and 028 (C8, C13).** Operation messages and call records are a content
  store in 020's registry (`crates/infra-postgres/run-content-references.json`, purge 7 days after
  settlement, erasure hook below in data-model.md); the payload digests in messages get foreign keys
  to `payloads`. Call deadlines, start deadlines and history instants are workflow time; delivery
  backoff, settlement and purge instants are infrastructure time in `crates/infra-postgres/time-classification.json`.
- **Decision 1519 — Amendments of 016 and 029 (C6, C10).** The Requirement 016-002 amendment is stated in the spec's
  "Amendment to feature 016" subsection and joins the single consolidated amendment; the four
  permissions are additive grants that 029 lists, and 029's evaluator decides visibility when enabled.

## Readiness review (2026-11-24)

Checked against `origin/develop` at `546d5aa5` (features 018, 038, 040, 041, 042, 043 merged; 022's throughput
slice specified and being built; delivery acknowledgement at protocol 1.8 and lease withdrawal in flight).

- **Decision 030-001 — The handler run's start goes through design 043's gate.** Design 043 (Technical Plan 1)
  names feature 030 as a creating path to be checked when it is built; the type `CheckedRunInput` makes it so.
  The caller validates with the same validator at scheduling, so a refusal at admission is a schema drift
  between the pinned operation and the handler version, which Requirement 030-005's canonical equality already
  refuses at save; the gate is the backstop. Its transient refusals defer like a refusal for room.
- **Decision 030-002 — Deadline names and clock follow design 045.** `timeoutMs` meant schedule-to-close here
  and start-to-close on an activity; one name with two meanings is a trap. The node takes
  `scheduleToCloseMs` and `scheduleToStartMs` and has no `timeoutMs` or `retry` (`additionalProperties: false`
  already refuses them). An operation's failure code is matched by `onError`, never by a retry policy,
  because a new attempt is a new operation id and a new handler run (Requirement 030-010).
- **Decision 030-003 — No cross-namespace signal.** A signal to a handler run is a signal of the handler's
  namespace and follows design 045's buffered signals there when its version declares them.
- **Decision 030-004 — The `serviceCall` carrier is accepted for feature 016**, delegate (Owner decision
  2026-11-24-4): its carrier schema is the pinned operation's `outputSchema`, which is closed, bounded and
  classified; without it results stay `structure-only`, which makes the feature useless for classified data.
- **Decision 030-005 — Gap 1496 accepted for 0.3.0**, delegate (Owner decision 2026-11-24-4): taint tracking of
  computed expressions is a classification-rules-version-2 design of feature 016; the declared
  `inputDisclosure` makes the publisher accountable, and the direct-path check covers the common case.
- **Decision 030-006 — Six SDKs.** The draft named five; the Rust SDK (feature 034, Architecture decision 0070) shares the
  canonical contract, so the builders, clients and conformance cover six (Task 030-071).
- **Decision 030-007 — Architecture decision 0065 accepted**, delegate (Owner decision 2026-11-24-4): its rules held against
  today's code (no transaction holds two run locks; the inbox and outbox pattern of Architecture decision 0012 and Architecture decision 0025;
  Architecture decision 0050's lock order, now accepted); its two refinements of this review (043's gate, 045's names) are
  recorded in it.
- Stale items corrected in place: the SDK count (five to six) in the spec, plan and tasks; Architecture decision 0050 is
  accepted, not proposed; the deadline fields; the dependency list (018 and 043 built).

## Gaps

| Id | Gap | Status |
|---|---|---|
| Gap 1480 | Handler workflows that use `continueAsNew` are refused; following a handler chain to its FINAL segment (the Architecture decision 0030 §19 parent-link analogue) needs its own design and tests | Open |
| Gap 1481 | `serviceCall` inside `forEach`, `while`, `repeatUntil` bodies needs scoped operation ids and per-instance pins | Open |
| Gap 1482 | Attaching several callers to one handler run (Nexus Use-Existing) depends on 018 business workflow id policies | Open; 018's business ids are built (2026-11-14); a later increment of this feature |
| Gap 1483 | Sync handler kinds other than workflows (activity, Query/Update, signal) depend on 022 and 018 | Open; Owner question 1480 decided (a) for this increment; an Update-backed sync operation (option c) is the next increment, now that 018's Update-with-Start is built |
| Gap 1484 | Calls between namespaces placed in different regions (032) are out of scope; registration must refuse them once placement exists | Open, depends on 032 |
| Gap 1485 | No compatible evolution of schemas (subtyping); a new schema means a new revision and republished callers | Accepted for the first increment |
| Gap 1486 | Contract and endpoint changes are not routed through publication approval in protected namespaces | Closed 2026-11-24: Owner question 1482 decided (b), Requirement 030-040, Task 030-072 |
| Gap 1487 | Handler expressions cannot read operation metadata (`operation.*`); the deterministic handler run id gives stable activity keys | Accepted |
| Gap 1488 | Per-service or per-endpoint ACLs and folders belong to 029 | Open, depends on 029 |
| Gap 1489 | Services and endpoints are not part of 011 GitOps manifests | Open |
| Gap 1490 | The 028 time-skipping test environment must cover service calls when it exists | Open, depends on 028 |
| Gap 1491 | No public-API (non-workflow) callers and no HTTP callback transport between cells | Accepted (out of scope) |
| Gap 1492 | All latency and throughput figures are unmeasured; only ceilings are specified | Open (Success criterion 030-014) |
| Gap 1493 | The `serviceCall` node is not yet in 016's closed carrier set; until 016 accepts it, results are `structure-only` for disclosure | Decided 2026-11-24 (Decision 030-004): the carrier is accepted for the consolidated Requirement 016-002 amendment, built by Task 030-069 |
| Gap 1494 | The `WAIT_REQUESTED` cancellation type is not offered | Accepted |
| Gap 1495 | Blob descriptors cannot cross namespaces; inputs and results are inline ≤ 256 KiB | Accepted for the first increment |
| Gap 1496 | A computed `serviceCall.input` expression is not compared field by field with its sources (no taint tracking, Decision 283 of 016); the publisher's `inputDisclosure` is the only control. Owner gap: revisit with 016 rules v2 | Accepted for 0.3.0 (Decision 030-005); revisit with 016 rules version 2 |
| Gap 1497 | Encoded values cannot cross namespaces in v1 (Decision 1661, 031 Decision 1667): a team that encrypts a field cannot pass it to a service operation. Needs 031's delegation design (customer key policy for a pair of namespaces plus re-encoding outside the platform), 031 Gap 1536 | Open, depends on 031 |

## Owner questions

- **Owner question 1480 — Handler kinds for sync operations.** Decided 2026-11-24: (a), delegate (Owner decision
  2026-11-24-4). One durable path that is already testable ships in 0.3.0; an Update-backed sync operation
  (c) needs its own disclosure design for an Update result read from another namespace (Architecture decision 0031), and is
  the next increment (Gap 1483). The question as it was asked: Options: (a) short flat handler workflows only, now
  (recommended default: one durable path, already testable, no dependency); (b) wait for 022
  standalone steps and offer activity-backed sync handlers; (c) also offer declared Query/Update of a
  run addressed by business id after 018. The specification applies (a).
- **Owner question 1481 — In-flight results after revocation.** Decided 2026-11-24: (a), delegate (Owner decision
  2026-11-24-4). Revocation that still delivers values contradicts constitution principle V (fail closed);
  the effect class is still delivered, so a caller's saga can compensate. The question as it was asked: When a caller namespace is removed from the
  allow-list or the endpoint is deleted while operations run: (a) fail closed — deliver
  `OPERATION_ACCESS_REVOKED` and no value (recommended default, constitution V); (b) deliver results of
  operations admitted before the change. Pause never affects operations in flight. The specification
  applies (a).
- **Owner question 1482 — Approval for contract and endpoint changes.** Decided 2026-11-24: (b), delegate (Owner decision
  2026-11-24-4), Requirement 030-040. A binding change decides which code serves another team's calls; in a namespace
  that asks for approvals, letting it bypass approval is a governance hole that an enterprise customer will
  find before we do. The flow exists (feature 011), so the cost is one request kind per document. The
  question as it was asked: In namespaces whose publication policy asks
  for approvals (Requirement 011-003): (a) not in the first increment; changes are admin-only and audited
  (recommended default, Gap 1486); (b) route contract revisions and endpoint revisions through the
  publication-request flow. The specification applies (a).
