---
title: "Design: Native sagas and compensations"
type: design
area: specs
number: 003
date: 2026-10-07
summary: "How feature 003 is built, native sagas and compensations: the parts it changes, the decisions taken and what stays out."
---

# Design: Native sagas and compensations

**Branch:** `003-sagas-compensations` | **Date:** 2026-10-07 | **Spec:** [`spec.md`](spec.md)

## Summary

Orchestrate long-running business transactions, with compensations, controlled reprocessing and reconciliation.

**Technical approach:** SagaCoordinator as a journal reducer in the application domain; saga_entries table and compensations immutable per version; reverse DAG policies.

## Technical Context

- **Language/Version:** Rust stable pinned via `rust-toolchain.toml`; TypeScript frontend; SDKs per context.
- **Primary Dependencies:** Tokio, Axum, tonic/Protobuf, SQLx, serde/JSON Schema, NATS client, OTel; per feature.
- **Storage:** PostgreSQL with transactions and outbox; NATS JetStream; S3-compatible for large artifacts/payloads.
- **Testing:** cargo test, sqlx migrations, Testcontainers, consumer fixtures, contract/e2e/fault tests.
- **Target Platform:** Linux containers/Kubernetes, dev Docker Compose, HTTP/gRPC protocols.
- **Project Type:** modular Rust monorepo + React frontend + multi-language SDKs.
- **Performance Goals:** The compensation process does not block threads; throughput is subject to provider quotas and business policies.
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
crates/domain/src/saga.rs
crates/saga/src/coordinator.rs
crates/saga/src/reconcile.rs
crates/infra-postgres/src/sagas.rs
crates/api-http/src/routes/saga_operations.rs
tests/contract/
tests/integration/
tests/fault/
tests/e2e/sagas-compensations/
```

**As built.** The structure above was a proposal. The coordinator is not a crate: it is a function of the run state, so it lives where the state is reduced (decision D59–D60, Architecture decision 0010, gap G51).

```text
crates/domain/src/saga.rs                      policies, outcomes, the plan of a definition
crates/domain/src/workflow.rs                  the saga node, derived nodes <id>~c / <id>~r, validation
crates/domain/src/execution/sagas.rs           the coordinator: advance(definition, state, stop)
crates/domain/src/execution/{state,plan,command,event,error}.rs   statuses, events, operator and lookup commands
crates/application/src/{execution,worker,runs,definitions}.rs    keys, task kinds and targets, review, plans, breaker policy
crates/infra-postgres/src/{execution,definitions,workers,breaker,signals}.rs
crates/infra-postgres/migrations/20261011000000_sagas.{up,down}.sql
crates/api-http/src/routes/execution.rs        decisions on the operations route; GET …/compensation-plans
crates/api-grpc/src/service.rs                 task_kind / target on the lease
tests/{integration,e2e,fault,contract,performance}/003-sagas-compensations/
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

- **Functional risk:** compensation fails after external success. Mitigate via adversarial scenario with fixture.
- **Operational risk:** throughput below target; perf profiling and scaling driven by metrics, never a promise without a benchmark.
- **Compatibility risk:** schema/SDK diverges; schema evolution and golden fixtures.
- **Security risk:** tenant/sandbox boundary; adversarial tests and fail closed.

## Complexity Tracking

| Decision | Cost | Justification |
|---|---|---|
| Rust modular monolith | Learning curve | Centralized invariants and gradual evolution |
| DB transactional outbox | Extra reads/writes | Avoid losing a wakeup after commit |
| Multi-SDK via proto | More CI and tests | Real parity and low coupling |

## Delivery Gate

E2E reserve→submit fails→release; ambiguous provider requires reconciliation; release failure triggers manual review.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. Scoped derived compensation/reconciliation keeps existing lease/fence/retry/manual-review machinery. Compensation remains reverse topological within an iteration, independent across collection iterations and reverse iteration order for sequential loops; admission reserves derived identities so forward exhaustion cannot prevent drain.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
