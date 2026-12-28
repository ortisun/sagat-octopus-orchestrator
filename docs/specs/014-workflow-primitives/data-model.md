---
title: "Data model: accepted durable primitive design"
type: record
area: specs
date: 2026-10-14
---

# Data model: accepted durable primitive design

**Status**: Architecture accepted by Architecture decision 0030/0031/0032. No tables, events, SDK methods or runtime
guarantees are implemented by this document. Fields/constraints below are the implementation design;
release requires the named runtime evidence.

## 1. Definitions and bounded values

Wire documents remain adapter types; the domain uses typed IDs, bounded values and expression
interfaces. A typed business-value tree may represent state, but domain rules must not depend on
`serde_json`. Reuse existing tenant, namespace, run, node, version, deadline and failure types.
The tables describe semantic entities, not a mandate for parallel Rust DTO/model hierarchies.
Definitions remain `WorkflowDefinition`/`Node`/`NodeKind`; runtime activations remain `StepState`
inside `RunState`. “Primitives” names product capabilities, not a new generic Rust node type.

| Entity | Fields / relationships | Validation rules |
| --- | --- | --- |
| Structured node configuration (extends Node/NodeKind) | Pinned workflow definition and capability requirements, node id, kind, body reference, output/carry expressions, limit policy | `nodeId` remains 1..64 permitted ASCII characters; each scope is structurally acyclic; body references cannot form recursion. |
| BodyDefinition | Local nodes, entrypoint, explicit return boundary, optional nested scope | Wire shape is `{entrypoint,nodes}` with exactly one `{id,type: "return",result}` node and no return successor. Body has one entry and one logical return; no edge enters from or exits to another body; workflow `end` and `continueAsNew` are forbidden inside bodies. Local node count contributes to the existing 10,000 definition-node ceiling. |
| Workflow/node limits | Node limits maxItems, maxConcurrency, maxIterations, timeoutMs; top-level optional `limits` with maxInstances/maxDepth | `maxItems` and `maxIterations` are integers in 1..10000; `maxConcurrency` is 1..256; `maxInstances` is 1..100000; `maxDepth` is 1..8; `timeoutMs` is 1..31622400000. Required applicable node limits cannot be omitted. Top-level `limits` defaults omitted maxInstances/maxDepth to 100000/8; tenant policy may lower them. |
| SwitchCase | Stable case id, predicate expression, target node | 1..32 ordered cases; case ids unique within switch; mandatory default; effective 1024-byte evaluator source limit applies (the domain wrapper's 2048-byte bound does not expand it). |
| StateDefinition | schema, initial expression, Query/Update declarations with explicit disclosure policy | At most 32 queries and 32 updates; names use existing 1..128 activity-name rules; state and operation result values are at most 256 KiB each. Result schemas are closed/bounded; each operation declares `disclosure: declared-business-result-v1` (Architecture decision 0031). |
| ApprovalPolicy | subject ids and built-in role names, excludeInitiator, timeout | Between 1 and 32 total subjects/roles; subjects are members of the run's tenant/namespace; roles are only `admin`, `developer` or `operator` (never `viewer`, `worker`, `runner`). Custom roles and identity-provider groups do not exist (G39, feature 013), so a narrower approver set lists subjects. `excludeInitiator` defaults true. No dynamic arbitrary role-expression callback. |
| ChainPolicy | maxSegments, timeoutMs | `maxSegments` is 1..10000, including the initial run; `timeoutMs` is 1..31622400000; both required on definitions containing continuation. |

The 256 KiB value / 4 MiB retained per-run / 8 MiB task-context limits continue to apply in addition
to item counts. Snapshot, carry, outputs, update state/receipts and compensation inputs are charged;
no implicit exemption for nested scopes. Blob references keep immutable digest, length and schema
association and require authorized run binding. Collection input is a bounded array: no iterator or
external network fetch in the scheduler. Reading a captured blob through a bounded adapter does not
change membership; digest/schema validation precedes admission.

## 2. Instance identity and scope state

**Execution instance identity**: `ExecutionInstanceId` in `execution/instance.rs` is the run-local
key `{path,node}`; `RunState` owns the run id. Application/storage context completes the unique
persisted identity `(tenantId, namespaceId, runId, instancePath, definitionNodeId)`.
`instancePath` is a typed sequence of `(scopeNodeId, iterationIndex)` pairs; root path is empty,
indices are zero-based integers in 0..9999 and path depth is at most 8. IDs are not constructed by
concatenating user strings. Existing root UUID/effect-key derivation is preserved byte-for-byte;
nonroot derivation uses a domain-separated, length-delimited encoding of the typed identity. Retry attempt/generation is a separate dimension and never changes the
logical instance or effect idempotency key. Every lease, result, timer, subscription, compensation
reference and journal event that addresses a dynamic node carries the instance identity.

The projection restore API accepts the full typed instance key and preserves equal definition-node
names at different paths; its legacy restore form maps old rows to the empty path. Run finalization
must inspect every restored instance, including scoped ones. This does not by itself enable scoped
execution: commands, planner transitions, leases and journal addressing must all carry the same key
before a nonroot instance can be scheduled.

The locked PostgreSQL reader reconstructs each projected step from its stored path arrays, validates
the bounded typed path and retains root and scoped rows independently. Definition lookup follows
each path owner through its declared collection body, checks the member index against that owner's
limit and resolves the final local node in that body. These are read-side foundations; writes and
worker task addressing remain root-only until their transaction and protocol gates pass.
The application graph snapshot also retains the full identity of each projected step; the current
HTTP graph renderer still presents only the legacy root graph and needs scoped node IDs and edges
before it can claim complete dynamic topology.

`AddressedRunEvent` pairs a typed path with the existing journal event vocabulary. The reducer
currently permits scoped release, lease and start on a restored instance and keeps attempt fences
independent across equal local node names. Scoped completion, routing and replay from an empty
journal remain unsupported until durable admission events and the full writer/worker path exist.
The explicit `JsonIrCodec::parse_structured` checks and canonicalizes v1 collection bodies and
limits for contract validation. The production parse used by publication still rejects structured
declarations, so a validated body cannot enter execution prematurely.
`RunData` retains outputs under `ExecutionInstanceId`, keeping equal local names in separate paths
distinct after database reload. Existing expression contexts read only the empty-path root outputs;
scoped evaluator contexts and output staging still need typed effects and worker targets.

**IterationScope**: owner instance, kind (`COLLECTION`, `WHILE`, `REPEAT_UNTIL`), lifecycle,
captured input/state reference, cardinality, admitted cursor, completed count, next iteration index,
effective limits, original deadline, reserved slots and ordered result references. Collection
membership is immutable after `ScopeEntered`; duplicate equal item values remain distinct indices.
Only admitted iterations allocate work. Unique `(scopeInstanceId, iterationIndex)` prevents duplicate
admission. Scope lifecycle is `OPEN -> DRAINING -> SUCCEEDED|FAILED|CANCELLED`; `OPEN` may transition
directly to success for an empty collection/false while. DRAINING never admits new iterations.

**IterationCheckpoint**: scope/index, input reference, terminal body outcome, body result, carried
state and condition result, committed journal sequence, return instance. One checkpoint per index.
For `while`, pre-test false ends with initial/current carry; for `repeatUntil`, post-test true ends
with new carry. At each completed body evaluate `carry` against previous carry/body result, then
predicate against new carry. For while the predicate is checked before every body; repeatUntil only
after each body. Carry and condition values are persisted in one transition so restart cannot use
a newer state to change the route. Conditions must return boolean; errors fail with EXPRESSION_ERROR.

Iterations run sequentially for loops. An optional durable delay applies only when another iteration
is needed, after its continuation decision and before that next body's admission. Check the limit
before scheduling the delay: completing iteration `maxIterations-1` and needing another produces
ITERATION_LIMIT. The deadline competes with transitions under the same run lock; timeout first
commit wins, cancels later admission and begins normal drain/compensation.

Collection slots cover active iteration instances, including waits/retries and unreconciled unknown
outcomes. Admission requires an available scope slot **and** tenant-wide active-iteration/task
capacity across all runs. Empty items do not consume a slot. Temporary capacity pressure leaves
work durably waiting for fair scheduler admission; declared hard budget exhaustion fails before
admission with the typed budget error. Reclaim only terminal/drained slots, transactionally.
A policy reduction stops new admissions above its new ceiling but does not kill accepted work.

The scheduler's `quota_ceilings.resource = 'iteration_concurrency'` remains valid alongside database
policy resources when features 014 and 017 are combined. Additive migration
`20261209000000_iteration_ceiling_compatibility` restores that combined allowlist without editing
earlier migrations. Its rollback refuses existing iteration-ceiling configuration; an operator
must withdraw it explicitly. Other quota configuration survives rollback and reapplication.

`maxInstances` is a shared lifetime admission budget. Each forward activation charges one unit and
reserves one for each possible declared compensation/reconciliation identity; reservations immediately
consume budget and are not reused even if the derived work is never needed. A derived activation
uses its reservation without a second charge, and retries keep the same identity. Control/scope/
return instances each cost one unit. These reservations remain usable for accepted obligations after
policy reduction or forward-budget exhaustion; byte limits still apply to their values. Mandatory
terminal/drain metadata remains writable when forward payload admission is closed.

Scope slot accounting and tenant execution capacity are distinct. The admission implementation must
reserve descendant capacity or avoid charging suspended ancestors against all capacity needed by
nested scopes; low-capacity/reduction tests are required before nesting is enabled. A quota must not
create a permanent parent-waits-for-child/child-waits-for-slot cycle. No measured capacity or progress
guarantee follows merely from these design ceilings.

**EffectRecord**: existing effect identity extended by full instance identity and committed
completion sequence. Compensation keeps the existing rule (Requirement 003-002, Architecture decision 0005,
`saga::reverse_dependencies`): reverse topological order that respects branch independence, not
reverse completion order. Applied to scopes: within one iteration, the body's reverse topological
order; between iterations of a collection, no order, because iterations are independent branches
(they may compensate concurrently within `maxConcurrency`); between iterations of a sequential loop,
reverse iteration order, because iteration `k+1` depends on the carry of `k`. Architecture decision 0030 accepts this refinement of Architecture decision 0005. Unknown effects reconcile before retry. A parent scope cannot
claim drain complete while a child instance still has an unknown effect or unresolved compensation.
Failed compensation retains MANUAL_REVIEW/PARTIAL semantics; a loop failure cannot overwrite it with
a simpler FAILED outcome.

## 3. Approval request and receipt

**ApprovalRequest**: opaque request id, tenant/namespace/run/instance, pinned policy, initiator subject,
opened sequence, absolute deadline, status (`PENDING`, `APPROVED`, `REJECTED`, `EXPIRED`, `CANCELLED`),
winning receipt id and outcome sequence. Unique owner instance. No process/worker is reserved.

**ApprovalDecisionReceipt**: request id, decision key, canonical request hash, actor id, decision
(`APPROVE`, `REJECT`), reason code and result. `decisionKey` is 1..128 permitted ASCII characters;
`reasonCode` is optional 1..64 permitted ASCII characters; free-text reasons are not accepted.
Unique `(tenantId, requestId, decisionKey)`. Actor identity is read from auth, never accepted from a
body. Identical key/body returns the same authorized receipt; changed body returns `CONFLICT` with
reason `IDEMPOTENCY_KEY_REUSED`. A different key after a winning decision returns `CONFLICT` with
reason `ALREADY_DECIDED`. Unauthorized requests create redacted security audit evidence but no
decision receipt.

The initiator is the run's recorded `startedBy` (for a continuation successor, the chain's original
one). When it is a machine identity (a trigger, a worker), exclusion removes no person; documentation
says so rather than implying separation of duties for machine-started runs.

