---
title: "Durable execution semantics"
type: concept
area: architecture
date: 2026-10-07
summary: "V1 uses a declarative Workflow IR interpreter and step checkpointing."
---

# Durable execution semantics

## Architectural choice: state machine + checkpointed steps

V1 uses a **declarative Workflow IR interpreter** and step checkpointing. It does not require deterministic replay of the application's arbitrary stack: the SDKs' DSL is compiled to IR, or SDK workers receive deterministic commands with stable IDs and memoized results. In imperative code-first mode, any code outside steps may re-execute: the SDK MUST forbid/warn about external side effects outside activities. *Note (2026-11-24, constitution 5.0.0):* this paragraph describes the engine as built; release 0.3.0 adds the procedural mode of design 044, which does replay workflow code deterministically against the journal, in the SDK worker and never in a platform process (principle IV).

To avoid promising perfect conversion, we support two modes:

1. **Graph-native:** JSON/IR definition in the Studio or declarative SDK, static and versioned, native execution in the engine.
2. **Code-orchestrated (procedural, release 0.3.0, design 044, not built):** orchestrator function in an SDK with controlled replay and step commands; requires a registered worker and proof of determinism (a determinism study per language and the shared replay conformance scenarios, constitution principle IV, version 5.0.0). Do not assume immediate support for arbitrary control structures.

## Run states

The original conceptual diagram was `CREATED → READY → RUNNING`. `CREATED` and `READY`
are not persisted Run statuses: admission and initial scheduling commit atomically. The complete
persisted status list is in the implementation section below and in
[`RunStatus`](../../crates/domain/src/execution/state.rs); `READY` remains a step status.

Substates: `WAITING_TIMER`, `WAITING_EVENT`, `WAITING_CHILD`, `WAITING_APPROVAL`; `COMPENSATING → COMPENSATED | COMPENSATION_FAILED`.

- SUCCEEDED, FAILED, COMPENSATED, COMPENSATION_FAILED, CANCELLED and TIMED_OUT are terminal **according to the policy**; manual reprocessing opens a new Run or a new compensation segment, never erases history.
- Run timeout may start compensation; the final state depends on the policy, do not assume TIMED_OUT immediately if compensations are active.
- `PAUSED` keeps state/when valid; it is not terminal.

## Step states

`PENDING → READY → LEASED → RUNNING → {SUCCEEDED, WAITING, RETRY_WAIT, FAILED, SKIPPED, CANCELLED}`; `RETRY_WAIT → READY`, `WAITING → READY`.

### Transactional invariants

**Claim:** the Worker API grants READY work through `WorkerService::poll` and the root/scoped claim paths under the owning execution transaction and session/capacity fences. It persists the lease, generation and attempt before returning authority to the worker. The engine writes `task.ready` outbox hints when work becomes ready; a hint does not grant a lease. There is no separate scheduler `TaskAssigned` grant preceding the worker claim. See [worker admission](../../crates/application/src/worker.rs) and [scoped claims](../../crates/application/src/worker/scoped_claims.rs).

**Commit:** `CompleteStepRequest` carries task/run/step identity, attempt, generation, lease token, idempotency key, output fields and the protocol 1.5 execution `instance`. There is no `expected_version` request field. The transaction validates the attempt fence and current state, persists output/digest, journal, step update and following tasks/timers/subscriptions/outbox atomically. An identical repeated report returns its original result. gRPC rejects a stale attempt with `ABORTED` and the `STALE_ATTEMPT` trailer; HTTP status numbers are not the worker RPC contract. See [worker.proto](../../contracts/worker.proto).

**Recovery:** pending outbox is republished. An expired leased Activity records `LEASE_EXPIRED`;
its old token is stale and the uncertain outcome enters reconciliation/review rather than returning
automatically to `READY`. Only known-failed, retry-eligible work receives another attempt.

**Persistence:** append-only journal with a monotonic per-Run sequence; snapshots are an optimization and can be regenerated from the journal of decisions and retained data. Since constitution 5.1.0 (principle I) a journal leaves the database only on two audited paths, after a verified archive: feature 020's per-run purge of a terminal, settled run under a namespace retention policy, and design 049's retirement of a month's partitions once every run in them is purged. Neither is built yet.

## Step identity and determinism

- Each `step_key` is stable and unique within the scope of the logical path (loop: index/element key; parallel: branch key). Do not reuse a step_key for different semantics within the same version.
- `step_id = stable_hash(version_id, run_id, path, step_key)` (derived logical identity, hash collision detected by unique + full key stored).
- Pure functions may be recomputed; side effects only inside activities/steps with a confirmed checkpoint.
- Timestamp, random, UUID in orchestrator code must come from APIs registered as deterministic commands or persisted inputs.
- Large inputs/outputs go to the object store, the journal keeps `blob_ref`, digest and metadata.

