---
title: "Plan: Performance, scalability and high availability"
type: plan
area: specs
date: 2026-10-07
summary: "The steps that build feature 010, performance, scalability and high availability, with the proof that closes each."
---

# Plan: Performance, scalability and high availability

**Input:** `docs/specs/010-scalability-ha/spec.md`, `plan.md`, `research.md`, `data-model.md`, 001 contracts.
**Format:** `[ID] [P?] [US?] Description with exact paths`. Run each phase's gates sequentially.

## Phase 1: Setup / contracts
- [x] Task 010-001 Check Requirement 010-001..FR-010-007, SCs and ADRs; record gaps in `docs/specs/010-scalability-ha/research.md`. — `research.md`: Decision 229–Decision 260 and Gap 239–Gap 270; Architecture decision 0020.
- [x] Task 010-002 [P] Define fixtures and contract validation in `tests/contract/scalability-ha/fixtures/`. — `tests/contract/scalability-ha/fixtures/` (`base.yaml`, `refused.yaml`) and `infra/helm/examples/ha.yaml`, read by `contract_scalability_ha` (12 tests, which render the chart with `helm template`).
- [x] Task 010-003 [P] Document types, transitions and invariants in `docs/specs/010-scalability-ha/data-model.md`. — `data-model.md`: the lease table and its transitions, the members, the weights, the counters of active runs, the indexes, the in-memory types, the invariants, the migrations.

