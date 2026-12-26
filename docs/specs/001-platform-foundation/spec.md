---
title: "Platform foundation and contracts"
type: specification
area: specs
number: 001
status: built
date: 2026-10-07
summary: "What feature 001 does, platform foundation and contracts: who it is for, the requirements and how success is measured."
---

# Platform foundation and contracts

**Feature Branch:** `001-platform-foundation`  
**Created:** 2026-10-07  
**Status:** Delivered: all 41 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Provide a foundation of tenants, namespaces, HTTP/gRPC contracts and a reproducible environment without coupling the domain to infrastructure.

**Priority:** M0–M1. **Dependencies:** none.

## User Scenarios & Testing (mandatory)

### User Story 1 — Create a workspace and namespace (P1)

**As** a user of this feature, **I want** to create a workspace and namespace, **so that** I can provide a foundation of tenants, namespaces, HTTP/gRPC contracts and a reproducible environment without coupling the domain to infrastructure.

**Why P1:** independent, verifiable value requirement; supports the M0–M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** an authenticated administrator; **When** they create a workspace and dev namespace; **Then** the workspace is persisted, and the scope appears in the API/Studio.

### User Story 2 — Authenticate an SDK client (P1)

**As** a user of this feature, **I want** to authenticate an SDK client, **so that** I can provide a foundation of tenants, namespaces, HTTP/gRPC contracts and a reproducible environment without coupling the domain to infrastructure.

**Why P1:** independent, verifiable value requirement; supports the M0–M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** a valid token with tenant scope; **When** the client queries namespaces; **Then** the API returns only the authorized resources and a trace id.

### User Story 3 — Bring up a complete local environment (P1)

**As** a user of this feature, **I want** to bring up a complete local environment, **so that** I can provide a foundation of tenants, namespaces, HTTP/gRPC contracts and a reproducible environment without coupling the domain to infrastructure.

**Why P1:** independent, verifiable value requirement; supports the M0–M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** the cloned repository and prerequisites installed; **When** the developer starts docker compose and runs health checks; **Then** API, PostgreSQL and NATS are running and migrations are idempotent.

### User Story 4 — Deny cross-tenant access (P1)

**As** a user of this feature, **I want** to deny cross-tenant access, **so that** I can provide a foundation of tenants, namespaces, HTTP/gRPC contracts and a reproducible environment without coupling the domain to infrastructure.

**Why P1:** independent, verifiable value requirement; supports the M0–M1 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** a user of tenant A; **When** they request a resource of tenant B; **Then** the API does not reveal tenant B data and records the attempt.

## Functional Requirements

- **Requirement 001-001**: The system MUST implement Tenant, Workspace, Namespace, Membership and Role entities with uniqueness constraints and per-tenant isolation.
- **Requirement 001-002**: The system MUST expose REST/OpenAPI v1 for health, auth context, workspace, namespace and definition lifecycle.
- **Requirement 001-003**: The system MUST define versioned gRPC/protobuf for the worker protocol and message compatibility.
- **Requirement 001-004**: The system MUST create idempotent PostgreSQL migrations and seed exclusively for development.
- **Requirement 001-005**: The system MUST create a development Docker Compose with PostgreSQL, NATS and an S3-compatible object store (optional in the initial phase).
- **Requirement 001-006**: The system MUST emit canonical errors with code, message, retryable, trace_id, request_id without sensitive data. REST uses camelCase `traceId` and `requestId`; the server generates a new request id for every request, including errors, independently of inbound trace or request headers. `X-Request-Id` matches the error body and the request log span.
- **Requirement 001-007**: The system MUST implement OIDC/JWT authentication and base RBAC on all routes, with an audit trail.

## Edge Cases

- JWT expired/revoked or JWKS temporarily unavailable.
- same-named namespace in different tenants.
- migration interrupted and repeated.
- authorization after stale permission cache.

## Mandatory cross-cutting requirements

- **NFR-001-SEC:** tenant isolation, RBAC, least privilege, secret never in logs or in the journal.
- **NFR-001-DUR:** after commit, loss of a worker/broker cannot lose a transition; use lease/fencing where applicable.
- **NFR-001-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-001-COMP:** versioned protocol and schemas; do not break in-progress runs.
- **NFR-001-PERF:** p95 <250ms on namespace read in the baseline benchmark; authentication fails closed.

## Success Criteria (measurable)

- **Success criterion 001-001:** Contract/API + tenant isolation suite and reproducible local environment with migrations executed twice.
- **Success criterion 001-002:** 100% of scenarios User story 001-01..US04 pass in a reproducible automated suite.
- **Success criterion 001-003:** no violation of the Constitution gates and no silent loss of persisted state.
- **Success criterion 001-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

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

Requirements `FR-001-###` and criteria `SC-001-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

## Release numbering decision

The maintainer selected product version 0.1.0 for the completed delivery. Platform, Studio, Helm
and OpenAPI document metadata align to it; protocol versions remain independent and unchanged (NFR-001-COMP).
The owner also authorized replacing the historical v0.4.0 tag with v0.1.0.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. The canonical workflow schema gains additive bounded declarations and node kinds; worker 1.5 scoped
identity, primitive HTTP operations and new error reasons preserve accepted root forms/runs,
existing worker minors, Error.code and run-status enums. Publication checks enabled capabilities,
not merely schema acceptance.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
## Approved dependent delivery: database connections

Feature [017](../017-database-connections/spec.md) and [Architecture decision 0035](../../adr/ADR-0035-database-connections-and-managed-execution.md) were approved on 2026-10-16. Its [plan](../017-database-connections/design.md) defines the bounded extension to shared contracts, admission/leases, effects, SDKs, Studio, telemetry, secret-provider/security and immutable revisions. Existing transactional, tenant and general payload-inspection guarantees remain binding. Track implementation and new runtime evidence in feature 017; this dependency note does not mark its requirements complete.
