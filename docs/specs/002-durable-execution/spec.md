---
title: "Durable execution engine and scheduler"
type: specification
area: specs
number: 002
status: built
date: 2026-10-07
summary: "What feature 002 does, durable execution engine and scheduler: who it is for, the requirements and how success is measured."
---

# Durable execution engine and scheduler

**Feature Branch:** `002-durable-execution`  
**Created:** 2026-10-07  
**Status:** Delivered: all 41 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Ensure DAG progress, checkpoints, suspension, retries and failure recovery without re-executing commits.

**Priority:** M1. **Dependencies:** 001.

## User Scenarios & Testing (mandatory)

### User Story 1 — Execute a DAG and persist checkpoints (P1)

**As** a user of this feature, **I want** to execute a DAG and persist checkpoints, **so that** I can ensure DAG progress, checkpoints, suspension, retries and failure recovery without re-executing commits.

**Why P1:** independent, verifiable value requirement; supports the M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** a published definition with A→B; **When** the client starts the run; **Then** A and B are executed, and checkpoints and journal record progress.

### User Story 2 — Recover after a worker crash (P1)

**As** a user of this feature, **I want** to recover after a worker crash, **so that** I can ensure DAG progress, checkpoints, suspension, retries and failure recovery without re-executing commits.

**Why P1:** independent, verifiable value requirement; supports the M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** a running step and a registered lease; **When** the worker dies and the lease expires; **Then** the expired generation is fenced and the unresolved external outcome is retained for consultation or authorized human review under feature 037; expiry alone cannot dispatch another original attempt.

### User Story 3 — Wait without consuming compute (P1)

**As** a user of this feature, **I want** to wait without consuming compute, **so that** I can ensure DAG progress, checkpoints, suspension, retries and failure recovery without re-executing commits.

**Why P1:** independent, verifiable value requirement; supports the M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** a Run enters a one-hour timer; **When** no worker remains allocated; **Then** the scheduler creates a new task when the timer expires.

### User Story 4 — View a redelivered attempt (P1)

**As** a user of this feature, **I want** to view a redelivered attempt, **so that** I can ensure DAG progress, checkpoints, suspension, retries and failure recovery without re-executing commits.

**Why P1:** independent, verifiable value requirement; supports the M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** NATS delivers a duplicate task; **When** two workers contend for the claim; **Then** only one generation and commit are accepted.

## Functional Requirements

- **Requirement 002-001**: The system MUST interpret versioned Workflow IR with Activity, Condition, Parallel, Join, Timer, WaitEvent and ChildWorkflow (the latter may be progressive).
- **Requirement 002-002**: The system MUST maintain an append-only journal sequenced per Run with transitions verified by CAS.
- **Requirement 002-003**: The system MUST write step result, journal, new state, ready tasks, timers/subscriptions and outbox in the same transaction.
- **Requirement 002-004**: The system MUST use leases, heartbeat, generation/fencing and expiration with safe recovery. Under feature 037, an unknown external outcome requires consultation/review; only a known safe retry may requeue work.
- **Requirement 002-005**: The system MUST implement exponential backoff with jitter, max attempts, timeouts, deadline and explicit cancellation.
- **Requirement 002-006**: The system MUST add a reconciler for the outbox, orphaned READY tasks and expired leases.
- **Requirement 002-007**: The system MUST allow Paused/Waiting without a dedicated process and without a fixed NATS consumer per Run.
- **Requirement 002-008**: The system MUST bind all runs to the immutable version and control payload/result size via blob refs.
- **Requirement 002-009**: The system MUST persist the child-run parent link and the cancellation propagation policy.

`FR-002-008` resource contract: inline outputs remain limited to 256 KiB each and 4 MiB retained per run. Serialized task contexts, including JSON normalization and envelope overhead, must fit 8 MiB individually and in aggregate per poll. An oversized context produces a durable, non-retryable `RUN_DATA_LIMIT` before dispatch; a task that fits a fresh response stays ready when the current response has insufficient room.

## Edge Cases

- crash after external effect and before the checkpoint.
- double complete with the same idempotency_key.
- stale complete after a new lease.
- race between timer and cancellation.
- invalid loop/unbounded fanout.
- fanout re-executed after restart.