At activation compute deadline once from committed time and policy. It makes timer expiry eligible;
it does not reorder a previously racing decision transaction. Response, expiry and cancellation
serialize on the request/run and transition out of PENDING once. A losing internal expiry is an
audited no-op; an external conflicting response gets the typed conflict. Approval/rejection/expiry
output carries only outcome, decision timestamp, actor id when authorized and reasonCode, all under
its declared schema. It never includes credentials, memberships or full policy evaluation details.

## 4. Workflow business state and operations

**WorkflowState**: owner run, immutable definition state schema, initialized value/reference,
state revision and the run version (`Run.version`, the existing count of applied journal events)
of its last change. Initialization is atomic with run start. State revision starts at 0 and
increments exactly once per successful Update. In the first increment only an Update changes
declared state: workflow nodes read `state` in their expressions but cannot assign it, and no node
waits on a state predicate. Both are pending decisions, not implied features. `expectedStateRevision`
is the Update's optimistic-concurrency token. It conflicts only with another Update, unlike the run
version, which every activity completion and timer moves.

**Value disclosure**: Architecture decision 0028 continues to govern structural inspection. Architecture decision 0031 separately
accepts `declared-business-result-v1` for explicitly declared Query/Update results and receipt replay.
Each operation has a closed bounded result schema and explicit disclosure declaration; namespace
run:query/run:update grants authorize all declared operation names, not a per-name ACL. Ordinary
graph/SSE/journal/audit/telemetry remain payload-free. Results use no-store responses and current
authorization plus successful audit, with no secret capability in the evaluator. Security and
conformance evidence still block release.

