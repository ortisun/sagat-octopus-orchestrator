---
title: "Design: Performance, scalability and high availability"
type: design
area: specs
number: 010
date: 2026-10-07
summary: "How feature 010 is built, performance, scalability and high availability: the parts it changes, the decisions taken and what stays out."
---

# Design: Performance, scalability and high availability

**Branch:** `010-scalability-ha` | **Date:** 2026-10-07 | **Spec:** [`spec.md`](spec.md)

## Summary

Scale scheduler, workers and millions of waits without state loss, and quantify the real limits of the architecture.

**Technical approach:** Partitioned/indexed PostgreSQL; scheduler owner leases; worker pool autoscaling; telemetry-guided tuning. Evaluate another journal backend only via ADR/benchmarks.

## Technical Context

- **Language/Version:** Rust stable pinned via `rust-toolchain.toml`; TypeScript frontend; SDKs per context.
- **Primary Dependencies:** Tokio, Axum, tonic/Protobuf, SQLx, serde/JSON Schema, NATS client, OTel; per feature.
- **Storage:** PostgreSQL with transactions and outbox; NATS JetStream; S3-compatible for large artifacts/payloads.
- **Testing:** cargo test, sqlx migrations, Testcontainers, consumer fixtures, contract/e2e/fault tests.
- **Target Platform:** Linux containers/Kubernetes, dev Docker Compose, HTTP/gRPC protocols.
- **Project Type:** modular Rust monorepo + React frontend + multi-language SDKs.
- **Performance Goals:** Quantifiable and reproducible targets; distinguish wait capacity, active throughput and latency under backlog.
- **Constraints:** single-region HA; state loss after ACK forbidden; side effects at-least-once; security-by-default.
- **Scale/Scope:** scale horizontally without keeping live processes for waits.

## Constitution Check

- [x] State and retry semantics documented (`I`).
- [x] Modularity/ports and adapters planned (`II`).
- [x] Saga and reversibility applied where relevant (`III`).
- [x] Compatibility and version pinning (`IV`).
- [x] Code/tenant boundary and secrets (`V`).
- [x] OTel and auditable journal (`VI`).
- [x] Redeliverable events and inbox/outbox (`VII`).
- [x] Fault injection/contract plan (`VIII`).

These checks indicate conformance **of the design**, not approval of the implementation.

## Project Structure

```text
crates/domain/src/sharding.rs                 the shard, the set of shards, the share, the plan
crates/application/src/shards.rs              the port of ownership; Window, RunTx::holds_shard
crates/scheduler/src/shards.rs                the keeper, the placement, the snapshot
crates/scheduler/src/fairness.rs              the selection between tenants
crates/scheduler/src/passes.rs, outbox.rs     the passes and the dispatcher over the shards they hold
crates/infra-postgres/src/partitioning.rs     the leases, the members, the weights
crates/infra-postgres/migrations/20261017000000_scheduler_shards, 20261017000100_active_run_counts
infra/helm/                                   the chart (values.yaml, templates, examples/ha.yaml)
infra/dr/                                     the drill and the digest of the journal
tests/performance/scalability-ha/             the load harness and run.sh (T010-029 asks for tests/performance/scenarios/)
tests/fault/failover/, tests/fault/scalability-ha/
tests/contract/scalability-ha/ (with fixtures/), tests/integration/scalability-ha/, tests/e2e/scalability-ha/
```

## Implementation phases

1. Domain contracts and types, invariant validation + tests.
2. Persistence and port adapters + migration and integration tests.
3. APIs/command processing + versioning + authorization and observability.
4. Happy path flow with e2e tests.
5. Fault injection, redelivery, timeouts, concurrency and regression.
6. Security/performance review, documentation and release gate.

## Data Model / Contracts

- [`data-model.md`](data-model.md)
- Canonical contracts in `contracts/` with reviewed migrations.
- Applicable ADRs in `docs/adr/`.

## Risks & Mitigations

- **Functional risk:** shard split-brain. Mitigate via adversarial scenario with fixture.
- **Operational risk:** throughput below target; perf profiling and scaling driven by metrics, never a promise without a benchmark.
- **Compatibility risk:** schema/SDK diverges; schema evolution and golden fixtures.
- **Security risk:** tenant/sandbox boundary; adversarial tests and fail closed.

## Complexity Tracking

| Decision | Cost | Justification |
|---|---|---|
| Rust modular monolith | Learning curve | Centralized invariants and gradual evolution |
| DB transactional outbox | Extra reads/writes | Avoid losing a wakeup after commit |
| Multi-SDK via proto | More CI and tests | Real parity and low coupling |

## Delivered (feature 010)