## Fork/join, loops, children, race

- Parallel: `READY` branch across multiple steps, join `all/any/quorum` with policy for losers; bounded concurrency.
- Loop: bounded `foreach` with explicit iteration/fanout limit; path includes `iteration_key` and dedupe.
- Child workflow: configurable propagation of cancellation, deadline and trace; `child_run_id` recorded before the task is emitted.
- Race between wait and timeout: row lock on the subscription; first commit wins, the other becomes a duplicate/audited. Define event_time vs receive_time: by default the **commit order** wins.

## Timers, cron and timezone

- Scheduler uses the database clock and the local monotonic clock only for internal scheduling; TTLs persisted in UTC.
- Cron with IANA timezone, explicit DST policy (`skip`, `once`, `twice`), jitter and misfire (`skip`, `catch_up_one`, `catch_up_all_bounded`). **Built (feature 004):** a trigger's cron expression has five fields and an IANA time zone (UTC by default); the DST policy is that of the `croner` library; a platform that was down fires a missed schedule once, late (`catch_up_one`), and continues from the first time after now; a tick starts its run under a key derived from the tick, so it cannot start twice, and a tick that cannot start is tried again about 30 seconds later under the same key (G84).
- A wait does not keep a process active; a signal performs atomic `subscription WAITING → FIRED` and creates a READY task.

## Payload, semantics and limits

- Data contract JSON Schema, schema per version and `content_type`. Sensitive values with redaction.
- **Proposed** V1 defaults: inline input 256 KiB, inline output 256 KiB, events 256 KiB, history per Run configurable, 10k physical steps per run as an initial guardrail subject to benchmark. Beyond that: blob storage and child workflows.
- TTL and retention configurable; a run waiting for months is viable as long as retention of the supporting data preserves the resume condition.

## Critical transaction pseudocode

```text
BEGIN;
  LOCK owning run/session and resolve the reported execution instance;
  IF already_committed(idempotency_key): return prior_result;
  ASSERT current state permits completion and task/instance/attempt/token/generation match;
  UPSERT output_blob_ref_and_hash;
  UPDATE step -> SUCCEEDED;
  INSERT journal(step.completed, ...) WITH run_seq++;
  REDUCE graph + INSERT next READY steps / subscriptions / timers;
  INSERT outbox(task_ready / run_completed / notify);
COMMIT;
-- async outbox publisher publishes task references to NATS;
-- replay/repair reconciler heals missing notification.
```

## Failure matrix and outcome

| Failure | Expected state | Handling |
|---|---|---|
| Worker dies before a lease commits | READY / unexposed | A later claim is safe because no task authority was returned |
| Worker dies after lease exposure | Unknown result | Fence the stale report; reconcile or review, and retry only after the outcome is known failed |
| Database commits, broker goes down | Transition persists | Outbox republishes |
| Broker delivers duplicate | One valid claim | Deduplicate and fencing |
| Concurrent completes | Only 1 CAS | Other responds 409 or idempotent return |
| Event arrives before the wait | May be lost without correlated inbox | Subscription-first or specific buffer/reconciliation |
| Timeout races with signal | First commit wins | Auditable events |
| S3 storage unavailable | Step does not complete with lost payload | retry upload, hash and referenced metadata |

## As implemented (feature 003): sagas, compensations and reconciliation

Run statuses are `RUNNING`, `WAITING`, `PAUSED`, `CANCELLING`, `COMPENSATING`, `MANUAL_REVIEW` (live) and `SUCCEEDED`, `FAILED`, `CANCELLED`, `TIMED_OUT`, `COMPENSATED`, `PARTIAL`, `COMPENSATION_FAILED` (terminal). The substates `COMPENSATING → COMPENSATED | COMPENSATION_FAILED` of the diagram above are statuses of their own; `PARTIAL` is the third way a saga can end. A step is additionally `SKIPPED` when an operator gave up on a compensation, and can wait on `saga`, `reconciliation` or `operator`.

- **Where decisions are made.** One function, `advance(definition, state, stop)`, says what a saga needs next; the reducer applies the events it returns in the same transaction as the report, timer or command that made them necessary. A worker's permanent failure, a lease that ran out, a cancellation and a restart therefore take the same path, and a run replayed from its journal arrives at the same place.
- **Order.** A saga that stops going forward first winds the body down (steps not yet started are cancelled; attempts in flight are asked to stop or left to finish, by policy; a step waiting for its lookup is left alone, because whether it happened decides what is undone), then records the plan (`compensation.planned`), then compensates, then ends (`saga.compensated`), and only then does the run finish.
- **Crash points.** Each arrow above is a committed transaction. A process that dies before the commit has written nothing (`tests/fault/sagas-compensations/crashes.rs`), one that dies after leaves a state from which `advance` says the next thing, and a duplicate report, a second scheduler or a lease that runs out while the answer arrives is decided once by the run's row lock and the fence (`races.rs`).
- **Timeouts racing signals.** A `waitEvent` inside a saga whose deadline and signal arrive together is decided by the first commit; if the timeout wins and nothing handles it, the saga compensates; if the signal wins it goes on (12 rounds in `races::a_signal_and_a_timeout_arriving_together...`).
- **Not promised.** Exactly-once effects (Architecture decision 0004): the platform asks at least once, with stable keys. The default compensation-failure policy waits for a person's decision; an explicit saga's terminal `fail` policy applies only to known permanent/non-retryable failure after independent work quiesces. See the delivery-1 [saga policies](sagas.md), which are implementation in verification.