**QueryDefinition**: name, argument schema, closed bounded result schema, expression and required
`disclosure: declared-business-result-v1`. Query evaluates against one
consistent persisted snapshot with `{input, state, completedResults, args}`; secrets, live leases,
credentials and non-authorized payload fields are unavailable. Returns result, `runId`,
`runVersion` and `stateRevision`; it never updates workflow journal/state. Authorized query access
is audited in an access-audit record, with no arguments/results. Query on retained terminal state
is allowed; removed state returns `NOT_FOUND`. Limits/schema failures return typed errors.

**UpdateDefinition**: name, argument schema, optional validator expression (default true), state
expression, result expression, closed bounded result schema, bounded declared-state schema and
required `disclosure: declared-business-result-v1`. Evaluation order: validate arguments,
check expected state revision, evaluate validator, compute new state, validate state, compute result
and validate result. Expressions see the same pre-state and arguments; result may explicitly
reference `newState`. They cannot call activities, invoke children, wait or cause external effects. The existing evaluator
limits source to 1024 bytes, 256 tokens, depth 16, literal lists to 64, constructed/concatenated lists
to 4096 and generated strings to 64 KiB. There is no object/map literal or mutation operator; selecting
an existing object such as args/state is supported. Referencing a 10,000-element collection is
separate from constructing a CEL list and requires bounded materialization/byte evidence.

