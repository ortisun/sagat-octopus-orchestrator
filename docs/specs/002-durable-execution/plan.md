---
title: "Plan: Durable execution engine and scheduler"
type: plan
area: specs
date: 2026-10-07
summary: "The steps that build feature 002, durable execution engine and scheduler, with the proof that closes each."
---

# Plan: Durable execution engine and scheduler

**Input:** `docs/specs/002-durable-execution/spec.md`, `plan.md`, `research.md`, `data-model.md`, contracts from 001.
**Format:** `[ID] [P?] [US?] Description with exact paths`. Run each phase's gates sequentially.

## Phase 1: Setup / contracts
- [x] Task 002-001 Check Requirement 002-001..FR-002-009, SCs and ADRs; record gaps in `docs/specs/002-durable-execution/research.md`.
  - Done: Gaps G19-G30 and decisions D25-D36 in `research.md`.
- [x] Task 002-002 [P] Define fixtures and contract validation in `tests/contract/durable-execution/fixtures/`.
  - Done: No static fixtures: the live conformance suites generate their own data: `tests/contract/durable-execution/{rest,grpc}/` (REST against the OpenAPI, the worker protocol over a real socket).
- [x] Task 002-003 [P] Document types, transitions and invariants in `docs/specs/002-durable-execution/data-model.md`.
  - Done: `data-model.md`.

## Phase 2: Foundation
- [x] Task 002-004 Create the necessary domain contracts/interfaces in `crates/domain/src/workflow.rs` and invariant tests.
  - Done: `crates/domain/src/workflow.rs` (definition, retry policy, child node) and `crates/domain/src/execution/` (events, reducer, planner, commands); tests in `crates/domain/tests/{workflow,execution,execution_properties}.rs`.
- [x] Task 002-005 Implement ports/use cases in the appropriate module based on `docs/specs/002-durable-execution/design.md`.
  - Done: Ports and use cases in `crates/application/src/{definitions,runs,worker,execution,maintenance}.rs`; scheduler and dispatcher in `crates/scheduler`; expression subset in `crates/infra-expr`; IR codec in `crates/infra-ir`.
- [x] Task 002-006 Write additive migrations and rollback/forward tests in `crates/infra-postgres/migrations/`.
  - Done: `crates/infra-postgres/migrations/2026100900{00,01}_*` with `.down.sql`; forward/rollback: `tests/integration/platform-foundation/migrations.rs` (covers every table).
- [x] Task 002-007 Create PostgreSQL integration and tenant isolation tests in `tests/integration/durable-execution/`.
  - Done: `tests/integration/durable-execution/` (117 tests against real PostgreSQL, tenant isolation in `isolation.rs`).

## Phase 3: User story 002-01 — Execute a DAG and persist checkpoints (P1)
**Independent test:** Given a published definition with A→B; When the client starts the run; Then A and B are executed, and checkpoints and journal record progress.
- [x] Task 002-008 [P] [User story 002-01] Write a Given/When/Then test to execute a DAG and persist checkpoints in `tests/e2e/durable-execution/us01.rs`.
  - Done: `tests/e2e/durable-execution/stories.rs::us01_*` (REST + gRPC).
- [x] Task 002-009 [User story 002-01] Implement the domain path and error handling to execute a DAG and persist checkpoints in `crates/domain/src/workflow.rs`.
  - Done: `crates/domain/src/workflow.rs` and `crates/domain/src/execution/`.
- [x] Task 002-010 [User story 002-01] Integrate adapters and persistence for the User story 002-01 scenario in `crates/application/` and `crates/infra-postgres/`.
  - Done: `crates/application/src/` and `crates/infra-postgres/src/{execution,definitions,workers,maintenance}.rs`.
- [x] Task 002-011 [P] [User story 002-01] Add logs/traces/metrics and tenant/secret protection to the User story 002-01 scenario in `crates/telemetry/`.
  - Done: Metrics and spans fields in `crates/api-grpc/src/service.rs` and `crates/scheduler/src/{passes,outbox}.rs`; tenant and secret protection tested in `tests/contract/durable-execution/grpc/protocol.rs`.
- [x] Task 002-012 [User story 002-01] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 002-01 in `tests/fault/durable-execution/`.
  - Done: Duplicates, timeouts, worker failure and tenant boundary: `tests/integration/durable-execution/{faults,concurrency,isolation,scheduler}.rs` (not in a separate `tests/fault/` directory).

## Phase 4: User story 002-02 — Recover after a worker crash (P1)
**Independent test:** Given a running step and a registered lease; When the worker dies and the lease expires; Then another worker resumes without reusing the stale generation.
- [x] Task 002-013 [P] [User story 002-02] Write a Given/When/Then test to recover after a worker crash in `tests/e2e/durable-execution/us02.rs`.
  - Done: `tests/e2e/durable-execution/stories.rs::us02_*`.
- [x] Task 002-014 [User story 002-02] Implement the domain path and error handling to recover after a worker crash in `crates/domain/src/execution.rs`.
  - Done: `crates/domain/src/execution/{state,command}.rs` (lease loss, fencing).
