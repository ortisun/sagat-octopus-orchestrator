---
title: "Triggers, webhooks, messaging and correlation"
type: specification
area: specs
number: 004
status: built
date: 2026-10-07
summary: "What feature 004 does, triggers, webhooks, messaging and correlation: who it is for, the requirements and how success is measured."
---

# Triggers, webhooks, messaging and correlation

**Feature Branch:** `004-events-webhooks-messaging`  
**Created:** 2026-10-07  
**Status:** Delivered: all 44 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Receive and send events with dedupe, persistence and delivery controls, waking durable workflows correctly.

**Priority:** M2. **Dependencies:** 001, 002.

## User Scenarios & Testing (mandatory)

### User Story 1 — Start a workflow via webhook (P1)

**As** a user of this feature, **I want** to start a workflow via webhook, **so that** I can receive and send events with dedupe, persistence and delivery controls, waking durable workflows correctly.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** an endpoint with HMAC configured; **When** a provider sends a valid event; **Then** the inbox confirms 202 and a Run is created exactly-once as a logical admission.

### User Story 2 — Wake a suspended Run on an event (P1)

**As** a user of this feature, **I want** to wake a suspended run on an event, **so that** I can receive and send events with dedupe, persistence and delivery controls, waking durable workflows correctly.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** a persisted waitForEvent subscription; **When** the correlated event arrives; **Then** the scheduler releases the Step once and stores the evidence.

### User Story 3 — Integrate Kafka and SQS (P1)

**As** a user of this feature, **I want** to integrate Kafka and SQS, **so that** I can receive and send events with dedupe, persistence and delivery controls, waking durable workflows correctly.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** an authenticated adapter; **When** messages are redelivered and out of order; **Then** inbox dedupe, DLQ and offset checkpoints work.

**Acceptance scenario US03-AC02**

- **Given** an active outbound NATS, Kafka or SQS subscription; **When** a run finishes; **Then** a durable delivery is committed with the run event, published with a stable delivery id, retried after an ambiguous acknowledgement and exposed for redrive if every attempt fails.

### User Story 4 — Deliver an outbound webhook (P1)

**As** a user of this feature, **I want** to deliver an outbound webhook, **so that** I can receive and send events with dedupe, persistence and delivery controls, waking durable workflows correctly.

**Why P1:** independent, verifiable value requirement; supports the M2 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** a completed run event; **When** an endpoint responds with a temporary 503; **Then** the system retries with backoff and records all attempts.

## Functional Requirements

- **Requirement 004-001**: The system MUST implement manual/API, webhook, event, cron, message topic/queue and direct signal triggers.
- **Requirement 004-002**: The system MUST create a single inbox per tenant/source/event_id with configurable deduplication TTL.
- **Requirement 004-003**: The system MUST create event_type+correlation subscriptions with timeout and atomic competition between event and timer.
- **Requirement 004-004**: The system MUST validate HMAC/timestamp/nonce on webhooks and support OIDC/mTLS according to the connector profile.
- **Requirement 004-005**: The system MUST implement inbound/outbound adapters for NATS, Kafka and SQS with inbound ack/offset after inbox persistence and outbound acknowledgement only after a durable delivery was committed. Outbound delivery is at-least-once with a stable delivery id, bounded retry, dead-letter visibility and redrive.
- **Requirement 004-006**: The system MUST offer outbound HTTP webhook with signing, retry jitter, TLS, rate limit, DLQ, redrive, endpoint status.
- **Requirement 004-007**: The system MUST define versioned AsyncAPI for messages and a schema evolution policy.
- **Requirement 004-008**: The system MUST impose backpressure, size limits, retention, safe filters and quotas per tenant/connector.

## Edge Cases

- event arrives before the wait is registered.
- valid HMAC but repeated nonce.
- Kafka offset commit lost.
- timeout expires while the signal arrives.
- webhook returns 2xx but the connection dropped.
- delivery to multiple listeners.

## Mandatory cross-cutting requirements

- **NFR-004-SEC:** tenant isolation, RBAC, least privilege, secret never in logs or in the journal.
- **NFR-004-DUR:** after commit, loss of a worker/broker must not lose a transition; use lease/fencing where applicable.
- **NFR-004-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-004-COMP:** versioned protocol and schemas; do not break in-flight runs.
- **NFR-004-PERF:** Ingress p95 <300ms on persistence without heavy work; scales by partition/correlation key and quotas.

## Success Criteria (measurable)

- **Success criterion 004-001:** Signed webhooks, duplicates, retries, out-of-order and event/timeout race in integration tests.
- **Success criterion 004-002:** 100% of scenarios User story 004-01..US04 pass in a reproducible automated suite.
- **Success criterion 004-003:** no violation of the Constitution gates and no silent loss of persisted state.
- **Success criterion 004-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.

## Key Entities

Check `docs/architecture/overview.md`, `docs/architecture/execution-semantics.md` and `docs/specs/001-platform-foundation/data-model.md` for the persisted entity; feature abstractions are described in the local `data-model.md`.

## Assumptions

- Workflow IRs and versions are immutable after publication.
- External integrations are at-least-once, subject to idempotency or reconciliation.
- V1 single-region HA; multi-region active-active requirements are out of scope.
  *Note (2026-11-24, constitution 5.0.0):* this feature's scope is unchanged; the platform now admits standby regions per cell with fenced active-passive failover (feature 032), and active-active inside a cell stays out.

## Out of Scope

- Reimplementing Temporal/Restate; implementing the entire connector market; automatic migration of arbitrary code; exactly-once physical execution of external side effects.
  *Note (2026-11-24, constitution 5.0.0):* this feature's scope is unchanged; the platform no longer excludes Temporal's programming model (workflow as code, design 044) or a curated integration and template hub (features 021, 028, design 047); wire or history compatibility with Temporal or Restate and an open marketplace stay out.

## Open Design Questions

- Define capacity/quota values per tier, after benchmark and security testing.
- Confirm the payload classification/retention scheme per customer and regulator.
- Adjust SDK ergonomics based on interviews and proof-of-concept.

## Traceability

Requirements `FR-004-###` and criteria `SC-004-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

## Webhook identity profile acceptance

An OIDC endpoint pins a deployment-approved verifier and subject; an mTLS endpoint pins the verified leaf certificate fingerprint. Unknown profiles and missing/mismatching credentials fail closed. Timestamp, event-ID dedupe, body bounds, tenant ownership and audit remain mandatory for all profiles. See Architecture decision 0026 and Task 004-037.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. Inbox consumers, subscriptions, timers and outbox references may carry full scoped instance identity. Signals remain accepted only by a waiting step and consumed in the same transaction, with no buffering or implicit forwarding across continuation.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