**UpdateReceipt**: tenant/namespace, address scope (`RUN` or `CHAIN`), target id, operation name,
`updateKey`, canonical request hash, actual applied run id, status (`APPLIED`, `REJECTED`), rejection
code or result reference, before/after state revision, run version at commit and actor id.
`updateKey` is 1..128 permitted ASCII characters; expected state revision is an optional
nonnegative integer. The hash includes operation, arguments, expected state revision and expected
current run id, excluding trace/request ids.
Unique `(tenantId, namespaceId, addressScope, targetId, updateKey)`; reusing a key for another
operation also conflicts. Schema/authorization/rate failures before operation admission have no
receipt; admitted business-validator/revision rejections have stable rejection receipts and audits.
Transient infrastructure failure leaves no committed receipt and is retryable with the same key.

New Update operations are allowed only in RUNNING/WAITING. PAUSED, COMPENSATING, MANUAL_REVIEW,
CANCELLING and terminal states reject new operations. An authorized replay of an already stored
receipt is returned regardless of later run state. A successful update emits `StateUpdated` and
commits all records together; it creates no task, timer or subscription. A rejected update changes no
business state and emits no workflow state event, but its receipt/audit is durable. No intermediate
ACCEPTED state is exposed: an operation is atomically APPLIED or REJECTED.

## 5. Execution chain and continuation

**ExecutionChain**: tenant/namespace, `chainId` (initial run id), current run id, segment count,
maxSegments, original chain deadline, current/final outcome, cancel-requested flag and revision.
Unique chain head; every run has additive chain metadata, with singleton behavior when it never
continues. Retain the definition version and initiating identity. Chain lifetime/admission charges
are separate from per-run retained-data limits; continuation cannot renew the original deadline or
reset tenant usage/rate/retention counters.

**ChainSegment**: chain id, segment index (0..9999), run id, predecessor id, optional successor id,
completion kind (`FINAL`, `CONTINUED`), explicit transfer references and parent-child link if any.
Unique `(tenantId, chainId, segmentIndex)`, unique predecessor and at most one successor per run.
A continued old run is `SUCCEEDED` with `completionKind=CONTINUED`; final success is SUCCEEDED/FINAL.
Other terminal outcomes are FINAL. This distinguishes segment completion from process completion.

A continuation boundary is legal only in the top-level workflow graph, with no unfinished sibling
scope, activity lease, child, timer, subscription, approval, unknown external outcome or
compensation obligation. There is no pending-message state to drain: a signal is accepted only by a
step already waiting for it and consumed in that transaction (`signalRun` in the canonical OpenAPI),
so an open wait is the only message obligation and it already blocks the boundary. It is outside
saga bodies. A completed saga with no remaining obligations is allowed. Normal finalization rules
ensure abandoned branches are drained before this check; no implicit cancel-and-continue shortcut
exists.

