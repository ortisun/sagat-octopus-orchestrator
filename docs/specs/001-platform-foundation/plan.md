---
title: "Plan: Platform foundation and contracts"
type: plan
area: specs
date: 2026-10-07
summary: "The steps that build feature 001, platform foundation and contracts, with the proof that closes each."
---

# Plan: Platform foundation and contracts

**Input:** `docs/specs/001-platform-foundation/spec.md`, `plan.md`, `research.md`, `data-model.md`, contracts from 001.
**Format:** `[ID] [P?] [US?] Description with exact paths`. Run each phase's gates sequentially.

## Phase 1: Setup / contracts
- [x] Task 001-001 Check Requirement 001-001..FR-001-007, SCs and ADRs; record gaps in `docs/specs/001-platform-foundation/research.md`.
- [x] Task 001-002 [P] Define fixtures and contract validation in `tests/contract/platform-foundation/fixtures/`.
  _Evidence: synthetic workspace/namespace/error and `TaskReady` fixtures are validated against the exact OpenAPI operation or AsyncAPI message schema by `tests/contract/platform-foundation/fixtures.rs`; negative cases reject a client-selected tenant and an event without its tenant._
- [x] Task 001-003 [P] Document types, transitions and invariants in `docs/specs/001-platform-foundation/data-model.md`.

## Phase 2: Foundation
- [x] Task 001-004 Create the necessary domain contracts/interfaces in `crates/domain/src/identity.rs` and invariant tests.
- [x] Task 001-005 Implement ports/use cases in the appropriate module based on `docs/specs/001-platform-foundation/design.md`.
- [x] Task 001-006 Write additive migrations and rollback/forward tests in `crates/infra-postgres/migrations/`.
- [x] Task 001-007 Create PostgreSQL integration and tenant isolation tests in `tests/integration/platform-foundation/`.

## Phase 3: User story 001-01 — Create a workspace and namespace (P1)
**Independent test:** Given an authenticated administrator; When they create a workspace and dev namespace; Then the workspace is persisted, and the scope appears in the API/Studio.
- [x] Task 001-008 [P] [User story 001-01] Write a Given/When/Then test to create a workspace and namespace in `tests/e2e/platform-foundation/us01.rs`.
- [x] Task 001-009 [User story 001-01] Implement the domain path and error handling to create a workspace and namespace in `crates/domain/src/identity.rs`.
- [x] Task 001-010 [User story 001-01] Integrate adapters and persistence for the User story 001-01 scenario in `crates/application/` and `crates/infra-postgres/`.
- [x] Task 001-011 [P] [User story 001-01] Add logs/traces/metrics and tenant/secret protection to the User story 001-01 scenario in `crates/telemetry/`.
- [x] Task 001-012 [User story 001-01] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 001-01 in `tests/fault/platform-foundation/`.

## Phase 4: User story 001-02 — Authenticate an SDK client (P1)
**Independent test:** Given a valid token with tenant scope; When the client queries namespaces; Then the API returns only the authorized resources and a trace id.
- [x] Task 001-013 [P] [User story 001-02] Write a Given/When/Then test to authenticate an SDK client in `tests/e2e/platform-foundation/us02.rs`.
- [x] Task 001-014 [User story 001-02] Implement the domain path and error handling to authenticate an SDK client in `crates/application/src/identity.rs`.
- [x] Task 001-015 [User story 001-02] Integrate adapters and persistence for the User story 001-02 scenario in `crates/application/` and `crates/infra-postgres/`.
- [x] Task 001-016 [P] [User story 001-02] Add logs/traces/metrics and tenant/secret protection to the User story 001-02 scenario in `crates/telemetry/`.
- [x] Task 001-017 [User story 001-02] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 001-02 in `tests/fault/platform-foundation/`.

## Phase 5: User story 001-03 — Bring up a complete local environment (P1)
**Independent test:** Given the cloned repository and prerequisites installed; When the developer starts docker compose and runs health checks; Then API, PostgreSQL and NATS are running and migrations are idempotent.
- [x] Task 001-018 [P] [User story 001-03] Write a Given/When/Then test to bring up a complete local environment in `tests/e2e/platform-foundation/us03.rs`.
- [x] Task 001-019 [User story 001-03] Implement the domain path and error handling to bring up a complete local environment in `crates/infra-postgres/src/identity.rs`.
- [x] Task 001-020 [User story 001-03] Integrate adapters and persistence for the User story 001-03 scenario in `crates/application/` and `crates/infra-postgres/`.
- [x] Task 001-021 [P] [User story 001-03] Add logs/traces/metrics and tenant/secret protection to the User story 001-03 scenario in `crates/telemetry/`.
- [x] Task 001-022 [User story 001-03] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 001-03 in `tests/fault/platform-foundation/`.

