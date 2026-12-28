---
title: "Architecture decision 0162: Write fence for caller-scoped receipts"
type: decision
area: architecture
number: 0162
status: accepted
date: 2026-12-28
---

# Architecture decision 0162: Write fence for caller-scoped receipts

Decided by: the owner, [Owner decision 2026-12-28-6](../project/owner-decisions.md#2026-12-28--caller-receipt-activation). [Owner decision 2026-12-28-5](../project/owner-decisions.md#2026-12-28--legacy-signal-receipts)
governs receipts with no proof of the signal's author.
Supersedes: nothing.
Enforced by: the [database fence](../../crates/infra-postgres/migrations/20270223000000_caller_receipts.up.sql).

## Context

[Task 016-067](../specs/016-payload-classification/plan.md) separates callers' idempotency keys.
A previous binary looks up a command by tenant, scope and key. It misses a command already
committed under a new subject-specific scope. Repeating the request through that binary could
create another run or deliver a second signal. The Update receipt already records its actor,
but its unique key excludes that actor.

## Decision

1. Expand storage before changing the writer. Every upgraded writer MUST continue using the
   released key while the fleet is mixed. A receipt lookup MUST establish ownership before
   comparing user content. An ambiguous legacy signal MUST yield one uniform conflict and
   MUST NOT schedule work.
2. Apply the [instance registry](ADR-0082-the-instance-registry-records-requirements-only-for-the-operator-and-a-refused-process-stays-up-with-a-closed-gate.md)
   to every process capable of writing these receipts. Activation MUST require support from
   every live writer. A database fence MUST serialize activation against in-flight writes and
   refuse an old writer after activation, even before its next heartbeat. A refused write
   MUST roll back the associated transition, work and outbox in the same transaction.
3. After activation, a command MUST use tenant, original scope, authenticated subject and key.
   Update uniqueness MUST include tenant, namespace, address scope, target, actor and key.
   Keep the run or chain lock. Never infer a signal's author from the run starter, an audit
   record or a trace. A start served by an existing holder does not prove its requester's identity.
4. A process without the capability MUST NOT serve the activated format. Removal MUST fail
   while any new-format receipt exists. An operator MUST NOT delete receipts to allow rollback.

## Options considered

1. **Registry and database fence.** This admits a gradual deployment with one explicit cutover.
   It requires an operator and a rollback guard.
2. **Read old keys, write new keys immediately.** Old processes cannot find new receipts.
   A successful retry in one direction leaves the other direction unprotected.
3. **Reject all cross-actor collisions indefinitely.** This hides comparisons but leaves callers
   competing for a single key. An unrelated caller can prevent a valid Update.

## Consequences

Before activation, use the old binary and storage format for rollback. After activation, any
rollback must retain a compatible reader and writer while new receipts survive. Retain in-flight
runs and their history. An unavailable registry or inconclusive ownership check cannot authorize
a new effect. This decision changes no external delivery guarantee.

## Evidence

The [command store](../../crates/infra-postgres/src/definitions.rs) looks up an exact scope.
The [Update store](../../crates/infra-postgres/src/declared_operations.rs) uses the target and key.
The [write tests](../../tests/integration/payload-classification/write_oracles.rs) exercise caller
isolation. Their single-binary fixtures cannot certify a rolling deployment.

Before activation, run a released binary alongside the candidate in both request orders for starts,
signals, signal-with-start, chain signals, resets and Updates. Hold the database lock to exercise
both activation orders. Verify one durable effect per accepted key, same-actor replay, uniform
refusal of unowned legacy signals, independent Updates for two actors, rejection of an old
writer after activation and refusal to remove the requirement while new receipts remain.
