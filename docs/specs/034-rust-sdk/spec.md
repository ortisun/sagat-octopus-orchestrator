---
title: "Official Rust SDK — release0.3"
type: specification
area: specs
number: 034
status: built
date: 2026-10-27
summary: "What feature 034 does, official Rust SDK — release0.3: who it is for, the requirements and how success is measured."
---

# Official Rust SDK — release0.3

Owner request2026-10-27: “Também senti falta do SDK para Rust”. Continue the active0.3 scope;
existing Redis033 and workflow-primitives014 work remains authorized and independent.
Dependencies006/001/002/003/004/014/016/017 reuse their current public contracts, not server internals.

User story 034-01: a Rust application starts, reads and commands workflows through an async typed REST client.
User story 034-02: a Tokio process registers typed activities and executes leased tasks through the canonical
worker gRPC protocol, including streaming, heartbeat, cancellation, compensation/reconciliation,
secret and blob capabilities, without implementing an orchestration runtime.
User story 034-03: Rust developers author the same declarative workflows and get the same canonical errors and
conformance outcomes as the existing five SDKs.

- Requirement 034-001: add an independent distributable Rust crate under sdks/rust with MIT licensing,
  locked dependencies, canonical embedded protocol/error catalog and a clean consumer example.
- Requirement 034-002: implement the operations and security/idempotency/retry/serialization contract in
  sdks/SPEC.md, with typed values retaining unknown/raw response fields; no redirects or token leaks.
- Requirement 034-003: expose an idiomatic Tokio WorkerHost/activity registry and ActivityContext, sharing
  the existing gRPC negotiation, lease/task identity, scoped path/capability, heartbeat/report,
  stream/poll/fallback, safe cancellation, secret lifetime and blob semantics.
- Requirement 034-004: provide side-effect-free typed workflow constructors for the current common IR,
  including existing primitives, operation/state/chain and database-connection capabilities.
  The server remains the execution authority; no direct PostgreSQL/NATS/Redis task consumption.
- Requirement 034-005: add Rust to the existing common scenario/fault/golden harness. No forked scenarios,
  echoed expected results or relaxed existing assertions; only genuinely unsupported server features
  retain their current shared release gates.
- Requirement 034-006: expose safe trace/metric hooks, fresh token providers, typed closed errors and tests
  for secrets/TLS/tenant boundaries, lost responses, stale leases, shutdown and backpressure.
- Requirement 034-007: update SDK version/package/CI/docs/constitution guidance in the same delivery.
  Keep historical five-language evidence intact; new six-language acceptance needs actual results.

Success criterion 034-001: real Rust REST/gRPC/worker scenarios match the common reviewed goldens on real PG.
Success criterion 034-002: protocol/catalog drift, canonical builders, error/security and fault gates pass.
Success criterion 034-003: cargo fmt/clippy/tests/package plus a clean consumer pass with named command outputs;
SDK release artifacts include the Rust crate. Registry publication needs its own configured namespace.
Success criterion 034-004: existing five-language conformance remains supported without server semantic changes.
