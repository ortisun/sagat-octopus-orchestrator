---
title: "TypeScript, Go, Python, C# and Java SDKs"
type: specification
area: specs
number: 006
status: building
date: 2026-10-07
summary: "What feature 006 does, TypeScript, Go, Python, C# and Java SDKs: who it is for, the requirements and how success is measured."
---

# TypeScript, Go, Python, C# and Java SDKs

**Feature Branch:** `006-sdk-multilanguage`  
**Created:** 2026-10-07  
**Status:** Delivered: all 42 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Allow definition, triggers, activities and Sagas in five languages with common execution semantics.

**Priority:** M3–M4. **Dependencies:** 001, 002, 003, 004.

## User Scenarios & Testing (mandatory)

### User Story 1 — Create an application run in C# (P1)

**As** a user of this feature, **I want** to create an application run in C#, **so that** it allows definition, triggers, activities and Sagas in five languages with common execution semantics.

**Why P1:** independent, verifiable value requirement; supports the M3–M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** an ASP.NET Core service; **When** it registers a client via DI and calls StartAsync; **Then** Run is created with idempotencyKey and trace context propagated.

### User Story 2 — Register workers in any SDK (P1)

**As** a user of this feature, **I want** to register workers in any SDK, **so that** it allows definition, triggers, activities and Sagas in five languages with common execution semantics.

**Why P1:** independent, verifiable value requirement; supports the M3–M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** a developer with a TS/Go/Python/C#/Java activity; **When** they register a worker and receive a task; **Then** the server validates capabilities and completes the step via the common protocol.

### User Story 3 — Write a typed Saga (P1)

**As** a user of this feature, **I want** to write a typed saga, **so that** it allows definition, triggers, activities and Sagas in five languages with common execution semantics.

**Why P1:** independent, verifiable value requirement; supports the M3–M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** an activity with compensate/reconcile defined; **When** a workflow fails; **Then** all SDKs receive the same semantics and canonical errors.

### User Story 4 — Migrate the SDK version (P1)

**As** a user of this feature, **I want** to migrate the SDK version, **so that** it allows definition, triggers, activities and Sagas in five languages with common execution semantics.

**Why P1:** independent, verifiable value requirement; supports the M3–M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** a compatible previous minor version; **When** the worker connects to the updated server; **Then** protocol negotiation supports progressive upgrade.

## Functional Requirements

- **Requirement 006-001**: The system MUST maintain the canonical workers schema in Protobuf and REST, with versions and error codes.
- **Requirement 006-002**: The system MUST publish TypeScript, Go, Python, C#/.NET and Java SDK clients with Start/Get/List/Cancel/Signal/PublishEvent.
- **Requirement 006-003**: The system MUST provide typed WorkerHost and Activity registration in each SDK with lease heartbeat and cancellation.
- **Requirement 006-004**: The system MUST expose the primitives Step.Run, Sleep, WaitForEvent, InvokeChild, Parallel, Saga.Compensate and Reconcile in idiomatic forms.
- **Requirement 006-005**: The system MUST propagate W3C traceparent, correlationId, idempotency key and deadline; implement retries only when safe.
- **Requirement 006-006**: The system MUST implement a single conformance suite with fixtures and fault injection for the five languages.
- **Requirement 006-007**: The system MUST ensure C# integrates with Microsoft.Extensions.DependencyInjection, IHostedService, CancellationToken, ILogger and ActivitySource.
- **Requirement 006-008**: The system MUST publish packages with SemVer versioning, runtime version matrix and minimal examples.

## Edge Cases

- SDK worker dies without heartbeat.
- newer SDK with older server.
- payload without schema.
- decimal/UTC serialization across languages.
- Go context canceled.
- CancellationToken expires.
- Python async cancellation.

## Mandatory cross-cutting requirements

- **NFR-006-SEC:** tenant isolation, RBAC, least privilege, secret never in logs or in the journal.
- **NFR-006-DUR:** after commit, loss of a worker/broker cannot lose a transition; use lease/fencing where applicable.
- **NFR-006-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-006-COMP:** versioned protocol and schemas; do not break runs in progress.
- **NFR-006-PERF:** Worker protocol must tolerate high concurrency without busy polling; measure streaming and backpressure.

