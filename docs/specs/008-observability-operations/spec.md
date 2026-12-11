---
title: "Distributed observability and operations"
type: specification
area: specs
number: 008
status: built
date: 2026-10-07
summary: "What feature 008 does, distributed observability and operations: who it is for, the requirements and how success is measured."
---

# Distributed observability and operations

**Feature Branch:** `008-observability-operations`  
**Created:** 2026-10-07  
**Status:** Delivered: all 36 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Diagnose and operate runs, steps, external integration, resources and Sagas from reliable data.

**Priority:** M4–M5. **Dependencies:** 001, 002, 003, 004, 007.

## User Scenarios & Testing (mandatory)

### User Story 1 — Inspect timeline and attempt (P1)

**As** a user of this feature, **I want** to inspect timeline and attempt, **so that** I can diagnose and operate runs, steps, external integration, resources and Sagas from reliable data.

**Why P1:** independent, verifiable value requirement; supports the M4–M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** a Run with 3 attempts; **When** the operator opens the Timeline; **Then** each transition has a timestamp, cause and contextualized trace.

### User Story 2 — Correlate external calls (P1)

**As** a user of this feature, **I want** to correlate external calls, **so that** I can diagnose and operate runs, steps, external integration, resources and Sagas from reliable data.

**Why P1:** independent, verifiable value requirement; supports the M4–M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** an HTTP activity with trace propagation; **When** the operator opens the step's span; **Then** the trace crosses ingress, scheduler, worker and instrumented provider.

### User Story 3 — Receive alerts for stuck runs (P1)

**As** a user of this feature, **I want** to receive alerts for stuck runs, **so that** I can diagnose and operate runs, steps, external integration, resources and Sagas from reliable data.

**Why P1:** independent, verifiable value requirement; supports the M4–M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** outbox age/expired leases above the threshold; **When** the monitor detects the condition; **Then** an alert with runbook and correct namespace is emitted.

### User Story 4 — Execute an audited operational action (P1)

**As** a user of this feature, **I want** to execute an audited operational action, **so that** I can diagnose and operate runs, steps, external integration, resources and Sagas from reliable data.

**Why P1:** independent, verifiable value requirement; supports the M4–M5 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** an operator with retry permission; **When** they execute a retry with justification; **Then** new attempts appear without erasing the previous attempt.

## Functional Requirements

- **Requirement 008-001**: The system MUST emit OTel traces/metrics/structured logs with IDs correlated by Run/Step/Attempt.
- **Requirement 008-002**: The system MUST project paginated read models for timeline and DAG, with cursor, lag and projection state.
- **Requirement 008-003**: The system MUST create dashboards for latency, queue lag, leases, DLQ, retry, compensation and quotas.
- **Requirement 008-004**: The system MUST expose operational actions pause, resume, cancel, retry, rerun-as-new, manual review and drain workers.
- **Requirement 008-005**: The system MUST configure exemplary alerts and runbooks for DB/NATS/worker/compensation failures.
- **Requirement 008-006**: The system MUST apply redaction and access controls to logs and payloads with auditing.

## Edge Cases

- trace missing but journal present.
- lagging read-model.
- metric with exploding cardinality.
- manual retry racing with auto retry.
- payload expired due to retention.

## Mandatory cross-cutting requirements

- **NFR-008-SEC:** tenant isolation, RBAC, least privilege, secrets never in logs or in the journal.
- **NFR-008-DUR:** after commit, loss of a worker/broker must not lose a transition; use lease/fencing where applicable.
- **NFR-008-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-008-COMP:** versioned protocol and schemas; do not break in-flight runs.
- **NFR-008-PERF:** Projection must not block the write-path; documented and flagged lag budget.

## Success Criteria (measurable)

- **Success criterion 008-001:** Operator diagnoses a failure in fewer than N interactions during a UX test, with run journal and trace correlated. **N = 10** (owner decision 2026-10-16; about twice the shortest path), so a pass needs at most 9 counted interactions.
- **Success criterion 008-002:** 100% of scenarios User story 008-01..US04 pass in a reproducible automated suite.
- **Success criterion 008-003:** no violation of the Constitution's gates and no silent loss of persisted state.
- **Success criterion 008-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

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

Requirements `FR-008-###` and criteria `SC-008-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

## Studio operations completion — Task 008-036 (2026-10-12)

The owner's request to finish remaining product work includes the existing operations API in
Studio. A dedicated Operations menu must show the selected namespace's paginated firing/resolved
alerts, safe runbook references, worker sessions and persistent identity drains. `ops:read` gates
reads; `worker:manage` additionally gates drain/resume. Confirmation must explain that a drain
applies to every session of that identity in this namespace and prevents new claims without
cancelling current attempts. Require the existing audited justification. Namespace/session changes
must discard forms and stale results; failures must remain actionable without fabricated health.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. Journal-derived projections may include scoped instance metadata, routes and chain links, with lag and bounded primitive metrics. Payload/state/argument/result values remain absent from logs, audit, spans, graph and SSE; runtime truth never comes from ephemeral telemetry.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
## Approved dependent delivery: database connections

Feature [017](../017-database-connections/spec.md) and [Architecture decision 0035](../../adr/ADR-0035-database-connections-and-managed-execution.md) were approved on 2026-10-16. Its [plan](../017-database-connections/design.md) defines the bounded extension to shared contracts, admission/leases, effects, SDKs, Studio, telemetry, secret-provider/security and immutable revisions. Existing transactional, tenant and general payload-inspection guarantees remain binding. Track implementation and new runtime evidence in feature 017; this dependency note does not mark its requirements complete.