Transfer expressions select successor input and state; their schemas, sizes, blobs and authorization
are validated before commit. The successor uses the same immutable definition version. The handoff
records old completion, new run/state/initial work, chain head/revision, lineage, quota accounting,
audit and outbox together. If maxSegments would be exceeded, the boundary fails with CHAIN_LIMIT;
if required quota is temporarily unavailable, it remains durably waiting before handoff; the old run
is not marked complete. Original deadline remains enforceable while waiting.

A parent awaiting a child follows its child's chain to FINAL; intermediate segments never emit
`ChildSucceeded`/`ChildFailed`. A durable parent child-instance link stores the original parent
instance, child chain id, cancellation latch, final outcome and settlement marker. Parent cancellation
writes that link under the existing child policy; every handoff checks its latch under lock and
cancellation reconciliation targets the current segment. Child lineage/head changes are atomic;
final outcome is applied once under the original parent instance and the parent's scheduler fence.
Parent and child transitions each lock their own chain/run then the link, never the other's run.

Tree budget: every run with the same root counts against the existing child-run tree budget
(`MAX_TREE_RUNS` = 1,024, all runs ever created under the root, depth at most 8). A successor of a
continuing child is a new run under the parent's root, so a child chain's segments consume that
budget; reaching it fails the boundary with the existing tree-limit failure, whatever `maxSegments`
allows. A successor of a root run starts its own tree, because its predecessor is quiescent. Children
started inside collection bodies consume the same budget per iteration. Lifetime tree/chain admission
counters survive retention; deleting a segment or child cannot replenish either budget.

Chain lineage is distinct from the existing `rerunOf` (RERUN_AS_NEW). A rerun of any segment starts
an independent run with `rerunOf` set and a new singleton chain; it never joins or forks the old chain.

## 6. Transaction boundaries

All rows/FKs/uniqueness include tenant and namespace where applicable. All writes use cancellation-
safe begin and run journal CAS. Scheduler-originated transitions validate current scheduler
owner/fence; worker completions validate lease token, attempt and generation. Authenticated HTTP
commands serialize on run/chain and current authorization without acquiring a scheduler lease. The transaction includes applicable quota deltas and audits.

| Transition | One transaction MUST contain | Crash/retry invariant |
| --- | --- | --- |
| Enter collection/loop | captured source/carry, scope record, first decision, admitted instances/tasks/timers, journal, outbox | No re-snapshot or duplicate first iteration. |
| Complete iteration / admit next | fenced result, checkpoint, slot release/reservation, scope status, next tasks/delay, journal, outbox | No duplicate result, free slot or next iteration. |
| Choose switch case | selected case/result, chosen successor tasks, journal, outbox | Replay never reruns choice. |
| Open approval | request/policy/deadline, waiting state, timer, journal, audit, outbox | Pending request and expiry cannot be separated. |
| Decide/expire/cancel approval | winner/receipt, audit, timer cancellation, selected successor or run drain, journal, outbox | One winning outcome, losing transition audited. |
| Apply Update | receipt/result, new state/revision, run journal, audit, outbox notification of the change | Lost response can replay the receipt; no result without state; no task is scheduled by it. |
| Reject admitted Update | rejection receipt and audit under same run/chain lock | Stable rejection; no business-state mutation. |
| Continue | predecessor terminal event, successor/start/state/tasks, links/head, parent lineage, transfers, audit, outbox | Zero or one successor; never a terminal predecessor with missing successor. |
| Chain-target command | chain head resolution, dedup receipt/inbox, current-run mutation and all its records | Rollover cannot split resolution from application. |

For a collection snapshot, entry also retains the canonical bytes of each captured item under
its digest in that transaction. Admission reads those bytes by the pinned digest; it must not
depend on a caller preloading individual items or accept an existing digest row with different
content.

For chain-capable runs, lock order is chain, its current run, then applicable ownership/admission fences and ordered
subordinate resources. Preserve the existing run → shared drain fence → session row → sorted
activity quota order; creation takes the tree-admission advisory lock before its subordinate
resources. Handoff inserts a new successor without taking two existing run mutation locks. Architecture decision 0037 permits
only its early stable-parent identity KEY SHARE under immutable initial/head/link ancestry. Direct-run mutations
for a chain member use the same chain-before-run order.

