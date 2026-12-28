---
title: "Architecture decision 0160: Proposed SDK bindings to the Rust core"
type: decision
area: architecture
number: 0160
status: proposed
date: 2026-12-24
---

# Architecture decision 0160: Proposed SDK bindings to the Rust core

Decided by: the owner selected the [integration approach](../project/owner-decisions.md#2026-12-24--sdk-integration-with-the-rust-core).
The technical details below await review.
Supersedes: nothing.
Enforced by: review only until the shared conformance suite covers each binding.

## Context

TypeScript, Go, Python, C#, Java and Rust need idiomatic ways to use the same durable
engine. The [execution modes](ADR-0159-three-execution-modes-share-one-durable-core.md)
include a deployment without a separate Sagat process. The existing
[SDK contract](../architecture/sdk-contract.md#wire-protocol) uses REST for clients and
Studio and gRPC for workers.

## Decision

1. The in-process SDK MUST invoke the shared Rust core locally. Foreign runtimes use
   a foreign function interface (FFI). For Rust, a direct call to the same safe Rust
   interface is proposed. No binding may reimplement the state machine.
2. The SDK MUST use gRPC to communicate with a local sidecar or the Server execution
   service. Existing REST clients and Studio MUST remain compatible. The worker
   protocol continues to use version negotiation. Any new calls need a versioned contract.
3. Each SDK MUST map its language's cancellation, error and asynchronous completion
   conventions to the same operation semantics. Every binding MUST preserve tenant
   scope, authorization, idempotency, fencing, audit records and trace context.
4. The native interface MUST define version checks, ownership and release of buffers
   and handles, and safe shutdown during a call. A binding MUST refuse incompatible
   versions before accepting work. Panics and foreign exceptions MUST NOT cross the
   native boundary.

## Options considered

1. **Native calls in process and gRPC across processes.** This fits both Embedded
   layouts and preserves a common engine. It requires native packages and compatibility
   tests for each supported platform.
2. **Reimplement the engine in every SDK.** This multiplies the recovery logic and
   risks divergent histories after a failure.
3. **Use only native bindings.** Native calls alone cannot reach a separate worker
   service. A second communication mechanism would still be necessary.

## Consequences

The Rust workspace forbids unsafe code through its `unsafe_code` lint. This proposal
grants no exemption. Before implementation, specify how each adapter will meet that
policy, how packages will load the correct library and how to handle version mismatches.
The binary interface, packaging matrix and language-specific tooling remain open.

FFI shares an address space. It cannot isolate third-party code or protect privileged
credentials from the host application. The [Embedded constraints](../project/roadmap.md#embedded-layouts)
still apply. A local gRPC peer also needs authentication and authorization.

A binding upgrade must preserve the version and history of existing runs. Test rollback
with outstanding operations before enabling a new binding. Measure startup time,
memory and CPU for each layout, including the local helper where present.

## Evidence

The [shared SDK specification](../../sdks/SPEC.md) defines current behaviour.
The following tests are proposed and have not run.

- Exercise the same workflow through each layout in all six languages. Compare the
  durable outcome, typed errors, audit records and rejection of cross-tenant access.
- Interrupt a call after commit and before the reply. Repeat it under the same
  idempotency key. Confirm one recorded transition and reconcile uncertain external effects.
- Test library mismatch, cancellation during shutdown and buffer release in the native
  adapters. Test reconnection, unsupported protocol versions and stale results over gRPC.