## Success Criteria (measurable)

- **Success criterion 006-001:** Same golden flows and failure cases executed in TS, Go, Python, C# and Java with normalized results.
- **Success criterion 006-002:** 100% of scenarios User story 006-01..US04 pass in a reproducible automated suite.
- **Success criterion 006-003:** no violation of the Constitution's gates and no silent loss of persisted state.
- **Success criterion 006-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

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

Requirements `FR-006-###` and criteria `SC-006-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

## Task streaming completion (2026-10-12)

The finite-credit protocol 1.4 implementation follows
[`stream-completion.md`](stream-completion.md) and Architecture decision 0029. Closing NFR-006-PERF also requires
the final comparative benchmark and shared integration gate. The accepted design requires
successive bounded delivery, fresh claim authorization, exact shared session admission, safe
partial-delivery recovery and all-five public WorkerHost parity. Polling remains supported for
older servers and explicit diagnostics. The comparative benchmark must report both RPC and
claim rates; streaming does not imply reduced database polling or guaranteed throughput gains.
This acceptance text records intended behavior, not implementation or validation results.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. Worker minor 1.5 adds scoped task identity while every accepted 1.0–1.4 form remains served. Unary/stream claims share eligibility and fencing. All five SDKs add additive v1 declarative builders and explicit operation/chain clients only against reviewed shared conformance; package versions and worker minor remain independent.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
## Approved dependent delivery: database connections

Feature [017](../017-database-connections/spec.md) and [Architecture decision 0035](../../adr/ADR-0035-database-connections-and-managed-execution.md) were approved on 2026-10-16. Its [plan](../017-database-connections/design.md) defines the bounded extension to shared contracts, admission/leases, effects, SDKs, Studio, telemetry, secret-provider/security and immutable revisions. Existing transactional, tenant and general payload-inspection guarantees remain binding. Track implementation and new runtime evidence in feature 017; this dependency note does not mark its requirements complete.


## Approved dependent delivery: Rust SDK (2026-10-27)

The owner requested an official Rust SDK during the active 0.3 delivery. Feature
[034](../034-rust-sdk/spec.md) and [Architecture decision 0070](../../adr/ADR-0070-rust-sdk-shares-the-canonical-sdk-contract.md)
extend the same SDK semantic contract, canonical protocol, errors, conformance and package gates to
Rust. Existing five-language evidence stays intact. This authorizes the dependency; the new SDK's
actual acceptance is tracked by T034 tasks and is not supplied by this note.

## Joined flows (2026-12-15)

A saga body is live until build. Recheck the prohibition on end nodes at build, including
descendants, even after the original join succeeded. Refuse a cyclic composition with
a validation error. Editing a returned document must leave subsequent builds unchanged.

### Builder regression cases for Task 006-030

Apply [builder isolation and composition](../../../sdks/SPEC.md#builder-isolation-and-composition-2026-12-15)
in each of the six SDKs. A second build after local edits to the first result
must preserve the original nested options. Cover invalid node identifiers,
indirect joins back to an ancestor and an end added to a parallel branch inside
a saga. The refusal code is `VALIDATION_FAILED`. The shared builders scenario
covers the canonical document and saga composition. Language tests exercise the
mutable references and the point at which each API can reject an invalid join.

### Local activity edits for Task 006-030

The six SDKs read the activity and successor of a linked root activity from a
workflow document. Editors can replace its activity name or reconnect one root
activity or script under the [local edit contract](../../../sdks/SPEC.md#local-activity-edits).
An edit checks the expected field before returning a new document. The shared
`authoring-edits` case must retain schemas, classifications and limits byte
for byte after canonicalization. Studio must save the same node changes. The
platform still owns graph validation, approval, publication and tenant checks.

### Scoped operations for Task 006-007

Expose the existing OpenAPI OperationRequest.instancePath in all six clients.
Use the graph's ordered path for an iteration and omit the field for a root
step. Refuse malformed paths and paths on whole-run actions before sending.
In the shared `scoped-retry` scenario the same compensation id can occur in
different iterations. Check omission, a different iteration, a stale version
a viewer, a different tenant and one audited retry after losing the response. Preserve the idempotency
key and version across transport retries. The platform checks permission,
tenant, revision, audit and whether the effect can be repeated.
