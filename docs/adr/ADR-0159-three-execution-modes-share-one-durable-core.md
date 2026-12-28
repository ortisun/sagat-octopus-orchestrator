---
title: "Architecture decision 0159: Proposed boundaries for three execution modes on one durable core"
type: decision
area: architecture
number: 0159
status: proposed
date: 2026-12-23
---

# Architecture decision 0159: Proposed boundaries for three execution modes on one durable core

Decided by: technical proposal pending review. The owner approved the
[three modes](../project/owner-decisions.md#2026-12-23--execution-modes) and
[both Embedded layouts](../project/owner-decisions.md#2026-12-23--embedded-layouts) as product scope.
Supersedes: nothing.
Enforced by: review only until a shared conformance test exercises all three modes.

## Context

An application developer wants to host a durable workflow. An operator wants to dispatch
activities to distributed workers. An automation author wants the platform to run a script
without giving that script the operator's credentials.

[Principles IV and V](../architecture/principles.md) keep procedural functions in SDK
workers and isolate untrusted code. The [workflow as code design](../specs/044-workflow-as-code/design.md)
gives the worker the right to propose commands. The platform checks and commits them.

## Decision

1. Embedded, Server and Automation MUST use the same Rust rules for transitions,
   retries, fencing and reconciliation. PostgreSQL MUST remain the durable authority.
   A transition, its scheduled work, timer or subscription changes and outbox entries
   MUST commit together.
2. Embedded MUST host execution in the application through the SDK worker. Application
   code MUST NOT run in the engine, API, control plane or scheduler. The design MUST
   identify the component that checks commands and owns the transaction. It MUST explain
   how the application recovers without acquiring privileged scheduler credentials.
3. Server MUST apply the same authorization and fencing checks to distributed workers.
   Automation MUST isolate third-party code, enforce quotas and limit network access
   and secret resolution to the current task's permissions.
4. All six SDKs MUST use the common contract. For equivalent operations, the mode MUST
   preserve tenant isolation, typed errors, auditing and trace propagation. External
   effects still require idempotency or reconciliation.

## Options considered

1. **Share the core and vary where work runs.** This preserves one set of recovery
   rules. Each mode needs its own deployment and failure tests.
2. **Build an engine in each SDK.** Independent implementations could disagree on
   retries or accept different results after a crash.
3. **Expose only a remote client.** This simplifies deployment for the platform
   team but leaves the application unable to host execution.

## Consequences

The [two Embedded layouts](../project/roadmap.md#embedded-layouts) share a recovery
contract. The specification must identify who validates commands, who owns the
PostgreSQL transaction and how each SDK binds to the Rust core.

The [SDK integration proposal](ADR-0160-sdk-bindings-to-the-rust-core.md) covers
native calls inside the application and gRPC across processes.

- **In-process.** The application and SDK run without a separate Sagat process.
  Sharing an address space provides no isolation from application code.
  [Principle IV](../architecture/principles.md#two-models-of-a-workflow) keeps workflow
  functions outside engine processes. The design must demonstrate how it enforces
  command checks and tenant scope without trusting the application with engine credentials.
- **Local sidecar.** The additional process runs alongside the application. The design
  must define local authentication, credential ownership, reconnection and recovery
  when either process stops. A local connection alone grants no authority.

The [proposal for optional notifications](ADR-0161-optional-internal-notifications.md)
covers both layouts and the Server and Automation modes. The
[production baseline](../architecture/principles.md#delivery-constraints) currently
requires one. The design must show how committed work is rediscovered after a restart
and how notifications and outbox delivery behave without a broker.
Any departure from the principles requires an owner-approved amendment before implementation.
This proposal grants no exception for executing untrusted scripts inside the application.

Measure memory, database connections and startup time for each layout. Include the
sidecar's costs and report each layout separately.

Existing runs keep their version and history. This proposal authorizes no automatic
migration between modes. A rollout plan must explain how to stop new admissions
and finish outstanding work on rollback.

## Evidence

The [common SDK contract](ADR-0007-sdk-protocol-parity.md) and
[workflow command rules](ADR-0103-a-code-workflow-is-a-decider-whose-commands-are-ir-nodes-committed-in-the-run-transaction.md)
establish the existing boundaries. Cross-mode equivalence remains unverified.

Run the same logical workflow in each mode. Interrupt it after a commit, redeliver a
completion and attempt access from another tenant. Compare durable outcomes, side-effect
receipts and denials. Separately verify that isolated code cannot obtain scheduler credentials.

For Embedded, run the same workflow twice on independent installations, once per layout.
Stop each process at a barrier between commit and acknowledgement. Restart it and repeat
the request with the same idempotency key. Verify one committed transition, reject stale
worker results and recover pending timers and outbox entries. Record ambiguous external
effects for reconciliation. These tests are pending.