Initial child reservation takes a parent `FOR NO KEY UPDATE` lock before the lifetime tree
advisory lock. It still excludes parent mutation/duplicate reservation but admits foreign-key
`KEY SHARE` checks on stable run identities. Creation and evaluated handoff retain new input
and initial-state payload rows after namespace/tenant active-run admission; payload uniqueness
can block on an uncommitted equal digest. The two focused admission barriers cover these edges.
The source inventory separately records
the accepted narrow Architecture decision 0037 guard exception and remaining prefix gaps; this is not a complete
lock-DAG acceptance or permission to activate nested groups.

Parent transitions lock their own chain/run then child-instance links; child handoff/finalization
locks its own chain/run then its link. Neither takes the other chain/run mutation lock. Architecture decision 0037 permits the child handoff's early
parent KEY SHARE solely for stable identity protection, without mutable-parent authority. Link cancellation/final
outcome state is authoritative across rollover, preventing cancellation loss or premature parent
completion. Legacy parent-first child creation and child-row UPDATE paths retain their behavior
until explicitly migrated; do not mix their locks into this protocol or impose sorted run IDs on
them. A scheduler parent notification checks the parent's shard fence.

Current parent cancellation/settlement mutates a matching chain link without updating the child
run's `parent_settled`/`parent_cancel` flags. The same transaction falls back to legacy flags only
when no link exists, with tenant/child/own-parent predicates. Initial child creation/link insertion
is excluded by the parent's existing lock. Architecture decision 0037 accepts only the existing early parent identity
guard, with immutable ancestry and no lock upgrade or mutable parent-state decisions. The
remaining lock graph and group transaction design stay open; nested capacity is not enabled.

No caller response acknowledges a mutation before commit. Query uses a consistent read snapshot;
a read audit must succeed before returning its data, without adding a workflow transition.

## 7. Retention, migration and recovery

Receipts and chain links remain available through the applicable run/chain retention window;
return `NOT_FOUND` after authorized retention removal, never recreate a prior mutation using
an expired receipt. API docs must state this finite deduplication window; no infinite idempotency
promise. Garbage collection checks live chain, child, saga and blob references before deletion.
Snapshot/checkpoint storage is charged and deleting one segment cannot strand the active chain.

Both existing and extended definitions use IR v1. Capability requirements are derived from the
immutable published definition; persisted path and chain fields explicitly identify runtime state.
Do not infer a run's lock/event protocol from `apiVersion`, automatically migrate an active legacy
run, or attach chain semantics simply because a new reader is installed.

Migration adds nullable/defaulted root identity and completion fields for old rows, tenant-scoped
constraints and new primitive tables. Old journal events replay to the empty root path; never rewrite
history or assign new meaning to old event types. New events are versioned. Rollback disables new
starts/publications but retains compatible readers until all runs using the new capabilities have drained.


## Current-instance charge projection (integrated execution)

`run_instance_usage.charged_instances` materializes the exact predicate used by
`RunState::charged_instances`: every scoped step contributes one; a root contributes unless its
status is `PENDING` or `CANCELLED`. This is a current-state projection, so root cancellation can
reduce it. It does not replace or release `admitted_instances`, `reserved_instances` or
`retired_reservations`, which remain the lifetime admission authority.

Migration `20261207000000` backfills under writer-excluding table locks taken in run/step/usage
order, then installs an always-enabled trigger. Insert, status/path change and deletion update
the tenant/run row in the same transaction as the step; rollback undoes both. Retry and heartbeat
updates with an unchanged contribution add nothing. The scheduler frontier reads this single
keyed row instead of counting all historical step entries. The migration pauses writers during
the initial backfill; no online migration or bounded total runtime is implied. Other remaining
bounded worker/control/finalization requirements remain tracked in tasks.md.


## Bounded effect commands and global work facts (integration checkpoint)

`PathExecutionState` and `RunState` share effect/review transition validation and mutation, plus
one scoped command policy for failed attempts, lookup verdicts, retries and operator decisions.
The complete run remains the replay oracle. A path never borrows another iteration's step or
compensation authority. Unknown outcomes request the declared lookup or wait for a person under
the existing policy; exhausting compensation retries never means success.