1. Domain contracts and types: `sharding.rs`, `shards.rs` and their tests.
2. Persistence and ports: two additive migrations, the `ShardStore` port, the candidate queries shard first, the counters of active runs.
3. Command processing: the keeper in the engine, the passes and the outbox dispatcher over the shards they hold, the operator's `scheduling-weight`, metrics, alerts, the chart.
4. Happy path: `e2e_scalability_ha`, the four stories against real engine processes.
5. Faults: `fault_failover` (chaos), `fault_scalability_ha`, the drill (`infra/dr/drill.sh`).
6. Reviews, benchmark, documentation: `quickstart.md`, `tests/performance/reports/scalability-ha.md`, Architecture decision 0020, the two runbooks.

## Delivery Gate

Performance reports with hardware/configuration, zero confirmed Run loss in fault injection and validated DR restore.

### Recovery evidence

For Task 010-031 the [recovery drill](../../runbooks/disaster-recovery.md)
checks complete rows in the journal and both audit tables. It rejects
incomplete evidence, a mismatch in the population at the restore point,
a failed replay in either mode or a lost synchronous acknowledgement.
Asynchronous loss is reported from the observed counts.
The restore must also verify the base backup manifest, open a synthetic
secret with a separately held test key and read the expected bytes from
a separately restored filesystem object through the recovered catalog.

### Synthetic worker polling model (2026-10-25)

The closed-loop transition benchmark follows the existing polling contract in
`sdks/SPEC.md` sections 5 and 6.2: `AppError::Unavailable` permits another poll with
backoff. The benchmark bounds this to four total attempts, with an initial 200 ms
exponential delay, a 5 s cap and a random factor in `[0.5, 1.0]`, so persistent
failure still terminates the experiment. Other application errors and completion
operations remain strict. Driver-detail logs never select retry policy.

Reports retain all nine workload configurations and the existing connection and
statement limits. They expose poll attempts, retryable failures, exhausted calls
and the policy used. Caller-owned counters retain attempts and observed failures
even when a sibling failure cancels a poll during backoff. Logical-call latency
includes attempts and backoff; it is separate from the per-task-normalized duration
of the final successful attempt. Throughput
continues from worker start to the last acknowledged completion, including retry
delays on that path; final empty-poll drain is excluded and any total experiment
wall time is labeled separately. Failed attempts never become empty polls or
successful samples. Incomplete configurations retain their acknowledged progress
and fail without a throughput verdict.
Integrity-oracle failures use bounded observation and fixed safe labels, preserve
the incomplete report and never print database errors or projection dumps.

A deterministic real-PostgreSQL fixture holds all 20 connections of the actual
replica pool, observes a real `Unavailable` response before any claim is possible,
then releases the held connections through a channel/barrier. Recovery must prove
distinct logical completions, every intended terminal run, journal/projection
consistency and no leftover leases or transactions, including aborted transaction
blocks on the actual reacquired pool backends. Persistent exhaustion and
nonretryable errors must still fail. These are additional integrity checks beyond
the earlier aggregate transition count.

The isolated saturation fixture reacquires all 20 slots. The main experiment
instead drains every currently existing pool connection with `try_acquire`,
retaining handles until they account for the full current pool size. It creates
no unused connections to reach a configured maximum. Returns settle within the
oracle deadline; missing backend observations, open/aborted transactions or a
connection retained outside the oracle fail the proof. After inspection, all
handles must return to the idle pool. This keeps the standalone 100-connection
fixture compatible without introducing a new all-pools capacity workload.

This corrects the synthetic client model, not server semantics or a product SLO.
The earlier Linux failures remain unclassified `Unavailable` responses; neither
a later passing run nor controlled pool exhaustion establishes their driver cause.
Evidence of a deadlock cycle, leak, invalid claim or state inconsistency remains a
defect even when a client eventually recovers. Integrated-head release gates remain
mandatory. Refs: Task 010-034, NFR-010-PERF.

## Completion hardening

Task 010-037 groups named engine loops and server futures in a JoinSet, observes their
termination and drains them for at most 30 seconds after shared shutdown. An atomic
process-failure flag is sticky for both probes. No execution state or fencing semantics
change. Task 010-038 installs the real chart and tests queue-driven scaling in a disposable
cluster; rendering and canary policy tests alone do not close that gate.

Task 010-040 orders ready activity candidates before transactional admission. PostgreSQL takes shared
tenant/namespace policy fences then the activity's shared fence, and its exclusive count lock only
when the effective limit is between 1 and the maximum; defaults and ceilings exclusively fence
their changed level before writing/auditing. Gated real-DB tests reproduce opposite-node-order
deadlocks and prove that a limit update cannot acknowledge while an older admission is unfinished.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. New scheduler transitions use existing run-shard ownership/fencing and fair bounded admission. Parent child-chain completion is applied under the parent shard fence. Nested low-capacity admission, cross-run quotas and materialization/storage costs require real tests and measurement before release.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
