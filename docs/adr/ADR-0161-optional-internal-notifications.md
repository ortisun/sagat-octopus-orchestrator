---
title: "Architecture decision 0161: Proposed optional internal notifications"
type: decision
area: architecture
number: 0161
status: proposed
date: 2026-12-25
---

# Architecture decision 0161: Proposed optional internal notifications

Decided by: the owner chose the [core dependencies](../project/owner-decisions.md#2026-12-25--core-dependencies)
and [defaults for new installations](../project/owner-decisions.md#2026-12-25--defaults-for-new-installations).
The amendment and implementation details await review.
Supersedes: nothing.
Enforced by: review only until tests cover recovery and storage use without a broker.

## Context

The [production baseline](../architecture/principles.md#delivery-constraints) requires a
broker. Today, `SAGAT_EVENT_TRANSPORT=none` disables publication. Workers continue to
poll through gRPC while unsent records accumulate in the PostgreSQL outbox.
A service that starts in this configuration can still exhaust storage.

Today, `infra/docker/compose.yaml` selects NATS by default. The Helm chart leaves
`eventTransport` empty and honours a configured `nats.url`. An empty selector alone
cannot tell a fresh installation from an upgrade.

## Decision

1. The durable core MUST support PostgreSQL alone in Embedded, Server and Automation.
   When enabled, NATS JetStream or Redis Streams MUST follow the delivery rules in
   [Architecture decision 0069](ADR-0069-redis-streams-share-outbox-and-delivery-authority.md).
2. The engine MUST discover eligible work from PostgreSQL after restart or a lost hint.
   A lease and its fencing checks MUST apply regardless of how the worker found the task.
3. A deployment without a broker MUST avoid an unbounded backlog of internal hints.
   The design MUST distinguish these hints from required external deliveries. It MUST NOT
   mark an unpublished message as delivered or discard a callback. Outgoing messages
   MUST still commit with the transition, scheduled work and timer or subscription changes.
4. A broker outage MUST NOT silently change the selected configuration. The design MUST
   bound database polling and describe backpressure and recovery for pending messages.
5. New installations MUST default to PostgreSQL alone unless the operator selects a
   broker. An upgrade MUST preserve the effective transport, including legacy NATS
   selection. The migration plan MUST distinguish fresh installs from upgrades.
6. Sagat MUST automatically recommend NATS JetStream or Redis Streams when measured
   load indicates that faster notification delivery would help. The recommendation
   MUST explain the evidence. It MUST NOT provision a broker, change configuration
   or switch transports. Activation requires an explicit operator action.

### Proposed amendment to the principles

Propose version 6.1.0 to add a production configuration. The current rules apply until
the owner merges an amendment to the [principles](../architecture/principles.md).

In the technology baseline, replace the transport requirement and the prohibition on
removing the broker with the following text. Keep the other constraints.

> PostgreSQL is the only required infrastructure service for the durable core.
> Every production mode supports operation without an internal broker. Operators may
> select NATS JetStream or Redis Streams for internal notifications under Architecture
> decision 0069. Other transports require a separate decision.

Replace the transport bullet in Principle VII with the following text.

> With or without internal notifications, the engine MUST recover ready work from
> PostgreSQL. When enabled, the transport carries only hints and references. Its
> acknowledgement grants no lease and proves no external effect. Disabling notifications
> MUST preserve pending external deliveries and keep storage for internal hints bounded.

## Options considered

1. **Keep the broker optional.** Small installations can operate one infrastructure
   service. Each configuration needs its own recovery and load tests.
2. **Require a broker everywhere.** One deployment model simplifies operations for
   the platform team but adds a service to every embedded application.
3. **Remove both transports.** Fewer configurations simplify testing but force existing
   operators to migrate and remove a way to distribute notifications.

## Consequences

Polling can increase PostgreSQL load and delay task pickup. Compare
[queue lag and ready work](../architecture/capacity-and-topology.md#scaling-signals-and-proposed-measurements)
with worker availability, polling cost and task pickup latency over the same period.
Queue growth alone cannot establish that a broker would help. Workers still claim
tasks through the worker API. If evidence is insufficient, withhold the recommendation.

The new default depends on bounded storage and recovery. Existing installations using
`none` need an explicit migration plan for their pending outbox records.

For rollout and rollback, pause dispatchers across the cluster, account for pending
messages and verify that all versions understand the selected configuration before
resuming. Keep running workflows, leases, idempotency keys and callback obligations
intact. External effects still need idempotency or reconciliation.

## Evidence

The [execution engine runbook](../runbooks/execution-engine.md) and
`apps/execution-engine/src/settings.rs` describe the current selector. The following
checks are pending for each mode and both Embedded layouts.

- Start a fresh installation without broker URLs or credentials. Upgrade installations
  using implicit NATS and each explicit selection. Check the effective configuration.
- Calibrate recommendations against comparable runs with each transport. Test a short
  spike, sustained notification delays, worker saturation and missing metrics. Verify
  the explanation and confirm that ignoring the advice causes no infrastructure change.
- On real PostgreSQL, stop the process at a barrier after commit and before reply.
  Restart, repeat the request, expire a lease and reject the stale completion. Race a
  signal against its timeout. Verify one durable outcome and tenant isolation.
- Run sustained work without a broker. Check the number and age of pending hints and
  the space they occupy. Interrupt a callback and verify its recovery independently.
- Repeat with each broker. Drop hints, interrupt the broker and restore it. Compare
  durable outcomes, including duplicate deliveries and rollback with runs in flight.
- At equal load, report throughput, task pickup latency, CPU, memory, database queries,
  connections and storage growth. Include the broker and any sidecar in the totals.
