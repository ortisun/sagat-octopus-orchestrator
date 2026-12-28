---
title: "The timeline of the project"
type: index
area: project
date: 2026-10-07
summary: "Every brief, specification, decision record and verification note under the day it is of, oldest first."
---

# The timeline of the project

What was asked, specified, decided and measured, under the day each is of, oldest
first. Read it to follow how the project came to be what it is, or to find what else
happened around a decision. The platform as it is now is in
[the guides](../guides/README.md); this page is the order in which it was made.

This page is written by `python3 scripts/check-docs.py --write` from the front matter
of the pages it lists. It is not edited by hand.

## 2026-10-07

*   **Specified.** [Platform foundation and contracts](../specs/001-platform-foundation/spec.md)
*   **Specified.** [Durable execution engine and scheduler](../specs/002-durable-execution/spec.md)
*   **Specified.** [Native sagas and compensations](../specs/003-sagas-compensations/spec.md)
*   **Specified.** [Triggers, webhooks, messaging and correlation](../specs/004-events-webhooks-messaging/spec.md)
*   **Specified.** [Script registry, code editor and inline execution](../specs/005-inline-code-sandbox/spec.md)
*   **Specified.** [TypeScript, Go, Python, C# and Java SDKs](../specs/006-sdk-multilanguage/spec.md)
*   **Specified.** [Visual Studio, Monaco and runtime graph](../specs/007-workflow-studio/spec.md)
*   **Specified.** [Distributed observability and operations](../specs/008-observability-operations/spec.md)
*   **Specified.** [Security, isolation and multi-tenant governance](../specs/009-security-multitenancy/spec.md)
*   **Specified.** [Performance, scalability and high availability](../specs/010-scalability-ha/spec.md)
*   **Specified.** [GitOps, versioning and definition promotion](../specs/011-gitops-versioning/spec.md)
*   **Specified.** [CLI, quickstarts, local testing and documentation](../specs/012-developer-experience/spec.md)
*   **Decided.** [Architecture decision 0001: Rust and modular monolith](../adr/ADR-0001-rust-modular-monolith.md)
*   **Decided.** [Architecture decision 0002: PostgreSQL as source of truth](../adr/ADR-0002-postgres-authority-outbox.md)
*   **Decided.** [Architecture decision 0003: Declarative IR as visual and execution contract](../adr/ADR-0003-declarative-ir.md)
*   **Decided.** [Architecture decision 0004: At-least-once semantics for external effects](../adr/ADR-0004-external-effects-at-least-once.md)
*   **Decided.** [Architecture decision 0005: Native and auditable compensation](../adr/ADR-0005-compensation-native.md)
*   **Decided.** [Architecture decision 0006: Scripts as untrusted execution](../adr/ADR-0006-untrusted-code-sandbox.md)
*   **Decided.** [Architecture decision 0007: Common SDK protocol](../adr/ADR-0007-sdk-protocol-parity.md)
*   **Decided.** [Architecture decision 0008: Runtime graph as a journal projection](../adr/ADR-0008-runtime-event-projection.md)
*   **Measured.** [Data Model: Platform foundation and contracts](../specs/001-platform-foundation/data-model.md)
*   **Measured.** [Validation quickstart: Platform foundation and contracts](../specs/001-platform-foundation/quickstart.md)
*   **Measured.** [Research & Decisions: Platform foundation and contracts](../specs/001-platform-foundation/research.md)
*   **Measured.** [Data Model: Durable execution engine and scheduler](../specs/002-durable-execution/data-model.md)
*   **Measured.** [Validation quickstart: Durable execution engine and scheduler](../specs/002-durable-execution/quickstart.md)
*   **Measured.** [Research & Decisions: Durable execution engine and scheduler](../specs/002-durable-execution/research.md)
*   **Measured.** [Data Model: Native sagas and compensations](../specs/003-sagas-compensations/data-model.md)
*   **Measured.** [Validation quickstart: Native sagas and compensations](../specs/003-sagas-compensations/quickstart.md)
*   **Measured.** [Research & Decisions: Native sagas and compensations](../specs/003-sagas-compensations/research.md)
*   **Measured.** [Data Model: Triggers, webhooks, messaging and correlation](../specs/004-events-webhooks-messaging/data-model.md)
*   **Measured.** [Validation quickstart: Triggers, webhooks, messaging and correlation](../specs/004-events-webhooks-messaging/quickstart.md)
*   **Measured.** [Research & Decisions: Triggers, webhooks, messaging and correlation](../specs/004-events-webhooks-messaging/research.md)
*   **Measured.** [Data Model: Script registry, code editor and inline execution](../specs/005-inline-code-sandbox/data-model.md)
*   **Measured.** [Validation quickstart: Script registry, code editor and inline execution](../specs/005-inline-code-sandbox/quickstart.md)
*   **Measured.** [Research & Decisions: Script registry, code editor and inline execution](../specs/005-inline-code-sandbox/research.md)
*   **Measured.** [Data Model: TypeScript, Go, Python, C# and Java SDKs](../specs/006-sdk-multilanguage/data-model.md)
*   **Measured.** [Validation quickstart: TypeScript, Go, Python, C# and Java SDKs](../specs/006-sdk-multilanguage/quickstart.md)
*   **Measured.** [Research & Decisions: TypeScript, Go, Python, C# and Java SDKs](../specs/006-sdk-multilanguage/research.md)
*   **Measured.** [Data Model: Visual Studio, Monaco and runtime graph](../specs/007-workflow-studio/data-model.md)
*   **Measured.** [Validation quickstart: the Workflow Studio (feature 007)](../specs/007-workflow-studio/quickstart.md)
*   **Measured.** [Research & Decisions: Visual Studio, Monaco and runtime graph](../specs/007-workflow-studio/research.md)
*   **Measured.** [Data Model: Distributed observability and operations](../specs/008-observability-operations/data-model.md)
*   **Measured.** [Validation quickstart: Distributed observability and operations](../specs/008-observability-operations/quickstart.md)
*   **Measured.** [Research & Decisions: Distributed observability and operations](../specs/008-observability-operations/research.md)
*   **Measured.** [Data Model: Security, isolation and multi-tenant governance](../specs/009-security-multitenancy/data-model.md)
*   **Measured.** [Validation quickstart: Security, isolation and multi-tenant governance](../specs/009-security-multitenancy/quickstart.md)
*   **Measured.** [Research & Decisions: Security, isolation and multi-tenant governance](../specs/009-security-multitenancy/research.md)
*   **Measured.** [Data Model: Performance, scalability and high availability](../specs/010-scalability-ha/data-model.md)
*   **Measured.** [Validation quickstart: Performance, scalability and high availability](../specs/010-scalability-ha/quickstart.md)
*   **Measured.** [Research & Decisions: Performance, scalability and high availability](../specs/010-scalability-ha/research.md)
*   **Measured.** [Data Model: GitOps, versioning and definition promotion](../specs/011-gitops-versioning/data-model.md)
*   **Measured.** [Validation quickstart: GitOps, versioning and definition promotion](../specs/011-gitops-versioning/quickstart.md)
*   **Measured.** [Research & Decisions: GitOps, versioning and definition promotion](../specs/011-gitops-versioning/research.md)
*   **Measured.** [Data Model: CLI, quickstarts, local testing and documentation](../specs/012-developer-experience/data-model.md)
*   **Measured.** [Validation quickstart: CLI, quickstarts, local testing and documentation](../specs/012-developer-experience/quickstart.md)
*   **Measured.** [Research & Decisions: CLI, quickstarts, local testing and documentation](../specs/012-developer-experience/research.md)

## 2026-10-09

*   **Decided.** [Architecture decision 0010: Compensations and reconciliations are derived steps of the definition](../adr/ADR-0010-compensations-are-derived-steps.md)
*   **Decided.** [Architecture decision 0012: Events pass through a durable inbox and a durable delivery table; matching is asynchronous and idempotent](../adr/ADR-0012-events-pass-through-a-durable-inbox-and-delivery-table.md)
*   **Decided.** [Architecture decision 0013: Scripts run in a container of their own, started by a runner the control plane never lets near its database](../adr/ADR-0013-scripts-run-in-containers-the-control-plane-never-touches.md)
*   **Decided.** [Architecture decision 0023: Large payloads live in a provider-neutral blob store and travel as descriptors](../adr/ADR-0023-blob-store-claim-check.md)

## 2026-10-10

*   **Decided.** [Architecture decision 0014: Transactions begin in a task of their own, because sqlx 0.9.0 can be cut off halfway](../adr/ADR-0014-transactions-begin-where-nothing-can-cut-them-off.md)
*   **Decided.** [Architecture decision 0015: SDKs meet the server by minor version of the worker protocol, and are held to one conformance suite](../adr/ADR-0015-sdks-meet-the-server-by-minor-version-and-are-held-to-one-conformance-suite.md)
*   **Decided.** [Architecture decision 0016: The Studio is a same-origin app over the REST API; the server validates and compares, and live views follow the journal by sequence](../adr/ADR-0016-the-studio-is-a-same-origin-app-over-the-rest-api-that-follows-runs-by-journal-sequence.md)

## 2026-10-11

*   **Decided.** [Architecture decision 0017: Telemetry is derived from the journal, never produced on the write path; conditions that need a person are found by looking](../adr/ADR-0017-telemetry-is-derived-from-the-journal-and-conditions-are-found-by-looking.md)
*   **Decided.** [Architecture decision 0018: Publishing is one transaction, the active pointer has a history that is only added to, and an approval is of a document](../adr/ADR-0018-publishing-is-one-transaction-the-pointer-has-a-history-and-an-approval-is-of-a-document.md)
*   **Decided.** [Architecture decision 0019: The first day runs on the real engine with canned answers, a development identity provider is a separate thing that refuses to run anywhere else, and the documentation is checked by the tool it describes](../adr/ADR-0019-the-first-day-runs-on-the-real-engine-with-canned-answers-and-a-development-identity-provider.md)
*   **Decided.** [Architecture decision 0021: C# builds use a curated offline toolchain and signed binary artifacts](../adr/ADR-0021-csharp-builds-use-a-curated-offline-toolchain.md)
*   **Decided.** [Architecture decision 0022: Supervisor denials commit before acknowledgement](../adr/ADR-0022-supervisor-denials-commit-before-acknowledgement.md)
*   **Measured.** [Feature 011 validation — 2026-10-11](../specs/011-gitops-versioning/validation-2026-10-11.md)

## 2026-10-12

*   **Decided.** [Architecture decision 0020: The scheduler's work is sharded by run and owned by lease with a fence in the action's transaction, a pass shares its batch between tenants by weight, and what scales is measured before it is promised](../adr/ADR-0020-the-scheduler-is-sharded-by-run-and-owned-by-lease-with-a-fence.md)
*   **Decided.** [Architecture decision 0024: Go and Java use signed v3 artifacts and dedicated trusted hosts](../adr/ADR-0024-go-and-java-use-native-v3-artifacts.md)
*   **Decided.** [Architecture decision 0025: Outbound brokers share the durable delivery pipeline](../adr/ADR-0025-outbound-brokers-share-the-durable-delivery-pipeline.md)
*   **Decided.** [Architecture decision 0026: Authenticate webhook identities at the transport boundary](../adr/ADR-0026-webhook-identity-profiles.md)
*   **Decided.** [Architecture decision 0027: Durable content, log, rate and retention quotas](../adr/ADR-0027-durable-content-rate-and-retention-quotas.md)
*   **Decided.** [Architecture decision 0028: Authorized structural payload inspection](../adr/ADR-0028-authorized-structural-payload-inspection.md)
*   **Decided.** [Architecture decision 0029: Worker task streams spend finite receive credit](../adr/ADR-0029-worker-task-streams-spend-finite-receive-credit.md)
*   **Measured.** [Worker task streaming completion contract](../specs/006-sdk-multilanguage/stream-completion.md)
*   **Measured.** [Send signal — T007-056 / G167](../specs/007-workflow-studio/signal-completion.md)

## 2026-10-14

*   **Specified.** [Durable workflow primitives and practical SDK examples](../specs/014-workflow-primitives/spec.md)
*   **Decided.** [Architecture decision 0030: Structured instances share the reducer and continuation creates an explicit chain](../adr/ADR-0030-structured-instances-and-continuation-chains.md)
*   **Decided.** [Architecture decision 0031: Declared operations disclose only their authorized business results](../adr/ADR-0031-declared-operation-result-disclosure.md)
*   **Decided.** [Architecture decision 0032: Extend the existing workflow IR additively](../adr/ADR-0032-additive-workflow-ir.md)
*   **Measured.** [Structured durable instances and explicit continuation chains](../specs/014-workflow-primitives/adr-proposal-structured-primitives.md)
*   **Measured.** [Spec Kit consistency analysis](../specs/014-workflow-primitives/analysis.md)
*   **Measured.** [Data model: accepted durable primitive design](../specs/014-workflow-primitives/data-model.md)
*   **Measured.** [Validation guide: workflow primitives and examples](../specs/014-workflow-primitives/quickstart.md)
*   **Measured.** [Research: workflow primitives](../specs/014-workflow-primitives/research.md)
*   **Measured.** [Validation report — feature 014](../specs/014-workflow-primitives/validation-report.md)

## 2026-10-16

*   **Specified.** [Database connections, OpenBao secrets and shared execution](../specs/017-database-connections/spec.md)
*   **Decided.** [Architecture decision 0033: Payload values are classified per field, and an unmarked field is personal data](../adr/ADR-0033-payload-values-are-classified-per-field.md)
*   **Decided.** [Architecture decision 0035: Reusable database connections and managed execution](../adr/ADR-0035-database-connections-and-managed-execution.md)
*   **Measured.** [Feature 017 — Baseline, source notes and confirmed choices](../specs/017-database-connections/research.md)

## 2026-10-17

*   **Specified.** [Per-field payload classification](../specs/016-payload-classification/spec.md)
*   **Measured.** [Spec Kit consistency analysis](../specs/016-payload-classification/analysis.md)
*   **Measured.** [Data model: per-field payload classification](../specs/016-payload-classification/data-model.md)
*   **Measured.** [Validation guide: per-field payload classification](../specs/016-payload-classification/quickstart.md)
*   **Measured.** [Research: per-field payload classification](../specs/016-payload-classification/research.md)
*   **Measured.** [Data model — feature 017](../specs/017-database-connections/data-model.md)
*   **Measured.** [Feature 017 delivery traceability](../specs/017-database-connections/traceability.md)
*   **Measured.** [Verification — feature 017](../specs/017-database-connections/verification.md)

## 2026-10-18

*   **Decided.** [Architecture decision 0037: Stable parent identity guards in child-chain handoff](../adr/ADR-0037-stable-parent-identity-guards-for-child-handoff.md)
*   **Decided.** [Architecture decision 0038: Production incidents follow execution lock entry](../adr/ADR-0038-production-incidents-follow-execution-lock-entry.md)
*   **Decided.** [Architecture decision 0039: Stable rerun source identity guards](../adr/ADR-0039-stable-rerun-source-identity-guards.md)

## 2026-10-24

*   **Decided.** [Architecture decision 0036: Integrate scoped execution, managed databases and classified disclosure](../adr/ADR-0036-integrated-scoped-managed-and-classified-execution.md)

## 2026-10-25

*   **Decided.** [Architecture decision 0040: Release checkpoints preserve incomplete feature boundaries](../adr/ADR-0040-release-checkpoints-preserve-incomplete-feature-boundaries.md)
*   **Measured.** [Integrated release gates — 2026-10-25](../specs/016-payload-classification/release-gates-2026-10-25.md)

## 2026-10-26

*   **Measured.** [Capacity eligibility after a policy reduction (B1c) — resolved by owner decision O701](../specs/014-workflow-primitives/capacity-eligibility.md)
*   **Measured.** [Control entry admission — bounded 0.3 increment](../specs/014-workflow-primitives/control-entry-admission.md)
*   **Measured.** [Implementation ledger for release 0.3.0](../specs/014-workflow-primitives/implementation-ledger.md)
*   **Measured.** [Scoped collection timers — staged 0.3 increment](../specs/014-workflow-primitives/scoped-timer-runtime.md)

## 2026-10-27

*   **Specified.** [Schedules and bulk run operations](../specs/018-schedules-bulk-operations/spec.md)
*   **Specified.** [Worker deployments and dispatch](../specs/019-worker-deployments-dispatch/spec.md)
*   **Specified.** [Run visibility, analytics and archival](../specs/020-visibility-analytics-archival/spec.md)
*   **Specified.** [Integration resources, managed operations, variables and triggers](../specs/021-integration-resources-triggers/spec.md)
*   **Specified.** [Flow control and step policies](../specs/022-flow-control-step-policies/spec.md)
*   **Specified.** [Additional script languages](../specs/023-script-languages/spec.md)
*   **Specified.** [Data engines and pipelines](../specs/024-data-engines-pipelines/spec.md)
*   **Specified.** [AI agents and MCP](../specs/025-ai-agents-mcp/spec.md)
*   **Specified.** [Invocation and human-interaction surfaces](../specs/026-invocation-human-surfaces/spec.md)
*   **Specified.** [Internal apps](../specs/027-internal-apps/spec.md)
*   **Specified.** [Developer tooling — time-skipping tests, interceptors, VS Code, Git sync and a curated template hub](../specs/028-developer-tooling/spec.md)
*   **Specified.** [Custom roles, groups, folders and per-operation access lists](../specs/029-custom-roles-folders/spec.md)
*   **Specified.** [Cross-namespace service operations](../specs/030-cross-namespace-services/spec.md)
*   **Specified.** [Client-side payload encryption](../specs/031-client-side-encryption/spec.md)
*   **Specified.** [Multi-region replication and active-passive failover](../specs/032-multi-region-failover/spec.md)
*   **Specified.** [Redis Streams for internal notifications and outbound callbacks](../specs/033-redis-streams/spec.md)
*   **Specified.** [Official Rust SDK — release0.3](../specs/034-rust-sdk/spec.md)
*   **Specified.** [Apache Iceberg writes and step-output destinations](../specs/035-iceberg-write-steps/spec.md)
*   **Decided.** [Architecture decision 0069: Redis Streams share outbox and delivery authority](../adr/ADR-0069-redis-streams-share-outbox-and-delivery-authority.md)
*   **Decided.** [Architecture decision 0070: Rust shares the canonical SDK contract](../adr/ADR-0070-rust-sdk-shares-the-canonical-sdk-contract.md)
*   **Measured.** [B1d.1 — bounded read-only discovery of vacant child-root groups](../specs/014-workflow-primitives/capacity-discovery.md)
*   **Measured.** [Vacate and Acquire for ChildRoot capacity members (B1d.2 / B2) — proposal D706–D715, revision 2](../specs/014-workflow-primitives/capacity-vacate-acquire.md)
*   **Measured.** [Actual released-worker Applied reconciliation checkpoint](../specs/014-workflow-primitives/release-upgrade-applied-profile.md)
*   **Measured.** [Actual released-worker in-flight lease checkpoint](../specs/014-workflow-primitives/release-upgrade-inflight-profile.md)
*   **Measured.** [Released-worker Applied output quota and original-effect drain](../specs/014-workflow-primitives/release-upgrade-output-quota.md)
*   **Measured.** [Released v0.2.0 active-data compatibility checkpoint](../specs/014-workflow-primitives/release-upgrade-profile.md)
*   **Measured.** [Qualified event deadline processing checkpoint](../specs/014-workflow-primitives/scoped-event-deadlines.md)
*   **Measured.** [Scoped event-wait collection drain checkpoint](../specs/014-workflow-primitives/scoped-event-drain.md)
*   **Measured.** [Scoped event entry admission checkpoint](../specs/014-workflow-primitives/scoped-event-entry.md)
*   **Measured.** [Public collection event waits — v0.3 checkpoint](../specs/014-workflow-primitives/scoped-event-publication.md)
*   **Measured.** [Scoped event receipt and value transaction checkpoint](../specs/014-workflow-primitives/scoped-event-receipt.md)
*   **Measured.** [Scoped event dispatcher checkpoint](../specs/014-workflow-primitives/scoped-event-receiver.md)
*   **Measured.** [Scoped event collection scheduling checkpoint](../specs/014-workflow-primitives/scoped-event-scheduling.md)
*   **Measured.** [Scoped event wait storage: start/timeout boundary](../specs/014-workflow-primitives/scoped-event-storage.md)
*   **Measured.** [Scoped event waits — staged 0.3 boundary](../specs/014-workflow-primitives/scoped-event-waits.md)
*   **Measured.** [Explicit zero iteration policy — bounded O701 delivery](../specs/014-workflow-primitives/zero-iteration-policy.md)
*   **Measured.** [Data model — feature 018](../specs/018-schedules-bulk-operations/data-model.md)
*   **Measured.** [Quickstart — feature 018 demo](../specs/018-schedules-bulk-operations/quickstart.md)
*   **Measured.** [Feature 018 — Baseline, external semantics, decisions, gaps and owner questions](../specs/018-schedules-bulk-operations/research.md)
*   **Measured.** [Data model — feature 019 (proposed)](../specs/019-worker-deployments-dispatch/data-model.md)
*   **Measured.** [Quickstart: worker deployments and dispatch (planned demo)](../specs/019-worker-deployments-dispatch/quickstart.md)
*   **Measured.** [Feature 019 — Baseline, sources, decisions, gaps and owner questions](../specs/019-worker-deployments-dispatch/research.md)
*   **Measured.** [Data model — feature 020](../specs/020-visibility-analytics-archival/data-model.md)
*   **Measured.** [Quickstart — run visibility, analytics and archival (feature 020)](../specs/020-visibility-analytics-archival/quickstart.md)
*   **Measured.** [Feature 020 — Research: baseline, sources, decisions, gaps and owner questions](../specs/020-visibility-analytics-archival/research.md)
*   **Measured.** [Data model — feature 021](../specs/021-integration-resources-triggers/data-model.md)
*   **Measured.** [Quickstart — feature 021 demo (planned)](../specs/021-integration-resources-triggers/quickstart.md)
*   **Measured.** [Feature 021 — Baseline, sources, decisions, gaps and owner questions](../specs/021-integration-resources-triggers/research.md)
*   **Measured.** [Data model — feature 022 flow control and step policies](../specs/022-flow-control-step-policies/data-model.md)
*   **Measured.** [Quickstart (validation guide): flow control and step policies](../specs/022-flow-control-step-policies/quickstart.md)
*   **Measured.** [Feature 022 — Research: baseline, external semantics, decisions, gaps and owner questions](../specs/022-flow-control-step-policies/research.md)
*   **Measured.** [Data Model: Additional script languages (feature 023)](../specs/023-script-languages/data-model.md)
*   **Measured.** [Validation quickstart: Additional script languages (feature 023)](../specs/023-script-languages/quickstart.md)
*   **Measured.** [Research: Additional script languages (feature 023)](../specs/023-script-languages/research.md)
*   **Measured.** [Data model — feature 024](../specs/024-data-engines-pipelines/data-model.md)
*   **Measured.** [Quickstart — data engines and pipelines (planned demo)](../specs/024-data-engines-pipelines/quickstart.md)
*   **Measured.** [Feature 024 — Baseline, sources, decisions, gaps and owner questions](../specs/024-data-engines-pipelines/research.md)
*   **Measured.** [Data model — feature 025](../specs/025-ai-agents-mcp/data-model.md)
*   **Measured.** [Validation guide: AI agents and MCP](../specs/025-ai-agents-mcp/quickstart.md)
*   **Measured.** [Feature 025 — Research: baseline, external semantics, decisions, gaps and owner questions](../specs/025-ai-agents-mcp/research.md)
*   **Measured.** [Data model — feature 026](../specs/026-invocation-human-surfaces/data-model.md)
*   **Measured.** [Quickstart — feature 026 demo (happy path and failure scenarios)](../specs/026-invocation-human-surfaces/quickstart.md)
*   **Measured.** [Feature 026 — Baseline, external semantics, decisions, gaps and owner questions](../specs/026-invocation-human-surfaces/research.md)
*   **Measured.** [Data model — feature 027 internal apps](../specs/027-internal-apps/data-model.md)
*   **Measured.** [Quickstart — internal apps (planned demo)](../specs/027-internal-apps/quickstart.md)
*   **Measured.** [Feature 027 — Baseline, sources, decisions, gaps and owner questions](../specs/027-internal-apps/research.md)
*   **Measured.** [Data model — feature 028](../specs/028-developer-tooling/data-model.md)
*   **Measured.** [Quickstart — feature 028 (planned demo)](../specs/028-developer-tooling/quickstart.md)
*   **Measured.** [Feature 028 — Baseline, sources, decisions, gaps and owner questions](../specs/028-developer-tooling/research.md)
*   **Measured.** [Data model — feature 029](../specs/029-custom-roles-folders/data-model.md)
*   **Measured.** [Validation guide: custom roles, groups, folders and operation lists](../specs/029-custom-roles-folders/quickstart.md)
*   **Measured.** [Feature 029 — Baseline, sources, decisions, gaps and owner questions](../specs/029-custom-roles-folders/research.md)
*   **Measured.** [Data model — feature 030 cross-namespace service operations](../specs/030-cross-namespace-services/data-model.md)
*   **Measured.** [Quickstart: a call from orders to payments (proposed demo, not runnable yet)](../specs/030-cross-namespace-services/quickstart.md)
*   **Measured.** [Feature 030 — Baseline, sources, decisions, gaps and owner questions](../specs/030-cross-namespace-services/research.md)
*   **Measured.** [Data model: client-side payload encryption](../specs/031-client-side-encryption/data-model.md)
*   **Measured.** [Quickstart: client-side payload encryption (planned demo)](../specs/031-client-side-encryption/quickstart.md)
*   **Measured.** [Research: client-side payload encryption](../specs/031-client-side-encryption/research.md)
*   **Measured.** [Data model — feature 032 (proposed, not implemented)](../specs/032-multi-region-failover/data-model.md)
*   **Measured.** [Validation quickstart: multi-region replication and active-passive failover](../specs/032-multi-region-failover/quickstart.md)
*   **Measured.** [Research: Multi-region replication and active-passive failover (feature 032)](../specs/032-multi-region-failover/research.md)
*   **Measured.** [Feature033 transport contracts](../specs/033-redis-streams/contracts.md)
*   **Measured.** [Actual released callback publisher cold cutover](../specs/033-redis-streams/released-callback-cutover.md)
*   **Measured.** [Decisions and evidence — feature033](../specs/033-redis-streams/research.md)
*   **Measured.** [Feature033 validation — 2026-10-27](../specs/033-redis-streams/validation-report.md)
*   **Measured.** [Native Rust SDK contracts](../specs/034-rust-sdk/contracts.md)
*   **Measured.** [Decisions — Rust SDK](../specs/034-rust-sdk/research.md)
*   **Measured.** [Incremental verification — Rust SDK](../specs/034-rust-sdk/verification.md)
*   **Measured.** [Research and registers — feature 035 Apache Iceberg write steps](../specs/035-iceberg-write-steps/research.md)

## 2026-10-28

*   **Specified.** [Elastic scaling driven by telemetry](../specs/036-elastic-scaling/spec.md)
*   **Measured.** [Data model — 035 Iceberg writes and step-output destinations](../specs/035-iceberg-write-steps/data-model.md)
*   **Measured.** [Quickstart and validation guide — 035 Iceberg writes and step-output destinations](../specs/035-iceberg-write-steps/quickstart.md)
*   **Measured.** [Data Model: Elastic scaling driven by telemetry](../specs/036-elastic-scaling/data-model.md)
*   **Measured.** [Quickstart: validating elastic scaling (slice 1)](../specs/036-elastic-scaling/quickstart.md)
*   **Measured.** [Research & Decisions: Elastic scaling driven by telemetry](../specs/036-elastic-scaling/research.md)

## 2026-10-29

*   **Decided.** [Architecture decision 0050: Many-run operations admit runs under stable keys in one lock-ordered transaction, and never buffer a signal or reopen a run](../adr/ADR-0050-many-run-operations-admit-under-stable-keys-and-never-buffer-or-reopen.md)
*   **Measured.** [Dormant native ChildRoot Acquire](../specs/014-workflow-primitives/capacity-acquire.md)
*   **Measured.** [ChildRoot capacity coordination](../specs/014-workflow-primitives/capacity-coordinator.md)

## 2026-10-30

*   **Measured.** [Bounded ChildRoot holder discovery for O705](../specs/014-workflow-primitives/capacity-holder-discovery.md)

## 2026-11-01

*   **Specified.** [Explicit compensation failure and uncertain effects](../specs/037-compensation-safety/spec.md)
*   **Decided.** [Architecture decision 0076: Compensation failure and uncertain effects require explicit recovery authority](../adr/ADR-0076-compensation-failure-and-uncertain-effects.md)
*   **Measured.** [Planning analysis — feature 037](../specs/037-compensation-safety/analysis.md)
*   **Measured.** [Compensation safety — proposed state model](../specs/037-compensation-safety/data-model.md)
*   **Measured.** [Compensation safety — validation recipe](../specs/037-compensation-safety/quickstart.md)
*   **Measured.** [Compensation safety — approval and research record](../specs/037-compensation-safety/research.md)
*   **Measured.** [Validation report — compensation safety](../specs/037-compensation-safety/validation-report.md)

## 2026-11-02

*   **Decided.** [Architecture decision 0071: Lake writes and step-output destinations are managed effects recovered at the destination](../adr/ADR-0071-lake-writes-and-destinations-are-managed-effects-recovered-at-the-destination.md)

## 2026-11-04

*   **Decided.** [Architecture decision 0075: Worker leases retain ChildRoot possession through commit](../adr/ADR-0075-worker-leases-retain-child-root-possession.md)

## 2026-11-07

*   **Decided.** [Architecture decision 0079: The lake runner asks the sandbox runner for an attempt, never for a container](../adr/ADR-0079-the-lake-runner-asks-the-sandbox-runner-for-an-attempt-never-for-a-container.md)

## 2026-11-09

*   **Decided.** [Architecture decision 0080: A node that only the platform may write is a private document, not a member of the public schema](../adr/ADR-0080-a-node-only-the-platform-may-write-is-a-private-document.md)
*   **Measured.** [Verification: schedules and bulk run operations (feature 018, T018-075)](../specs/018-schedules-bulk-operations/verification.md)

## 2026-11-11

*   **Measured.** [Assessment: parity with Temporal and Windmill, and the path to better scale, performance and resilience](../verification/2026-11-11-parity-with-temporal-and-windmill.md)

## 2026-11-12

*   **Measured.** [Research: claim and transition efficiency (design 038)](../specs/038-claim-transition-efficiency/research.md)

## 2026-11-13

*   **Decided.** [Architecture decision 0056: Concurrency keys are durable permits taken after the run lock, and a queued run is granted oldest first by its own shard owner](../adr/ADR-0056-concurrency-keys-are-durable-permits-granted-by-the-waiters-shard-owner.md)
*   **Decided.** [Architecture decision 0081: CANCELSOURCE is switched on per process, engine first, until the instance-capability registry exists](../adr/ADR-0081-cancel-source-is-switched-on-per-process-until-the-capability-registry-exists.md)
*   **Decided.** [Architecture decision 0082: The instance registry records requirements only for the operator, a refused process stays up with a closed gate, and it learns of a requirement within one heartbeat](../adr/ADR-0082-the-instance-registry-records-requirements-only-for-the-operator-and-a-refused-process-stays-up-with-a-closed-gate.md)
*   **Decided.** [Architecture decision 0083: The cron triggers are handed to the schedule pass once, and only when their schedules have converged](../adr/ADR-0083-the-cron-triggers-are-handed-to-the-schedule-pass-once-and-only-when-they-have-converged.md)
*   **Decided.** [Architecture decision 0084: Step logs are a bounded, lossy, per-attempt record beside the journal](../adr/ADR-0084-step-logs-are-a-bounded-lossy-per-attempt-record-beside-the-journal.md)
*   **Decided.** [Architecture decision 0085: Step-log text is read under its own permission and redacted by value in the worker, by shape on the server](../adr/ADR-0085-step-log-text-is-read-under-its-own-permission-and-redacted-by-value-in-the-worker.md)
*   **Decided.** [Architecture decision 0086: Operator chains on triggers are declared data, their state is rows on the database clock, and a fenced pass seals a window that starts one run by its identity](../adr/ADR-0086-operator-chains-on-triggers-are-declared-data-and-a-fenced-pass-seals-a-window-that-starts-one-run.md)
*   **Decided.** [Architecture decision 0087: Collection operators are applied once at scope entry and the snapshot is the record](../adr/ADR-0087-collection-operators-are-applied-once-at-scope-entry-and-the-snapshot-is-the-record.md)
*   **Decided.** [Architecture decision 0088: Rate limits are a durable window of grants on the database clock, buffered work is granted by its shard owner's scheduler pass, and a claim never reads the window](../adr/ADR-0088-rate-limits-are-a-durable-window-of-grants-on-the-database-clock-and-the-scheduler-grants-never-the-claim.md)
*   **Decided.** [Architecture decision 0089: A gated step waits outside READY, and one fenced grant routine, driven by key, serves every waiter whatever its gates](../adr/ADR-0089-a-gated-step-waits-outside-ready-and-one-fenced-grant-routine-serves-every-waiter-by-key.md)
*   **Measured.** [Research: step logs per run (design 041)](../specs/041-step-logs/research.md)
*   **Measured.** [Research: stream operators (design 042)](../specs/042-stream-operators/research.md)

## 2026-11-14

*   **Decided.** [Architecture decision 0090: Every run input is checked against its pinned version's schema before the run is created](../adr/ADR-0090-every-run-input-is-checked-against-its-pinned-version-schema-before-the-run-is-created.md)
*   **Decided.** [Architecture decision 0091: A one-shot job, with a role that can do only that, hands the cron triggers over after a deployment, once the fleet is stable and converged](../adr/ADR-0091-a-one-shot-job-hands-the-cron-triggers-over-after-a-deployment.md)
*   **Measured.** [Validation report: stream operators (design 042)](../specs/042-stream-operators/validation-report.md)
*   **Measured.** [Research: run input validation (design 043)](../specs/043-run-input-validation/research.md)

## 2026-11-15

*   **Measured.** [Contracts of feature 041 (step logs)](../specs/041-step-logs/contracts.md)
*   **Measured.** [Data model of feature 041 (step logs)](../specs/041-step-logs/data-model.md)
*   **Measured.** [Validation report: run input validation (design 043)](../specs/043-run-input-validation/validation-report.md)

## 2026-11-16

*   **Decided.** [Architecture decision 0092: The application names a runtime only for the blob-source parse, and the run-input rules refined in the build](../adr/ADR-0092-the-application-names-a-runtime-only-for-the-blob-source-parse-and-the-run-input-rules-refined-in-the-build.md)

## 2026-11-19

*   **Measured.** [Validation report of feature 041 (step logs)](../specs/041-step-logs/validation-report.md)

## 2026-11-20

*   **Decided.** [Architecture decision 0095: The last step-log records of an attempt ride on its report](../adr/ADR-0095-the-last-step-log-records-of-an-attempt-ride-on-its-report.md)
*   **Decided.** [Architecture decision 0097: The step-log quota is charged to exact per-tenant leases, never to the usage row at commit](../adr/ADR-0097-the-step-log-quota-is-charged-to-exact-per-tenant-leases-never-to-the-usage-row-at-commit.md)

## 2026-11-21

*   **Decided.** [Architecture decision 0098: A lease the server never handed to the transport is withdrawn, with a new journal event behind a fleet requirement](../adr/ADR-0098-a-lease-the-server-never-handed-to-the-transport-is-withdrawn-behind-a-fleet-requirement.md)
*   **Decided.** [Architecture decision 0099: A lease of worker protocol 1.8 is provisional until its host acknowledges it, and a provisional lease that expires is withdrawn](../adr/ADR-0099-a-lease-of-protocol-1-8-is-provisional-until-its-host-acknowledges-it-and-a-provisional-lease-that-expires-is-withdrawn.md)
*   **Decided.** [Architecture decision 0100: Retired number: a fleet requirement may require another](../adr/ADR-0100-withdrawn-a-fleet-requirement-may-require-another.md) (withdrawn)

## 2026-11-24

*   **Decided.** [Architecture decision 0009: Single region with HA before active-active](../adr/ADR-0009-single-region-first.md)
*   **Decided.** [Architecture decision 0051: Deployment routing, task-token completion and push invocation are decided on the canonical attempt lease](../adr/ADR-0051-dispatch-modes-are-variations-of-the-attempt-lease.md)
*   **Decided.** [Architecture decision 0052: Warm script containers are an opt-in, per-artifact exception to one container per run](../adr/ADR-0052-warm-script-containers-are-an-opt-in-exception-to-one-container-per-run.md)
*   **Decided.** [Architecture decision 0053: Analytics is a journal-derived projection delivered to pluggable sinks through fenced per-sink cursors](../adr/ADR-0053-analytics-is-a-journal-derived-projection-delivered-through-per-sink-cursors.md)
*   **Decided.** [Architecture decision 0054: Run content leaves the hot store only through a verified archive under a namespace retention policy, and the run row stays as a stub](../adr/ADR-0054-run-content-leaves-the-hot-store-only-through-a-verified-archive-under-a-namespace-retention-policy.md)
*   **Decided.** [Architecture decision 0055: Integration resources reuse the managed-connection model, run in a separate managed executor, and new triggers are kinds of the existing inbox sources](../adr/ADR-0055-integration-resources-and-inbox-connector-kinds.md)
*   **Decided.** [Architecture decision 0057: Additional script languages reuse the container-per-run sandbox, the signed artifact families and closed offline catalogs](../adr/ADR-0057-additional-script-languages-reuse-the-sandbox-and-signed-artifacts.md)
*   **Decided.** [Architecture decision 0061: A link carries one narrow capability: an anonymous submitter may only submit its form, and a decision link never authorizes a decision](../adr/ADR-0061-link-bearers-hold-one-narrow-capability-and-never-decide.md)
*   **Decided.** [Architecture decision 0062: An internal app narrows its viewer's own authority through a server-side session, and author code runs only in an opaque-origin frame](../adr/ADR-0062-internal-apps-narrow-the-viewers-authority-and-confine-custom-code.md)
*   **Decided.** [Architecture decision 0063: Workflow time and infrastructure time are separate classes, and only a test deployment may move workflow time](../adr/ADR-0063-only-a-test-deployment-moves-workflow-time.md)
*   **Decided.** [Architecture decision 0064: Access grants only add; only a restricted folder or an operation list narrows them; one evaluator decides every operation](../adr/ADR-0064-access-grants-add-and-only-restricted-folders-and-operation-lists-narrow.md)
*   **Decided.** [Architecture decision 0065: Cross-namespace service operations cross the boundary only through durable operation messages, under a pinned contract, an endpoint allow-list and a declared result disclosure](../adr/ADR-0065-cross-namespace-operations-cross-only-through-durable-operation-messages.md)
*   **Decided.** [Architecture decision 0066: Payload encryption is client-side and declared; the engine never holds a codec key and treats encoded values as opaque](../adr/ADR-0066-client-side-payload-encryption.md)
*   **Decided.** [Architecture decision 0067: A cell has one writable region at a time, fails over active-passive by an operator's activation, and fences everything granted before it with a region epoch](../adr/ADR-0067-a-cell-has-one-writable-region-and-fails-over-by-a-fenced-epoch.md)
*   **Decided.** [Architecture decision 0068: Workflow Stream events are a fenced, budgeted, value-carrying log beside the journal, read only through a classified feed](../adr/ADR-0068-workflow-streams-are-a-fenced-classified-log-beside-the-journal.md)
*   **Decided.** [Architecture decision 0072: Scaling decisions are a deterministic evaluation, recorded with their inputs and published; the platform applies only what lives inside a replica](../adr/ADR-0072-scaling-decisions-are-deterministic-recorded-and-published-not-applied-by-the-platform.md)
*   **Decided.** [Architecture decision 0073: Connector partitions are shared by rank among the replicas that read them, and a connector's lag says why it is not draining](../adr/ADR-0073-connector-partitions-are-shared-by-rank-and-lag-says-why-a-consumer-is-not-draining.md)
*   **Decided.** [Architecture decision 0074: Platform operators act through their own listener and principal, and outside data comes from allowlisted, read-only sources](../adr/ADR-0074-platform-operators-act-through-their-own-listener-and-outside-data-comes-from-allowlisted-sources.md)
*   **Decided.** [Architecture decision 0103: A code workflow is a decider whose commands are IR nodes held in a per-run overlay, committed in the run's one transaction](../adr/ADR-0103-a-code-workflow-is-a-decider-whose-commands-are-ir-nodes-committed-in-the-run-transaction.md)
*   **Decided.** [Architecture decision 0104: Replay follows the activation window of the journal, pending work is derived from the journal, and the server holds a command chain over data the worker is not sent](../adr/ADR-0104-replay-follows-the-activation-boundary-and-the-server-holds-the-command-chain.md)
*   **Decided.** [Architecture decision 0105: A code run pins a code digest, moves to other code only on a person's request after a verified replay of its own history, and resets only within its code](../adr/ADR-0105-a-code-run-pins-a-code-digest-and-moves-only-after-a-verified-replay.md)
*   **Decided.** [Architecture decision 0106: Each SDK runs workflow code under a named determinism runtime, with the same deterministic primitives in six languages](../adr/ADR-0106-each-sdk-runs-workflow-code-under-a-named-determinism-runtime.md)
*   **Decided.** [Architecture decision 0107: Effects from code are leased steps in a code profile whose risk metadata the publisher owns, and a saga opened from code is planned by the engine](../adr/ADR-0107-effects-from-code-are-leased-steps-and-sagas-are-planned-by-the-engine.md)
*   **Decided.** [Architecture decision 0108: Signals, updates and queries of code runs reuse the platform's mechanisms, and every result a code run discloses is declared](../adr/ADR-0108-code-queries-are-answered-from-declared-state-and-worker-queries-are-ephemeral.md)
*   **Decided.** [Architecture decision 0109: Workflow tasks, worker queries and replay checks travel on the next free worker-protocol minor, as additive messages](../adr/ADR-0109-workflow-tasks-travel-on-the-next-free-worker-protocol-minor.md)
*   **Decided.** [Architecture decision 0145: At protocol 1.8, a hand-back the fleet cannot honour lapses](../adr/ADR-0145-at-protocol-1-8-a-hand-back-the-fleet-cannot-honour-lapses.md)
*   **Measured.** [Research: workflow as code (design 044)](../specs/044-workflow-as-code/research.md)
*   **Measured.** [Research register: design 045, activity timeouts and retry per failure code](../specs/045-activity-timeouts/research.md)
*   **Measured.** [Data model (design 046)](../specs/046-script-dependencies/data-model.md)
*   **Measured.** [Research and registers: package dependencies for TypeScript and Python scripts (design 046)](../specs/046-script-dependencies/research.md)
*   **Measured.** [Data model (design 047)](../specs/047-oauth-integration-hub/data-model.md)
*   **Measured.** [Research and registers: OAuth resources and a curated integration hub (design 047)](../specs/047-oauth-integration-hub/research.md)

## 2026-11-26

*   **Decided.** [Architecture decision 0058: Engine-local data transforms run in per-attempt sandboxes over immutable snapshots, and assets are published by an atomic PostgreSQL pointer](../adr/ADR-0058-sandboxed-data-transforms-and-pointer-publication.md)
*   **Decided.** [Architecture decision 0059: An agent step is an engine-driven loop whose every model call and tool call is a durable derived step, run outside the control plane within reserved budgets and a declared data ceiling](../adr/ADR-0059-agent-steps-are-engine-driven-loops-of-durable-derived-steps.md)
*   **Decided.** [Architecture decision 0060: The MCP server exposes only declared tools through a classified result projection, and the MCP client calls only pinned tools of registered servers](../adr/ADR-0060-mcp-exposes-declared-tools-and-calls-pinned-tools.md)
*   **Decided.** [Architecture decision 0078: The ChildRoot capacity group header is a lock nobody waits for, and possession moves only through fenced commands](../adr/ADR-0078-capacity-group-lock-order-and-possession-protocol.md)
*   **Decided.** [Architecture decision 0110: The timeouts of a leased step are deadlines on the database clock, only a deadline that ends a live attempt leaves its outcome unknown, and retry is decided per failure code](../adr/ADR-0110-step-timeouts-are-deadlines-on-the-database-clock-and-retry-is-decided-per-failure-code.md)
*   **Decided.** [Architecture decision 0111: A workflow version may declare buffered signals, kept in a bounded inbox of the run and consumed once by a later wait](../adr/ADR-0111-a-version-may-declare-buffered-signals-kept-in-a-bounded-per-run-inbox.md)
*   **Decided.** [Architecture decision 0112: Fleet requirements share one publication hold and one registry of replay floors](../adr/ADR-0112-fleet-requirements-share-one-publication-hold-and-one-registry-of-replay-floors.md)
*   **Decided.** [Architecture decision 0120: TypeScript and Python packages are resolved at publication through the platform's package gateway and run from a signed, read-only, content-addressed layer](../adr/ADR-0120-script-packages-are-resolved-at-publication-through-the-package-gateway-and-run-from-a-signed-read-only-layer.md)
*   **Decided.** [Architecture decision 0121: A namespace supply-chain policy gates publication, and a malicious-package advisory stops leases](../adr/ADR-0121-a-namespace-supply-chain-policy-gates-publication-and-a-malicious-package-advisory-stops-leases.md)
*   **Decided.** [Architecture decision 0122: OAuth tokens are held by a broker in the control plane, with values in a vault of their own, and executors receive only a current access token](../adr/ADR-0122-oauth-tokens-are-held-by-a-broker-in-the-control-plane-and-executors-receive-only-a-current-access-token.md)
*   **Decided.** [Architecture decision 0123: Hub integrations are signed data that specialise closed operation kinds, and are imported as pinned versions](../adr/ADR-0123-hub-integrations-are-signed-data-that-specialise-closed-operation-kinds-and-are-imported-as-pinned-versions.md)
*   **Decided.** [Architecture decision 0130: PostgreSQL high availability is a reference topology with a synchronous quorum and one moving address, and the platform acknowledges nothing a standby does not hold](../adr/ADR-0130-postgresql-high-availability-is-a-reference-topology-with-synchronous-quorum-and-one-moving-address.md)
*   **Decided.** [Architecture decision 0131: Migrations expand before a release and contract after it, and a binary refuses a schema it cannot use](../adr/ADR-0131-migrations-expand-before-and-contract-after-a-release-and-a-binary-refuses-a-schema-it-cannot-use.md)
*   **Decided.** [Architecture decision 0132: The journal is partitioned by the month a run was created, a run owns its payloads, and a month is dropped only when every run in it is purged](../adr/ADR-0132-the-journal-is-partitioned-by-the-month-a-run-was-created-and-a-run-owns-its-payloads.md)
*   **Decided.** [Architecture decision 0133: A poll stops after a run of contended probes, and starts spread by its process under contention](../adr/ADR-0133-a-poll-ends-after-a-run-of-contended-probes-and-starts-spread-by-its-process-under-contention.md)
*   **Decided.** [Architecture decision 0134: A ready step wakes parked streams after its commit, within and across processes](../adr/ADR-0134-a-ready-step-wakes-parked-streams-after-its-commit-within-and-across-processes.md)
*   **Decided.** [Architecture decision 0140: The control plane brokers each organization's sign-in and issues its own short-lived tokens; the tenant comes from the connection, never from a claim](../adr/ADR-0140-the-control-plane-brokers-federated-sign-in-and-issues-short-lived-platform-tokens-the-tenant-comes-from-the-connection.md)
*   **Decided.** [Architecture decision 0141: SAML responses are verified by the platform's own strict-profile verifier, in memory-safe code, with xmlsec as the test oracle](../adr/ADR-0141-saml-responses-are-verified-by-the-platforms-own-strict-profile-verifier-in-memory-safe-code-with-xmlsec-as-the-test-oracle.md)
*   **Decided.** [Architecture decision 0142: A federated person is a member linked to external identities; provisioning and groups arrive as durable rows, and a claim never authorizes by itself](../adr/ADR-0142-a-federated-person-is-a-member-linked-to-external-identities-and-provisioning-and-groups-arrive-as-durable-rows-claims-never-authorize.md)
*   **Decided.** [Architecture decision 0143: The Studio draws node kinds from one registry checked against the workflow schema and enabled by the capabilities the server advertises; a kind the server refuses is never offered](../adr/ADR-0143-the-studio-draws-node-kinds-from-one-registry-checked-against-the-schema-and-enabled-by-the-servers-capabilities.md)
*   **Decided.** [Architecture decision 0144: The approvals inbox asks the server which approvals the caller may decide now, through the same rule that decides; it never returns a policy](../adr/ADR-0144-the-approvals-inbox-asks-the-server-for-the-callers-own-eligibility-and-never-returns-a-policy.md)
*   **Decided.** [Architecture decision 0150: Security and audit events leave the platform as OCSF 1.10.0 projections of the native record, mapped by one total table and streamed by a cursor below the snapshot's xmin](../adr/ADR-0150-security-and-audit-events-leave-as-ocsf-projections-of-the-native-record.md)
*   **Decided.** [Architecture decision 0153: A trigger window is sealed only past the transaction horizon of its deadline, and trigger operators are activated through the instance registry](../adr/ADR-0153-a-window-is-sealed-only-past-the-transaction-horizon-of-its-deadline.md)
*   **Decided.** [Architecture decision 0154: Nested capacity membership is created by the engine inside the admitting transaction, the sweeper serves every member state with a quantum, and the worker's lock sequence is a checked file](../adr/ADR-0154-nested-capacity-membership-is-created-by-the-engine-and-the-sweeper-serves-every-member.md)
*   **Measured.** [Research: OpenTelemetry for the three signals, and OpenBao as the key and secret authority (design 015)](../specs/015-opentelemetry-and-openbao/research.md)
*   **Measured.** [Research: Nested collections and the capacity program (design 039)](../specs/039-nested-collections/research.md)
*   **Measured.** [Research: OCSF as the standard schema for security and audit events (design 040)](../specs/040-ocsf-event-standard/research.md)
*   **Measured.** [Research register: design 054, buffered signals](../specs/054-buffered-signals/research.md)

## 2026-11-27

*   **Decided.** [Architecture decision 0151: Every signal reaches an OpenTelemetry Collector, and each process keeps one exporter per signal that never blocks the work](../adr/ADR-0151-every-signal-reaches-the-collector-and-the-platform-keeps-one-exporter-per-signal.md)
*   **Decided.** [Architecture decision 0152: OpenBao Transit holds the platform's keys, secret values are sealed in PostgreSQL under tenant-derived wrapped data keys, and each custody has its own mount or path prefix, token and policy](../adr/ADR-0152-openbao-transit-holds-the-platform-keys-and-each-custody-has-its-own-mount-and-token.md)

## 2026-12-11

*   **Asked.** [Brief: the project is reorganised](briefs/2026-12-11-project-reorganisation.md)

## 2026-12-23

*   **Decided.** [Architecture decision 0158: The operator may trust an issuer for exactly one tenant; its tokens name a subject and never a tenant](../adr/ADR-0158-the-operator-may-trust-an-issuer-for-exactly-one-tenant.md)
*   **Decided.** [Architecture decision 0159: Proposed boundaries for three execution modes on one durable core](../adr/ADR-0159-three-execution-modes-share-one-durable-core.md)

## 2026-12-24

*   **Decided.** [Architecture decision 0160: Proposed SDK bindings to the Rust core](../adr/ADR-0160-sdk-bindings-to-the-rust-core.md)

## 2026-12-25

*   **Decided.** [Architecture decision 0161: Proposed optional internal notifications](../adr/ADR-0161-optional-internal-notifications.md)

## 2026-12-28

*   **Decided.** [Architecture decision 0162: Proposed write fence for caller-scoped receipts](../adr/ADR-0162-caller-scoped-receipts-require-a-write-fence.md)