`RunWorkSummary` retains four existential facts: active work (including pending), live work,
waiting work and operator review. Its checked constructor rejects contradictory facts. A path
snapshot contains the facts for **other paths**, plus the run-wide compensation flag; local work
is folded into them after each event. Both representations use the same global status precedence.
Resolving one local review therefore cannot hide an unresolved review elsewhere, and unrelated
live work still keeps the run runnable. These facts do not decide global terminal finalization.

PostgreSQL reads these facts with local/ancestor state, tenant/run predicates and partial indexes
over open/live/review work. `load_path` prepares a read-only repeatable-read snapshot; `begin_path`
compares that revision under the run lock before a prepared mutation. Metadata/worker commands
instead use `begin_current_path`, locking the run before reading the complete current path on the
same connection. Migration `20261208000000` adds the live/review/root-saga indexes; existing
open/waiting/scoped-saga indexes are reused. Both paths sample mutation time after the required
lock and preserve their distinct revision contracts.

Scoped expiry/retry, claims, heartbeat and inline completion/failure now consume these ports.
Inline compensation/reconciliation uses the shared pure policy; a completed loop's absent active
iteration is a false ancestor-active flag, while derived saga authority remains independent.
Reports consult `run_instance_usage.logical_output_bytes` under the run lock instead of loading
historical values to check the aggregate budget. The writer keeps its independent exact byte
charge, output references, journal, projection, outbox, audit and receipt in the same transaction.
Provider output scans close the transaction before I/O, then recheck current authority/lease and
secret version snapshots. Current membership, binding and echoed step identity precede receipt
replay for ordinary Root and scoped reports.

Scoped secret resolution shares one handoff policy with Root resolution over their respective
transaction lifecycles. Both phases of a scoped resolution read only its current exact path,
including live lease, current binding/membership, worker pools and publisher ACL/version snapshots.
Provider reads happen between committed transactions; no value is handed out until a successful
audit commits after rechecking authority and unchanged inputs. A scoped audit includes its complete
logical step UUID, so repeated delivery within one attempt collapses without collapsing another
iteration of the same definition node. Root audit text and legacy attempt semantics remain stable.

Scoped blob read/upload checks and report-scope lookup also use current exact-path state. Actual
blob bytes remain subject to the existing object/catalog service and namespace boundary. Uploads
by steps declaring secrets retain their typed content-scanning refusal; no capability is granted
over cancellation. Report-scope lookup intentionally needs current authority and identity without
requiring an unexpired lease, because receipt replay has a separate lifecycle. These changes do
not enable scoped blob completion.

Blob completion, broader scoped control nodes, global/ancestor drain and root finalization still
need their remaining consumer integration and larger workload/fault evidence. These current consumers do not establish a 10k/100k capacity claim.


### Ordinary root sources for collections

A plain root activity prefix may now precede the existing collection chain. Its inline array or
committed output blob is selected by `steps.fetch.output` in the owner's root context, then captured
by the existing bounded source port. A body may also name its activity `fetch`; the same expression
in its return resolves its own path's output. Root and scoped outputs, binding checks, step UUIDs
and task contexts retain their separate identities. Prefix error/effect/managed-database policies
and activity successors remain unsupported. No persistence schema or worker minor changes.


## Pure capacity lifecycle prerequisite — 2026-10-18

The isolated A1 domain model adds `CapacityGroup` without changing persisted schema or enabling
nesting. Its constant-size header contains immutable group/tenant identity, revision, possession
epoch, active-member count and Vacant/Held(member)/Retired possession. Each command consumes only
the selected member's group-bound NeverSeen/Active/Finished snapshot, provided consistently by a
future own-authorized transaction. The complete logical registry is not loaded on every command.
Joining/finishing advances revision; only changing possession/retirement advances its epoch.
Finishing a holder leaves a recoverable vacancy; finishing a non-holder preserves the current
holder epoch. Last-member settlement retires once. Failed/stale/foreign operations are inert,
including integer exhaustion. Child CONTINUED does not settle its logical membership.

`crates/domain/tests/capacity_groups.rs` compares these bounded transitions with a full-map registry
oracle over1024 fixed-seed histories. This model supplies no execution permission or authority
proof: actual registry uniqueness/restoration, caller quiescence/settlement, quota projections,
full lock ordering, persistence/crash recovery and mixed-version fencing remain B/C prerequisites.
No table or public usage-counter reinterpretation follows from this model alone; general nested
publication remains closed. See `tasks/project-completion/capacity-group-lifecycle.md` and its
bounded review/evidence rather than the rejected whole-protocol drafts.