- [x] Task 002-015 [User story 002-02] Integrate adapters and persistence for the User story 002-02 scenario in `crates/application/` and `crates/infra-postgres/`.
  - Done: `crates/application/src/worker.rs`, `crates/scheduler/src/passes.rs` (`leases`), `crates/infra-postgres/src/{execution,maintenance}.rs`.
- [x] Task 002-016 [P] [User story 002-02] Add logs/traces/metrics and tenant/secret protection to the User story 002-02 scenario in `crates/telemetry/`.
  - Done: `scheduler_actions_total`, `grpc_requests_total`; see the runbook `docs/runbooks/execution-engine.md`.
- [x] Task 002-017 [User story 002-02] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 002-02 in `tests/fault/durable-execution/`.
  - Done: `tests/integration/durable-execution/{faults,scheduler,concurrency}.rs`, `tests/e2e/durable-execution/engine.rs::the_engine_takes_a_dead_workers_step_back_by_itself`.

## Phase 5: User story 002-03 — Wait without consuming compute (P1)
**Independent test:** Given a Run enters a one-hour timer; When no worker remains allocated; Then the scheduler creates a new task when the timer expires.
- [x] Task 002-018 [P] [User story 002-03] Write a Given/When/Then test to wait without consuming compute in `tests/e2e/durable-execution/us03.rs`.
  - Done: `tests/e2e/durable-execution/stories.rs::us03_*` (timer and signal).
- [x] Task 002-019 [User story 002-03] Implement the domain path and error handling to wait without consuming compute in `crates/application/src/commands.rs`.
  - Done: `crates/domain/src/execution/{plan,command}.rs` (timers, waits) and `crates/scheduler/src/passes.rs`.
- [x] Task 002-020 [User story 002-03] Integrate adapters and persistence for the User story 002-03 scenario in `crates/application/` and `crates/infra-postgres/`.
  - Done: `crates/infra-postgres/src/{execution,maintenance}.rs` (partial indexes make a suspended run a row).
- [x] Task 002-021 [P] [User story 002-03] Add logs/traces/metrics and tenant/secret protection to the User story 002-03 scenario in `crates/telemetry/`.
  - Done: As Task 002-016.
- [x] Task 002-022 [User story 002-03] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 002-03 in `tests/fault/durable-execution/`.
  - Done: `tests/integration/durable-execution/{scheduler,faults,flows}.rs`; the benchmark `tests/performance/durable-execution/main.rs`.

## Phase 6: User story 002-04 — View a redelivered attempt (P1)
**Independent test:** Given NATS delivers a duplicate task; When two workers contend for the claim; Then only one generation and commit are accepted.
- [x] Task 002-023 [P] [User story 002-04] Write a Given/When/Then test to view a redelivered attempt in `tests/e2e/durable-execution/us04.rs`.
  - Done: `tests/e2e/durable-execution/stories.rs::us04_*` (eight workers contend over gRPC, a duplicated report commits once).
- [x] Task 002-024 [User story 002-04] Implement the domain path and error handling to view a redelivered attempt in `crates/scheduler/src/claim.rs`.
  - Done: `crates/infra-postgres/src/workers.rs` and `crates/application/src/worker.rs` (claim with `SKIP LOCKED`, fencing); the engine process: `apps/execution-engine`.
- [x] Task 002-025 [User story 002-04] Integrate adapters and persistence for the User story 002-04 scenario in `crates/application/` and `crates/infra-postgres/`.
  - Done: As Task 002-010.
- [x] Task 002-026 [P] [User story 002-04] Add logs/traces/metrics and tenant/secret protection to the User story 002-04 scenario in `crates/telemetry/`.
  - Done: As Task 002-016.
- [x] Task 002-027 [User story 002-04] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 002-04 in `tests/fault/durable-execution/`.
  - Done: `tests/integration/durable-execution/{concurrency,faults}.rs`, `tests/contract/durable-execution/grpc/protocol.rs`.

## Phase: Engineering design details (story-linked hardening)

- [x] Task 002-028 [User story 002-01] Implement pure reducer `apply(event,state) -> state` and golden tests in `crates/domain/src/execution.rs`.
  - Done: `crates/domain/src/execution/state.rs::RunState::apply`; golden scenarios in `crates/domain/tests/execution.rs`, random driver in `execution_properties.rs`.
- [x] Task 002-029 [User story 002-01] Implement `READY→LEASED` with `FOR UPDATE SKIP LOCKED`, generation+1, lease_token in `crates/scheduler/src/claim.rs`.
  - Done: `crates/infra-postgres/src/workers.rs` + `crates/application/src/worker.rs` (the claim lives with the worker service, not in `scheduler/claim.rs`).
- [x] Task 002-030 [User story 002-01] Implement CommitStep TX atomic journal/steps/outbox/timers in `crates/application/src/commands.rs`.
  - Done: `crates/application/src/execution.rs::Engine::run` and `RunTx::persist` in `crates/infra-postgres/src/execution.rs` (not `commands.rs`).
