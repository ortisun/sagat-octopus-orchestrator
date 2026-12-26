---
title: "Performance, scalability and high availability"
type: specification
area: specs
number: 010
status: built
date: 2026-10-07
summary: "What feature 010 does, performance, scalability and high availability: who it is for, the requirements and how success is measured."
---

# Performance, scalability and high availability

**Feature Branch:** `010-scalability-ha`  
**Created:** 2026-10-07  
**Status:** Delivered: all 40 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Scale scheduler, workers and millions of waits without state loss, and quantify the real limits of the architecture.

**Priority:** M5. **Dependencies:** 001, 002, 003, 004, 005, 006, 008, 009.

## User Scenarios & Testing (mandatory)

### User Story 1 — Scale workers horizontally (P1)

**As** a user of this feature, **I want** to scale workers horizontally, **so that** I can scale scheduler, workers and millions of waits without state loss, and quantify the real limits of the architecture.

**Why P1:** independent, verifiable value requirement; supports the M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** the queue grows and quota allows; **When** worker pools scale; **Then** throughput increases and no invalid claim exists.

### User Story 2 — Sustain wait volume (P1)

**As** a user of this feature, **I want** to sustain wait volume, **so that** I can scale scheduler, workers and millions of waits without state loss, and quantify the real limits of the architecture.

**Why P1:** independent, verifiable value requirement; supports the M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** 100k runs await timers/events; **When** idle workers are drained; **Then** processes are not dedicated per run.

### User Story 3 — Survive an engine node failure (P1)

**As** a user of this feature, **I want** to survive an engine node failure, **so that** I can scale scheduler, workers and millions of waits without state loss, and quantify the real limits of the architecture.

**Why P1:** independent, verifiable value requirement; supports the M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** a scheduler shard owner goes down; **When** another takes over the lease; **Then** timers and work are resumed without inconsistency.

### User Story 4 — Isolate noisy neighbors (P1)

**As** a user of this feature, **I want** to isolate noisy neighbors, **so that** I can scale scheduler, workers and millions of waits without state loss, and quantify the real limits of the architecture.

**Why P1:** independent, verifiable value requirement; supports the M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** tenant A fires a burst; **When** tenant B has ready tasks; **Then** fairness and quotas prevent starvation beyond an explicit budget.

## Functional Requirements

- **Requirement 010-001**: The system MUST implement partition ownership with lease and fencing for the scheduler per namespace/shard.
- **Requirement 010-002**: The system MUST offer quotas per tenant/queue, weighted round robin fairness or a measurable policy.
- **Requirement 010-003**: The system MUST instrument and optimize journal queries, timer wheel/buckets, outbox and projections.
- **Requirement 010-004**: The system MUST support worker pools by language/capabilities and autoscaling by queue lag.
- **Requirement 010-005**: The system MUST run chaos/fault tests for DB/NATS/worker/shard failover with reports.
- **Requirement 010-006**: The system MUST build a load harness, p50/p95/p99 reports and a hardware profile for 10k/100k/1M waits and 100/1000/5000 step transitions/s.
- **Requirement 010-007**: The system MUST define backup, PITR, restore drills, RPO/RTO and a DR plan for single-region HA.

## Edge Cases

- shard split-brain.
- failover with stale outbox.
- hot partitions by correlation.
- slow NATS consumer.
- DB disk full.
- backpressure on external provider.
- scheduler starvation.

## Mandatory cross-cutting requirements

- **NFR-010-SEC:** tenant isolation, RBAC, least privilege, secret never in logs or in the journal.
- **NFR-010-DUR:** after commit, loss of worker/broker must not lose a transition; use lease/fencing where applicable.
- **NFR-010-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-010-COMP:** versioned protocol and schemas; do not break in-flight runs.
- **NFR-010-PERF:** Quantifiable and reproducible targets; distinguish wait capacity, active throughput and latency under backlog.

## Success Criteria (measurable)

- **Success criterion 010-001:** Performance reports with hardware/configuration, zero confirmed Run loss in fault injection and validated DR restore.
- **Success criterion 010-002:** 100% of the User story 010-01..US04 scenarios pass in a reproducible automated suite.
- **Success criterion 010-003:** no violation of the Constitution's gates and no silent loss of persisted state.
- **Success criterion 010-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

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

Requirements `FR-010-###` and criteria `SC-010-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

## Completion hardening

NFR-010-DUR and NFR-010-OBS require critical background tasks to be supervised: an
unexpected exit or panic must make probes unhealthy, stop sibling tasks and produce a
nonzero process exit. Requested shutdown has a bounded drain and preserves transactional
rollback and lease-expiry recovery (Task 010-037). Full application/KEDA cluster validation
remains a separate acceptance step (Task 010-038).

Activity admission acquires policy fences in tenant, namespace, activity order. Claims share the
tenant and namespace fences; edits exclusively fence the level they change. A run claiming several
activities visits them in activity-name order (then node id), independent of workflow node order.
Claims also share the activity's own fence, which a change of its override takes exclusively. Leases
are counted, one claim at a time, only for a limit between 1 and the maximum; with no limit set an
activity's claims are not counted and do not wait for each other.
A completed limit change governs subsequent admissions; transactions already admitted may finish
before the change commits. Existing leases are not revoked by a lower limit (Task 010-040).


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. New scheduler transitions use existing run-shard ownership/fencing and fair bounded admission. Parent child-chain completion is applied under the parent shard fence. Nested low-capacity admission, cross-run quotas and materialization/storage costs require real tests and measurement before release.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