## Capacity after a policy reduction — 2026-10-26

Owner question 701: a reduction of `iteration_concurrency` (including to 0) does not pause admitted
work. The only tenant-level capacity gate for nested execution is the existing fresh-admission check
(`retained < limit`, as `active_iterations` today); a nested descendant joins its ancestor's capacity
group and charges no tenant unit, so it cannot be starved by a suspended ancestor. No table, column or
public usage counter changes. Execution inside a group is serialised by possession, not by the limit.
See [capacity-eligibility.md](capacity-eligibility.md).


Chain scheduler fencing uses a transaction-typed SHARE guard followed by a fresh database clock
comparison. It must not accept an expiry predicate sampled before a row-lock wait or release the
guard in autocommit between guard acquisition and comparison. The independent evaluated deadline
clock remains after the incoming child link. Other primitive adapters are tracked separately in
the B0 source inventory; this narrow chain correction is not a complete lock-graph acceptance.


### Collection/loop authority expiry during lock wait (2026-10-18)

Refs:Task 014-040, Requirement 014-014/015. The collection and loop adapters retain their scheduler SHARE
guard in the owning transaction and validate expiry using a database clock sampled after
acquiring it. Wrong-shard and generation-conversion errors keep their existing precedence.
A rejected entry changes no projection, payload, quota, timer, journal, outbox or audit. A supplied
collection entry audit is inserted once through finish_version, atomically with the transition.
Private runtime-role entry barriers reproduce the stale commits and verify rejection, fresh
authority and replay. This is not a continuous wall-clock-until-commit guarantee or acceptance
of nested scopes. Approval's separate check and B0 ordering remain pending. Existing fenced
metrics use kind=collection/loop without tenant/run labels; the port tests do not test counters.
Evidence: tasks/project-completion/evidence/scope-post-wait-fence-20261018/.


### Approval scheduler authority after lock waits (2026-10-18)

Refs:Task 014-040, Requirement 014-008/014. Open/expire retain a scheduler SHARE guard in their owning
transaction and validate authority against a database clock sampled after acquiring it. An
expired authority returns the existing typed fence error before request/timer/projection, journal,
outbox, audit or telemetry queue effects. Oversized-generation storage errors keep precedence;
decide uses its current-user authorization. No business-deadline clock or opening replay contract
changes. Real runtime-role barriers cover both opening and genuinely due expiry; the atomic
checkpoint includes the telemetry queue and approval tables. Existing fenced metrics use
approval_open/approval_expire kinds without tenant/run labels; these port tests do not assert
counters. This does not enable nested scopes or complete B0.
Evidence: tasks/project-completion/evidence/approval-post-wait-fence-20261018/.


### Approval member-chain writer guard (2026-10-18)

Refs:Task 014-040, Requirement 014-008/014. Approval open/expire/decide acquire a tenant/namespace-scoped
applicable membership chain before the exact own run, retaining both guards through commit.
The shared transaction helper is the existing declared Run Update guard; it never forwards or
grants head authority. Initial membership commits with new-run creation and later identity is
immutable; live reparent/migration requires its own protocol. Decision authorization, typed
errors, terminal/replay and audit/outbox boundaries remain unchanged. Native wait/final-audit
barriers verify ordering and guard lifetime; no new public composition or B0 completion is
inferred. Existing outcome metrics and sensitive-data-free logs keep their current mapping.
Evidence: tasks/project-completion/evidence/approval-chain-prefix-20261018/.


### Collection/loop member-chain serialization (2026-10-18)

Refs:Task 014-040, Requirement 014-004/006/014. Collection entry/drain and loop writer helpers retain an
applicable scoped membership chain before own-run UPDATE in their owning transaction. Existing
CAS, fences, quota/deadline/drain rules, typed errors, audit/outbox and telemetry mapping stay
unchanged. Native app-role barriers prove chain wait precedes own-run acquisition; fresh/replay
controls cover persisted writes. Shared guard lifetime is separately proven by the approval
final-audit barrier. These trusted storage fixtures grant no new public composition, head
authority or nested eligibility; complete B0/group and resource gates remain pending.
Evidence: tasks/project-completion/evidence/scope-chain-prefix-20261018/.