- [x] Task 002-031 [User story 002-01] Reconciler requeue in `crates/scheduler/src/reconcile.rs` and chaos test for connection drop after COMMIT.
  - Done: `crates/scheduler/src/{passes,outbox}.rs`; chaos test (connections killed with `pg_terminate_backend`) in `tests/integration/durable-execution/faults.rs`; broker outage in `nats.rs`.

## Final Phase: Hardening / rollout
- [x] Task 002-032 Run the relevant REST/gRPC/AsyncAPI contract suite in `tests/contract/durable-execution/`.
  - Done: `tests/contract/durable-execution/{rest,grpc}/` (REST against the OpenAPI, 15 gRPC protocol tests). AsyncAPI: the events are published as hints only (no AsyncAPI operation is implemented yet).
- [x] Task 002-033 Apply lint and acyclic dependency checks in `crates/` and product rules in `docs/architecture/`.
  - Done: `cargo clippy --workspace --all-targets -- -D warnings`, `scripts/check-architecture.py` and its tests; CI jobs `rust`, `architecture`.
- [x] Task 002-034 Run the benchmark defined in `docs/specs/002-durable-execution/design.md` and publish the report in `tests/performance/reports/durable-execution.md`.
  - Done: `tests/performance/durable-execution/main.rs`; report `tests/performance/reports/durable-execution.md`.
- [x] Task 002-035 Review security, redaction, RBAC, README and runbook; record evidence in `docs/specs/002-durable-execution/quickstart.md`.
  - Done: Security review: see the evidence table in `quickstart.md`; runbook `docs/runbooks/execution-engine.md`.
- [x] Task 002-036 Update FR/SC traceability and mark proven criteria in `docs/project/traceability.md`.
  - Done: `docs/project/traceability.md` (002 evidence table).

## Dependencies & independent delivery

- This feature requires: 001.
- User story 002-01 creates the smallest vertical slice; User story 002-02..US04 can evolve after Foundation, with stable contracts.
- `[P]` tasks are parallel only if they do not change the same file/contract.
- No `[ ]` may become `[x]` without a verifiable test/artifact.

## Incremental implementation strategy

Contract → first failing test → domain → adapter → happy path → failure/recovery → observability → security gate → performance → release.

## Integrated blob completion

- [x] Task 002-037 Implement tenant/namespace/lease-scoped blob catalog and provider port with safe deletion retries (Requirement 002-008; Architecture decision 0023).
  - Cleanup evidence: `crates/application/tests/blobs.rs::a_put_finishing_after_cleanup_remains_tracked_and_is_deleted_again` reproduces the late-PUT race and passes with durable tombstones; the application blob suite passes 20 tests. Real PostgreSQL `integration_durable_execution blobs::` passes 17 tests, including tombstone retry/audit deduplication, audit rollback with quota retention, and `uploaded_at` TTL. Scoped application/PostgreSQL and gRPC/blob-adapter clippy passes. Backend tiny/empty-fragment allocation regressions pass; real cloud provider credentials remain an explicit deployment validation gate.
- [x] Task 002-038 Integrate additive worker protocol 1.3, atomic completion descriptors, bounded transfer and stale-lease fault tests; preserve 1.0–1.2 inline behavior. — 21 real PostgreSQL/gRPC blob tests pass, including idempotency-mode conflict, failed-completion replay after GC, read audit rollback and stalled HTTP/2 deadline release. gRPC unit suite 13/13 includes producer-panic fail-closed EOF; protocol descriptor compatibility 2/2 passed.
- [x] Task 002-040 Add run-input upload/claim references and conformance across all five SDKs. Server REST/PostgreSQL/gRPC tests pass; all five SDKs pass real HTTP → shared filesystem → worker read with a 300,000-byte verified digest, terminal SUCCEEDED and committed descriptor. All five reject a forged early 201 without consuming the source. SDK unit/type/lint/build and clean-package consumer checks pass. Task 002-041 separately proves legacy worker capability admission.
- [x] Task 002-041 Persist the negotiated worker protocol minor and refuse catalog-proven blob work to pre-1.3 sessions without starving compatible inline work. — The real PostgreSQL/gRPC compatibility suite passes 3/3, including mixed 1.2/1.3 workers, committed output provenance, and 65 incompatible older runs before descriptor-shaped inline JSON. The complete gRPC contract suite passes with blob fixtures explicitly negotiating 1.3.

## Completion hardening

- [x] Task 002-039 Enforce the serialized worker-context limit and exact pre-commit poll byte budget (`FR-002-004`, `FR-002-008`). Evidence: `hardening::{a_serialized_task_over_the_poll_budget_fails_instead_of_staying_ready, large_sibling_tasks_are_budgeted_before_their_leases_commit, a_poll_is_bounded_in_bytes_and_the_rest_waits_for_the_next_one}`; update the worker protocol size contract and operational `RUN_DATA_LIMIT` guidance. Verification: 15 hardening tests passed in the suite run; the remaining sibling fixture was corrected to the actual IR and its targeted rerun passed (16 tests covered). The numeric-expansion regression failed before the fix; application Clippy with `-D warnings`, formatting and diff checks passed.