## Phase 2: Foundation
- [x] Task 010-004 Create the necessary domain contracts/interfaces in `crates/scheduler/src/shards.rs` and invariant tests. — `crates/domain/src/sharding.rs` (shard, set, fair share, `plan`; `crates/domain/tests/sharding.rs`: 7 tests incl. a property test) and `crates/scheduler/src/shards.rs` (keeper, placement, snapshot; 9 tests with a store that has a clock the test moves).
- [x] Task 010-005 Implement ports/use cases in the appropriate module based on `docs/specs/010-scalability-ha/design.md`. — `crates/application/src/{shards,maintenance}.rs` (the `ShardStore` port, `Window`, `RunTx::holds_shard`, the outbox's `due_outbox`/`claim_outbox_ids`), `crates/scheduler/src/{passes,fairness,outbox}.rs`.
- [x] Task 010-006 Write additive migrations and rollback/forward tests in `crates/infra-postgres/migrations/`. — `migrations/20261017000000_scheduler_shards` and `20261017000100_active_run_counts`, additive, each with a `.down.sql`; `integration platform-foundation migrations.rs` rolls back to empty and forward again (29 tables, both functions gone after the rollback).
- [x] Task 010-007 Create PostgreSQL integration and per-tenant isolation tests in `tests/integration/scalability-ha/`. — `tests/integration/scalability-ha/` (44 tests): leases, the fence, failover, fairness, the outbox, the lag gauges, the operator's weights, the counters, every pass divided between two replicas; tenant isolation in `fairness.rs` and `shards.rs`.

## Phase 3: User story 010-01 — Scale workers horizontally (P1)
**Independent test:** Given the queue grows and quota allows; When worker pools scale; Then throughput increases and no invalid claim exists.
- [x] Task 010-008 [P] [User story 010-01] Write a Given/When/Then test for scaling workers horizontally in `tests/e2e/scalability-ha/us01.rs`. — `tests/e2e/scalability-ha/us01.rs`: eight workers finish the same queue in less than three quarters of the time of two, and no task goes to two of them.
- [x] Task 010-009 [User story 010-01] Implement domain path and error handling for scaling workers horizontally in `crates/scheduler/src/shards.rs`. — `crates/scheduler/src/shards.rs` (the keeper) and `passes.rs` (the passes of a replica, concurrent, fenced).
- [x] Task 010-010 [User story 010-01] Integrate adapters and persistence for scenario User story 010-01 in `crates/application/` and `crates/infra-postgres/`. — `crates/infra-postgres/src/{partitioning,maintenance,execution}.rs`, `crates/application/src/shards.rs`.
- [x] Task 010-011 [P] [User story 010-01] Add logs/traces/metrics and tenant/secret protection to scenario User story 010-01 in `crates/telemetry/`. — metrics `scheduler_*`, `pool_*` (no tenant, run or activity as a label: `contract_observability_operations`), a span per keeper round and per action, the handover logs, the alerts and dashboard panels of `infra/observability`; implemented in `crates/scheduler` where the passes are, not in `crates/telemetry`.
- [x] Task 010-012 [User story 010-01] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 010-01 in `tests/fault/scalability-ha/`. — `tests/fault/scalability-ha/` (5 tests: replicas of different versions, a deadline racing a cancel, the runtime role's privileges, what the keeper logs) and `tests/fault/failover/` (6 chaos tests).

## Phase 4: User story 010-02 — Sustain wait volume (P1)
**Independent test:** Given 100k runs await timers/events; When idle workers are drained; Then processes are not dedicated per run.
- [x] Task 010-013 [P] [User story 010-02] Write a Given/When/Then test for sustaining wait volume in `tests/e2e/scalability-ha/us02.rs`. — `tests/e2e/scalability-ha/us02.rs`: 1 500 suspended runs add no task to the runtime, no connection, no lease and no worker; the benchmark takes the story to a million.
- [x] Task 010-014 [User story 010-02] Implement domain path and error handling for sustaining wait volume in `crates/scheduler/src/fairness.rs`. — the mechanism of User story 010-02 is the shard-first indexes, the bound by `now()` and the counters of active runs (`migrations`, `passes.rs`, `quotas.rs`); `crates/scheduler/src/fairness.rs` is User story 010-04's (10 tests).
- [x] Task 010-015 [User story 010-02] Integrate adapters and persistence for scenario User story 010-02 in `crates/application/` and `crates/infra-postgres/`. — `crates/infra-postgres/src/{maintenance,quotas}.rs`.
- [x] Task 010-016 [P] [User story 010-02] Add logs/traces/metrics and tenant/secret protection to scenario User story 010-02 in `crates/telemetry/`. — as Task 010-011.
- [x] Task 010-017 [User story 010-02] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 010-02 in `tests/fault/scalability-ha/`. — `tests/fault/scalability-ha/` and `tests/integration/scalability-ha/counts.rs` (the quota exact when starts race).

## Phase 5: User story 010-03 — Survive an engine node failure (P1)
**Independent test:** Given a scheduler shard owner goes down; When another takes over the lease; Then timers and work are resumed without inconsistency.
- [x] Task 010-018 [P] [User story 010-03] Write a Given/When/Then test for surviving an engine node failure in `tests/e2e/scalability-ha/us03.rs`. — `tests/e2e/scalability-ha/us03.rs`: two engines, one killed like a process (its runtime dropped); the other holds the 64 shards within a lease and every timer fires once; a clean stop is taken over within a keeper round.
- [x] Task 010-019 [User story 010-03] Implement domain path and error handling for surviving an engine node failure in `crates/infra-postgres/src/partitioning.rs`. — `crates/infra-postgres/src/partitioning.rs`.
- [x] Task 010-020 [User story 010-03] Integrate adapters and persistence for scenario User story 010-03 in `crates/application/` and `crates/infra-postgres/`. — as Task 010-010.
- [x] Task 010-021 [P] [User story 010-03] Add logs/traces/metrics and tenant/secret protection to scenario User story 010-03 in `crates/telemetry/`. — as Task 010-011.
- [x] Task 010-022 [User story 010-03] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 010-03 in `tests/fault/scalability-ha/`. — `tests/fault/failover/` (a replica cut off from the database stops by itself and rejoins; a replica killed mid-pass; a replica held up past its lease is refused; the broker down while a dispatcher changes hands).

## Phase 6: User story 010-04 — Isolate noisy neighbors (P1)
**Independent test:** Given tenant A fires a burst; When tenant B has ready tasks; Then fairness and quotas prevent starvation beyond an explicit budget.
- [x] Task 010-023 [P] [User story 010-04] Write a Given/When/Then test for isolating noisy neighbors in `tests/e2e/scalability-ha/us04.rs`. — `tests/e2e/scalability-ha/us04.rs`: a tenant of fifteen timers behind a burst of three hundred is served in the first pass (the burst has not half fired); the negative control, with fairness off, shows the quiet tenant served last.
- [x] Task 010-024 [User story 010-04] Implement domain path and error handling for isolating noisy neighbors in `infra/helm/values.yaml`. — `infra/helm/values.yaml`: the engine, the pools, the autoscalers and what limits them; the weights are the operator's command (`control-plane scheduling-weight`).
- [x] Task 010-025 [User story 010-04] Integrate adapters and persistence for scenario User story 010-04 in `crates/application/` and `crates/infra-postgres/`. — as Task 010-010; the weights: `crates/infra-postgres/src/quotas.rs`.
- [x] Task 010-026 [P] [User story 010-04] Add logs/traces/metrics and tenant/secret protection to scenario User story 010-04 in `crates/telemetry/`. — as Task 010-011.
- [x] Task 010-027 [User story 010-04] Run and document tests for duplicates, timeout, worker failure and tenant boundary for User story 010-04 in `tests/fault/scalability-ha/`. — as Task 010-017 and `tests/integration/scalability-ha/fairness.rs` (the weights are audited, bounded, and a tenant cannot reach another's runs).

## Phase: Engineering design details (story-linked hardening)

- [x] Task 010-028 [User story 010-01] Implement scheduler owner leasing with generation in `crates/scheduler/src/shards.rs`. — `crates/scheduler/src/shards.rs`, `crates/infra-postgres/src/partitioning.rs`.
- [x] Task 010-029 [User story 010-01] Create a 1M WAITING synthetic load and p50/p95/p99 collection in `tests/performance/scenarios/`. — `tests/performance/scalability-ha/main.rs` and `run.sh` (the path of the task was a placeholder; the harness sits with the feature's other tests): 10 000, 100 000 and 1 000 000 suspended runs made through the platform's services, start and idle-tick p50/p95/p99, bytes per wait; the result is in `tests/performance/reports/scalability-ha.md`.
- [x] Task 010-030 [User story 010-01] Validate DB/broker/shard failover under chaos in `tests/fault/failover/`. — `tests/fault/failover/` (database connections killed over and over under load; the database cut off; a crash mid-pass; a replica held past its lease; the broker down with a dispatcher change; three workers in ten lost). The target is `fault_failover` (25 s).
- [x] Task 010-031 [User story 010-01] Run PITR restore and journal integrity hash verification, documented in `docs/runbooks/`. — `infra/dr/drill.sh` and `infra/dr/journal_digest.sql` (counts and sha256 of the journal and of the audit trail before and after, and a replay of every run against its projections), `docs/runbooks/disaster-recovery.md`, and the drill's report `tests/performance/reports/disaster-recovery.md` (restored to a named point in 0.9 s, digests equal, 6 000 runs replayed).

## Final Phase: Hardening / rollout
- [x] Task 010-032 Run the relevant REST/gRPC/AsyncAPI contract suite in `tests/contract/scalability-ha/`. — no REST, gRPC or AsyncAPI change: the contract of this feature is the chart, the configuration and the metrics, checked by `contract_scalability_ha` (12) and `contract_observability_operations` (alerts and dashboards name only metrics the code emits).
- [x] Task 010-033 Apply lint and acyclic dependency checks in `crates/` and product rules in `docs/architecture/`. — clippy with `-D warnings`, fmt, `scripts/check-architecture.py` (21 crates, no cycles).
- [x] Task 010-034 Run the benchmark defined in `docs/specs/010-scalability-ha/design.md` and publish the report in `tests/performance/reports/scalability-ha.md`. — `tests/performance/reports/scalability-ha.md`: four scenarios with hardware, configuration, load average and commit, and a section that reads them (what grows with what, what was not reached: 5 000 transitions per second, Gap 270). The benchmark found three defects of the platform or of the harness that were fixed and re-measured (Decision 247, Decision 249/D260 and the dead index entries between policies).
- [x] Task 010-035 Review security, redaction, RBAC, README and runbook; record evidence in `docs/specs/010-scalability-ha/quickstart.md`. — two rounds of two independent reviews (security and correctness), recorded in `quickstart.md` with what each finding became; the second round found a high one (the counters' `SECURITY DEFINER` function could be hijacked through a temporary table) and the control-plane probes that would have kept the chart's pods from starting.
- [x] Task 010-036 Update FR/SC traceability and mark proven criteria in `docs/project/traceability.md`. — `docs/project/traceability.md`, "Evidence: 010 scalability-ha": each FR, NFR and SC with its state and its tests; Requirement 010-003 and Requirement 010-006 are partial and say why.

## Dependencies & independent delivery

- This feature requires: 001, 002, 003, 004, 005, 006, 008, 009.
- User story 010-01 creates the smallest vertical slice; User story 010-02..US04 can evolve after Foundation, with stable contracts.
- `[P]` tasks are parallel only if they do not change the same file/contract.
- No `[ ]` may become `[x]` without a verifiable test/artifact.

## Incremental implementation strategy

Contract → first failing test → domain → adapter → happy path → failure/recovery → observability → security gate → performance → release.

## Integrated requirement completion

- [x] Task 010-037 Close Gap 269 by supervising critical engine loops; test unexpected exit/panic and requested shutdown (NFR-010-DUR, NFR-010-OBS).
- [x] Task 010-038 Close Gap 247 with a full product Helm deployment and real KEDA scaling/recovery in a disposable cluster (Requirement 010-004). — `tests/e2e/scalability-ha/kubernetes/run.sh`; live report: `tests/performance/reports/kubernetes-validation.md`.

Task 010-037 evidence: `apps/execution-engine/src/supervision.rs` tests unexpected return,
panic, graceful stop and forced bounded cleanup. Focused engine tests passed 32/32
and focused Clippy passed (implementation-agent execution). Integrated gates follow.

## Activity admission completion

- [x] Task 010-040 Order multi-activity claim locks and fence activity policy edits (Requirement 010-002). Both original failures reproduced before the fix; five real PostgreSQL `activity_locking` tests pass: deterministic ABBA prevention, ceiling/default commit fencing, queued-editor reentrancy, independent activity concurrency and effective-limit response after a concurrent ceiling change. Integration-target clippy passes with `-D warnings`.
  Amended 2026-11-12: the activity lock is shared and the count lock is taken only for a reachable limit; the ABBA test now sets one on both activities and was seen failing with the sort removed. Evidence and the related secrets-lock and breaker changes: research.md Gap 245.

- [x] Task 010-039 Enforce tenant/namespace/activity concurrency with transactional admission and audited namespace overrides (Requirement 010-002). Real PostgreSQL tests prove the 12-poller race, busy-activity skip, expired lease recovery, tenant isolation and reduced platform ceiling; management REST contract suite passes 7/7. Migration rollback/forward covers 31 tables; scoped clippy passes with `-D warnings`.