## Worker-session claim admission

Unary polling and protocol 1.4 task streams use the same durable claim transaction. Its lock order
is the run row, the shared worker-drain fence, the worker-session row, then the sorted activity
policy/quota locks (per activity: the shared policy fences, the activity's shared fence, and its
exclusive count lock when the effective limit is between 1 and the maximum). The authority check
of an ordinary worker's report shares the namespace's secrets lock, which catalog mutations hold
exclusively, before it locks its membership row; a transaction that shares it never asks for it
exclusively afterwards (`crates/infra-postgres/src/quotas.rs`, `secrets_lock_rule`). The session row is held through commit while the transaction rechecks its
current token hash, tenant, namespace, subject, expiry and `max_inflight`, counts durable active
leases and checks the current activity bindings. Earlier claims in the same transaction consume
capacity too. A prior standalone in-flight count is only an optimization.

Registration replacement and binding revocation coordinate with that same session row. A claim
that read an old session before waiting on a fence cannot lease using that stale snapshot after
replacement commits. The test `session_replacement_revalidates_the_token_and_lowered_limit_at_the_claim_fence`
exercises that ordering; mixed unary/stream and concurrent service-instance tests exercise the cap.
No transaction or ordinary request permit spans an idle receive wait. Response-body cancellation
never immediately requeues a committed lease: expiry/reaping and fencing remain authoritative.

### Dispatch under contention

[Design 052](../specs/052-hot-path-dispatch/design.md) and [Architecture decision 0133](../adr/ADR-0133-a-poll-ends-after-a-run-of-contended-probes-and-starts-spread-by-its-process-under-contention.md)
define two independent execution engine settings. Both default to off. Changing them requires
restarting the engine. Neither changes the authority of a lease or any stored state.

- `SAGAT_POLL_BOUND` is the number of consecutive contended probes before the walk
  stops with eligible work left. Zero disables the bound. Use eight in the experiment.
  The poll makes one more scan excluding the runs it probed, ahead of each SQL limit. The second
  walk starts with a new count and the same turn. A lease resets the count. Refusals and errors
  leave the count alone. The capacity guard's ineligible sample comes last and never triggers a
  new scan. A failed second scan still delivers leases already committed.
  If both walks stopped at the bound without a lease, the next second scan
  can also skip runs that were contended in those walks. The first scan
  still sees the oldest work. This short-lived hint belongs to one authenticated
  session in one tenant and namespace and is consumed once. A successful poll
  or a fully walked window ends the hint. The cap is 64 run ids per session and
  10,000 entries per process. See Requirement 052-041 for expiry.
- `SAGAT_POLL_SPREAD=true` rotates the window by the process's position among live engines.
  Each heartbeat refreshes the position on the registry pool. Missing or stale membership gives
  zero offset. Only namespaces with contention in the past second rotate. Simultaneous polls
  share a decision for up to one second. At most 10,000 recent namespaces are retained.
  The contention timestamp and the decision use the same monotonic clock. At exactly
  one second after the last contention the offset expires. The ordering tests control
  this clock across database calls. Lease deadlines, transactions and the separate
  latency measurement keep their real clocks.
- Count `worker_poll_bounded_total` once per stopped poll, `worker_poll_refetched_total` once
  per second scan and `worker_poll_spread_total` once per poll using a nonzero process offset.
  `worker_poll_statements_total` counts the two identity lookups per successful gRPC
  authentication, each worker session statement and each candidate scan. It excludes transaction
  control, the separate per-run claim and incomplete authentication attempts. Use
  `pg_stat_statements` for the end-to-end cost including claims.
  These counters have no labels. Compare them with the fetched, probed, opened and leased stages
  of `worker_claim_candidates_total` before changing a deployment. Keep both settings off until
  the measurements required by success criteria 052-005 and 052-008 are available.

The bound and the starting offset refine Requirement 038-004. Neither
changes the claim transaction. The optional wake after commit only shortens
the wait before another claim. It must never run on rollback or bypass
the session, capacity or binding checks. See the
[worker protocol](worker-runtime-protocol.md#as-implemented-feature-002).