## Mandatory cross-cutting requirements

- **NFR-002-SEC:** tenant isolation, RBAC, least privilege, secret never in logs or in the journal.
- **NFR-002-DUR:** after commit, loss of a worker/broker cannot lose a transition; use lease/fencing where applicable.
- **NFR-002-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-002-COMP:** versioned protocol and schemas; do not break in-progress runs.
- **NFR-002-PERF:** Benchmark of at least 10k suspended runs and scheduling latency; 100k/1M as later experiments.

## Success Criteria (measurable)

- **Success criterion 002-001:** Deterministic crash test at each point of claim→effect→commit→publish, with an intact journal and no double transition.
- **Success criterion 002-002:** 100% of scenarios User story 002-01..US04 pass in a reproducible automated suite.
- **Success criterion 002-003:** no violation of the Constitution gates and no silent loss of persisted state.
- **Success criterion 002-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

## Key Entities

Check `docs/architecture/overview.md`, `docs/architecture/execution-semantics.md` and `docs/specs/001-platform-foundation/data-model.md` for the persisted entity; feature abstractions are described in the local `data-model.md`.

## Assumptions

- Workflow IRs and versions are immutable after publication.
- External integrations are at-least-once, subject to idempotency or reconciliation.
- V1 single-region HA; multi-region active-active requirements are out of scope.
  *Note (2026-11-24, constitution 5.0.0):* this feature's scope is unchanged; the platform now admits standby regions per cell with fenced active-passive failover (feature 032), and active-active inside a cell stays out.

## Out of Scope

- Reimplementing Temporal/Restate; implementing the entire connector market; automatic migration of arbitrary code; exactly-once physical execution of external side effects.
  *Note (2026-11-24, constitution 5.0.0):* this feature's scope is unchanged; the platform no longer excludes Temporal's programming model (workflow as code, design 044) or a curated integration and template hub (features 021, 028, design 047); wire or history compatibility with Temporal or Restate and an open marketplace stay out.

## Open Design Questions

- Define capacity/quota values per tier, after benchmark and security testing.
- Confirm the payload classification/retention scheme per customer and regulator.
- Adjust SDK ergonomics based on interviews and proof-of-concept.

## Traceability

Requirements `FR-002-###` and criteria `SC-002-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

## Large run-input contract (Task 002-040)

A caller authorized to start a run may stream an input blob into its namespace and use its returned id through the mutually exclusive `inputBlobRef` start field. The creator owns the unused upload; binding commits atomically with the run and replays idempotently. The run's input is an explicit claim-check descriptor, validated against a declared input schema, while the blob contents remain opaque. Worker reads require a current bound lease and committed input scope. Reruns and inherited child inputs preserve the source reference through durable provenance.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. Execution may adopt typed scoped instances, root-compatible replay, bounded admission and the shared reducer/store transaction. Chain-capable run chain-before-run and durable child-instance link locking must preserve legacy parent-first behavior and worker-session admission; lifetime tree counting survives retention.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
## Approved dependent delivery: database connections

Feature [017](../017-database-connections/spec.md) and [Architecture decision 0035](../../adr/ADR-0035-database-connections-and-managed-execution.md) were approved on 2026-10-16. Its [plan](../017-database-connections/design.md) defines the bounded extension to shared contracts, admission/leases, effects, SDKs, Studio, telemetry, secret-provider/security and immutable revisions. Existing transactional, tenant and general payload-inspection guarantees remain binding. Track implementation and new runtime evidence in feature 017; this dependency note does not mark its requirements complete.


## Compensation-safety dependency (feature 037, delivery 1)

The approved [037 contract](../037-compensation-safety/spec.md) supersedes automatic replacement
of an activity whose expired lease leaves an unknown external outcome. Recovery remains durable:
lease capacity is released, stale reports stay fenced across restart, and lookup or authorized
human resolution retains the obligation. Ordinary activities outside an explicit saga follow the
same rule. Output storage refusal similarly preserves review when the successful result cannot
be retained; the existing scoped atomic known-success path remains valid. This note introduces no
provider qualification or exactly-once claim. The first delivery uses a fresh coordinated install;
it does not reinterpret live runs from an older engine. See the
[037 validation report](../037-compensation-safety/validation-report.md) for actual evidence.