## Phase 6: User story 001-04 — Deny cross-tenant access (P1)
**Independent test:** Given a user of tenant A; When they request a resource of tenant B; Then the API does not reveal tenant B data and records the attempt.
- [x] Task 001-023 [P] [User story 001-04] Write a Given/When/Then test to deny cross-tenant access in `tests/e2e/platform-foundation/us04.rs`.
- [x] Task 001-024 [User story 001-04] Implement the domain path and error handling to deny cross-tenant access in `apps/control-plane/src/main.rs`.
- [x] Task 001-025 [User story 001-04] Integrate adapters and persistence for the User story 001-04 scenario in `crates/application/` and `crates/infra-postgres/`.
- [x] Task 001-026 [P] [User story 001-04] Add logs/traces/metrics and tenant/secret protection to the User story 001-04 scenario in `crates/telemetry/`.
- [x] Task 001-027 [User story 001-04] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 001-04 in `tests/fault/platform-foundation/`.

## Phase: Engineering design details (story-linked hardening)

- [x] Task 001-028 [User story 001-01] Define the schema of `tenant` and `namespace` with scoped FKs in `crates/infra-postgres/migrations/` and reject tenant spoofing in tests.
- [x] Task 001-029 [User story 001-01] Add OIDC/JWKS, authz and request context middleware in `crates/api-http/src/auth/`, `context.rs` and `extract.rs`.
- [x] Task 001-030 [User story 001-01] Create CI for lint/clippy/fmt, migrations up and OpenAPI/protobuf validation in `.github/workflows/ci.yml`.
  _Evidence: `rust` runs fmt, clippy and the locked workspace tests (including the real PostgreSQL migration-twice test); `contracts` lints OpenAPI, compiles `worker.proto`, validates AsyncAPI and validates the IR example; `local-environment` repeats migrations in the compose smoke test._

## Final Phase: Hardening / rollout
- [x] Task 001-031 Run the relevant REST/gRPC/AsyncAPI contract suite in `tests/contract/platform-foundation/`.
  _Evidence (2026-10-11): platform fixtures/auth 27/27 and live REST conformance 3/3 passed; `crates/api-grpc/tests/compatibility.rs` compiled the descriptor and compared it with `worker.baseline.json` (2/2); the AsyncAPI compatibility/live conformance suite compared `events.baseline.json` and exercised emitted messages (4/4). No baseline changed._
- [x] Task 001-032 Apply lint and acyclic dependency checks in `crates/` and product rules in `docs/architecture/`.
- [x] Task 001-033 Run the benchmark defined in `docs/specs/001-platform-foundation/design.md` and publish the report in `tests/performance/reports/platform-foundation.md`.
- [x] Task 001-034 Review security, redaction, RBAC, README and runbook; record evidence in `docs/specs/001-platform-foundation/quickstart.md`.
- [x] Task 001-035 Update FR/SC traceability and mark proven criteria in `docs/project/traceability.md`.

## Dependencies & independent delivery

- This feature requires: none.
- User story 001-01 creates the smallest vertical slice; User story 001-02..US04 can evolve after Foundation, with stable contracts.
- `[P]` tasks are parallel only if they do not change the same file/contract.
- No `[ ]` may become `[x]` without a verifiable test/artifact.

## Incremental implementation strategy

Contract → first failing test → domain → adapter → happy path → failure/recovery → observability → security gate → performance → release.

## Integrated requirement completion

- [x] Task 001-036 Complete Requirement 001-006 request correlation: independently generated request id in headers/errors/log spans; test repeated trace parents and forged request headers.
- [x] Task 001-037 Close G8 with optional idempotency keys for workspace/namespace creation, atomic audit and tenant-scoped replay; live REST and PostgreSQL race tests.

Completion evidence: the HTTP context regression passed; `identity_service` 30/30;
`contract_rest_platform_foundation` 8/8 and `integration_platform_foundation` 55/55
before the final added races; the expanded focused idempotency suites passed 6 REST
and 8 PostgreSQL tests with no failures/ignored tests. They cover namespace scope,
different-body races, audit failure rollback, service restart and permission revocation.

- [x] Task 001-038 Own HTTP connection tasks through shutdown and cancel unfinished handlers after the configured grace period. A real TCP regression first reproduced detached sockets; all 9 `fault_platform_foundation server::` tests passed after the fix. Native TLS uses the same lifecycle.

- [x] Task 001-039 Preserve the protected unmatched-route fallback when merging independently bounded blob-upload routes. Real HTTP regression proves 404 and 405 envelopes and correlation headers with uploads enabled; the full foundation E2E suite passes 41/41, including unmatched-route metrics and opaque tenant/authentication errors. Error comparison excludes the separately validated per-request identifiers (Requirement 001-007).

- [x] Task 001-040 Pin Monaco's transitive DOMPurify dependency to patched 3.4.16. — **evidence:** `npm explain dompurify` reports the 3.4.16 override for Monaco 0.57.0; `npm audit --audit-level=low` reports zero vulnerabilities; Studio tests 1105/1105, lint, typecheck and production build passed.

- [x] Task 001-041 Align the owner-selected product version 0.1.0 across Rust, Studio, Helm and OpenAPI metadata; preserve protocol semantics and validate regenerated locks, API types and chart rendering. — **evidence:** locked/offline metadata reports all 22 Rust packages at 0.1.0 with unchanged external dependencies; frontend package/lock versions agree; generated API types match; Helm lint and rendering pass. The owner-authorized tag replacement is performed after final integration.
