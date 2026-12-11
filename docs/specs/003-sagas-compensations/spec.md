---
title: "Native sagas and compensations"
type: specification
area: specs
number: 003
status: built
date: 2026-10-07
summary: "What feature 003 does, native sagas and compensations: who it is for, the requirements and how success is measured."
---

# Native sagas and compensations

**Feature Branch:** `003-sagas-compensations`  
**Created:** 2026-10-07  
**Status:** Delivered: all 35 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Orchestrate long-running business transactions, with compensations, controlled reprocessing and reconciliation.

**Priority:** M2. **Dependencies:** 001, 002.

## User Scenarios & Testing (mandatory)

### User Story 1 — Define compensation on publish (P1)

**As** a user of this feature, **I want** to define compensation on publish, **so that** I can orchestrate long-running business transactions, with compensations, controlled reprocessing and reconciliation.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** a reserve action with compensate release; **When** the author publishes a Saga; **Then** the plan records dependencies and durable compensation IDs.

### User Story 2 — Compensate after permanent failure (P1)

**As** a user of this feature, **I want** to compensate after permanent failure, **so that** I can orchestrate long-running business transactions, with compensations, controlled reprocessing and reconciliation.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** reserve completed and submit failed permanently; **When** the Saga Coordinator triggers recovery; **Then** release executes idempotently and the run indicates COMPENSATED.

### User Story 3 — Reconcile an uncertain effect (P1)

**As** a user of this feature, **I want** to reconcile an uncertain effect, **so that** I can orchestrate long-running business transactions, with compensations, controlled reprocessing and reconciliation.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** the provider accepted the payment but the response was lost; **When** the engine restarts; **Then** a reconciliation step queries the outcome before retrying or compensating.

### User Story 4 — Resolve a compensation failure (P1)

**As** a user of this feature, **I want** to resolve a compensation failure, **so that** I can orchestrate long-running business transactions, with compensations, controlled reprocessing and reconciliation.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** compensation failed after retries; **When** the operator reviews and intervenes; **Then** the state and the reason are audited without erasing previous events.

## Functional Requirements

- **Requirement 003-001**: The system MUST incorporate SagaBoundary, ForwardAction, CompensationAction, ReconcileAction and a cancellation policy into the Workflow IR.
- **Requirement 003-002**: The system MUST persist the compensation plan as a topological reverse DAG, respecting branch independence.
- **Requirement 003-003**: The system MUST execute compensation with its own retries/idempotency, limits, timeout and provider circuit breaker.
- **Requirement 003-004**: The system MUST distinguish COMPENSATED, PARTIAL, COMPENSATION_FAILED, MANUAL_REVIEW and irreversible action.
- **Requirement 003-005**: The system MUST expose pause, retry compensation and skip operations, with skip allowed only with explicit permission and an audited justification.
- **Requirement 003-006**: The system MUST propagate cancellation/deadline to subworkflows under a configured policy.
- **Requirement 003-007**: The system MUST require reconcile or mark-manual for operations with an ambiguous high-risk result.

## Edge Cases

- compensation fails after external success.
- parallel saga with independent compensations.
- double manual command on compensation.
- irreversible effect already settled.
- cancellation while execution is active.

## Mandatory cross-cutting requirements

- **NFR-003-SEC:** tenant isolation, RBAC, least privilege, secret never in logs or in the journal.
- **NFR-003-DUR:** after commit, loss of a worker/broker must not lose a transition; use lease/fencing where applicable.
- **NFR-003-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-003-COMP:** versioned protocol and schemas; do not break in-flight runs.
- **NFR-003-PERF:** The compensation process does not block threads; throughput is subject to provider quotas and business policies.

## Success Criteria (measurable)

- **Success criterion 003-001:** E2E reserve→submit fails→release; ambiguous provider requires reconciliation; release failure triggers manual review.
- **Success criterion 003-002:** 100% of scenarios User story 003-01..US04 pass in a reproducible automated suite.
- **Success criterion 003-003:** no violation of the Constitution gates and no silent loss of persisted state.
- **Success criterion 003-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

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

Requirements `FR-003-###` and criteria `SC-003-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. Scoped derived compensation/reconciliation keeps existing lease/fence/retry/manual-review machinery. Compensation remains reverse topological within an iteration, independent across collection iterations and reverse iteration order for sequential loops; admission reserves derived identities so forward exhaustion cannot prevent drain.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
## Approved dependent delivery: database connections

Feature [017](../017-database-connections/spec.md) and [Architecture decision 0035](../../adr/ADR-0035-database-connections-and-managed-execution.md) were approved on 2026-10-16. Its [plan](../017-database-connections/design.md) defines the bounded extension to shared contracts, admission/leases, effects, SDKs, Studio, telemetry, secret-provider/security and immutable revisions. Existing transactional, tenant and general payload-inspection guarantees remain binding. Track implementation and new runtime evidence in feature 017; this dependency note does not mark its requirements complete.

## Approved recovery direction — 2026-11-01

[Feature 037](../037-compensation-safety/spec.md) records owner-approved S1-B/S2-B and the
coordinated Constitution/ADR proposal. It changes cancellation/review and uncertain-effect recovery;
existing acceptance claims above remain historical and do not prove the new target. This notice did
not itself activate implementation. Delivery 1 is now implementation in verification; ADR adoption,
validation and User story 003-04 remain open.
