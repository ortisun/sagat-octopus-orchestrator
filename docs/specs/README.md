---
title: "The features and their specifications"
type: index
area: specs
date: 2026-10-07
summary: "Every feature with its number, its state and the release it is meant for, and links to its specification, its design and its plan."
---

# The features and their specifications

One folder for each feature: `spec.md` says what the platform will do, `design.md` how
it is built, and `plan.md` lists the steps. The rules are in
[the specification standard](../contributing/specification-standard.md). To use a
feature that is built, read [the guides](../guides/README.md), not this folder.

This page is written by `python3 scripts/check-docs.py --write` from the front matter
of each feature's specification. It is not edited by hand: a feature's state is the
`status` field of its `spec.md`, or of its `design.md` when it has no `spec.md`.

| Number | Feature | State | Release | Documents |
|---|---|---|---|---|
| 001 | Platform foundation and contracts | built |  | [specification](001-platform-foundation/spec.md), [design](001-platform-foundation/design.md), [plan](001-platform-foundation/plan.md), [3 notes](001-platform-foundation/) |
| 002 | Durable execution engine and scheduler | built |  | [specification](002-durable-execution/spec.md), [design](002-durable-execution/design.md), [plan](002-durable-execution/plan.md), [3 notes](002-durable-execution/) |
| 003 | Native sagas and compensations | built |  | [specification](003-sagas-compensations/spec.md), [design](003-sagas-compensations/design.md), [plan](003-sagas-compensations/plan.md), [3 notes](003-sagas-compensations/) |
| 004 | Triggers, webhooks, messaging and correlation | built |  | [specification](004-events-webhooks-messaging/spec.md), [design](004-events-webhooks-messaging/design.md), [plan](004-events-webhooks-messaging/plan.md), [3 notes](004-events-webhooks-messaging/) |
| 005 | Script registry, code editor and inline execution | built |  | [specification](005-inline-code-sandbox/spec.md), [design](005-inline-code-sandbox/design.md), [plan](005-inline-code-sandbox/plan.md), [3 notes](005-inline-code-sandbox/) |
| 006 | TypeScript, Go, Python, C# and Java SDKs | building |  | [specification](006-sdk-multilanguage/spec.md), [design](006-sdk-multilanguage/design.md), [plan](006-sdk-multilanguage/plan.md), [4 notes](006-sdk-multilanguage/) |
| 007 | Visual Studio, Monaco and runtime graph | built |  | [specification](007-workflow-studio/spec.md), [design](007-workflow-studio/design.md), [plan](007-workflow-studio/plan.md), [4 notes](007-workflow-studio/) |
| 008 | Distributed observability and operations | built |  | [specification](008-observability-operations/spec.md), [design](008-observability-operations/design.md), [plan](008-observability-operations/plan.md), [3 notes](008-observability-operations/) |
| 009 | Security, isolation and multi-tenant governance | built |  | [specification](009-security-multitenancy/spec.md), [design](009-security-multitenancy/design.md), [plan](009-security-multitenancy/plan.md), [3 notes](009-security-multitenancy/) |
| 010 | Performance, scalability and high availability | built |  | [specification](010-scalability-ha/spec.md), [design](010-scalability-ha/design.md), [plan](010-scalability-ha/plan.md), [3 notes](010-scalability-ha/) |
| 011 | GitOps, versioning and definition promotion | built |  | [specification](011-gitops-versioning/spec.md), [design](011-gitops-versioning/design.md), [plan](011-gitops-versioning/plan.md), [4 notes](011-gitops-versioning/) |
| 012 | CLI, quickstarts, local testing and documentation | built |  | [specification](012-developer-experience/spec.md), [design](012-developer-experience/design.md), [plan](012-developer-experience/plan.md), [3 notes](012-developer-experience/) |
| 013 | Federated login: each organization signs in through its own OIDC or SAML provider | approved |  | [design](013-federated-login/design.md) |
| 014 | Durable workflow primitives and practical SDK examples | building |  | [specification](014-workflow-primitives/spec.md), [design](014-workflow-primitives/design.md), [plan](014-workflow-primitives/plan.md), [29 notes](014-workflow-primitives/) |
| 015 | OpenTelemetry for the three signals, and OpenBao as the key and secret authority | approved |  | [design](015-opentelemetry-and-openbao/design.md), [1 notes](015-opentelemetry-and-openbao/) |
| 016 | Per-field payload classification | building |  | [specification](016-payload-classification/spec.md), [design](016-payload-classification/design.md), [plan](016-payload-classification/plan.md), [5 notes](016-payload-classification/) |
| 017 | Database connections, OpenBao secrets and shared execution | built |  | [specification](017-database-connections/spec.md), [design](017-database-connections/design.md), [plan](017-database-connections/plan.md), [4 notes](017-database-connections/) |
| 018 | Schedules and bulk run operations | building |  | [specification](018-schedules-bulk-operations/spec.md), [design](018-schedules-bulk-operations/design.md), [plan](018-schedules-bulk-operations/plan.md), [4 notes](018-schedules-bulk-operations/) |
| 019 | Worker deployments and dispatch | approved |  | [specification](019-worker-deployments-dispatch/spec.md), [design](019-worker-deployments-dispatch/design.md), [plan](019-worker-deployments-dispatch/plan.md), [3 notes](019-worker-deployments-dispatch/) |
| 020 | Run visibility, analytics and archival | approved |  | [specification](020-visibility-analytics-archival/spec.md), [design](020-visibility-analytics-archival/design.md), [plan](020-visibility-analytics-archival/plan.md), [3 notes](020-visibility-analytics-archival/) |
| 021 | Integration resources, managed operations, variables and triggers | approved |  | [specification](021-integration-resources-triggers/spec.md), [design](021-integration-resources-triggers/design.md), [plan](021-integration-resources-triggers/plan.md), [3 notes](021-integration-resources-triggers/) |
| 022 | Flow control and step policies | approved |  | [specification](022-flow-control-step-policies/spec.md), [design](022-flow-control-step-policies/design.md), [plan](022-flow-control-step-policies/plan.md), [3 notes](022-flow-control-step-policies/) |
| 023 | Additional script languages | approved |  | [specification](023-script-languages/spec.md), [design](023-script-languages/design.md), [plan](023-script-languages/plan.md), [3 notes](023-script-languages/) |
| 024 | Data engines and pipelines | approved |  | [specification](024-data-engines-pipelines/spec.md), [design](024-data-engines-pipelines/design.md), [plan](024-data-engines-pipelines/plan.md), [3 notes](024-data-engines-pipelines/) |
| 025 | AI agents and MCP | approved |  | [specification](025-ai-agents-mcp/spec.md), [design](025-ai-agents-mcp/design.md), [plan](025-ai-agents-mcp/plan.md), [3 notes](025-ai-agents-mcp/) |
| 026 | Invocation and human-interaction surfaces | approved |  | [specification](026-invocation-human-surfaces/spec.md), [design](026-invocation-human-surfaces/design.md), [plan](026-invocation-human-surfaces/plan.md), [3 notes](026-invocation-human-surfaces/) |
| 027 | Internal apps | approved |  | [specification](027-internal-apps/spec.md), [design](027-internal-apps/design.md), [plan](027-internal-apps/plan.md), [3 notes](027-internal-apps/) |
| 028 | Developer tooling — time-skipping tests, interceptors, VS Code, Git sync and a curated template hub | approved |  | [specification](028-developer-tooling/spec.md), [design](028-developer-tooling/design.md), [plan](028-developer-tooling/plan.md), [3 notes](028-developer-tooling/) |
| 029 | Custom roles, groups, folders and per-operation access lists | approved |  | [specification](029-custom-roles-folders/spec.md), [design](029-custom-roles-folders/design.md), [plan](029-custom-roles-folders/plan.md), [3 notes](029-custom-roles-folders/) |
| 030 | Cross-namespace service operations | approved |  | [specification](030-cross-namespace-services/spec.md), [design](030-cross-namespace-services/design.md), [plan](030-cross-namespace-services/plan.md), [3 notes](030-cross-namespace-services/) |
| 031 | Client-side payload encryption | approved |  | [specification](031-client-side-encryption/spec.md), [design](031-client-side-encryption/design.md), [plan](031-client-side-encryption/plan.md), [3 notes](031-client-side-encryption/) |
| 032 | Multi-region replication and active-passive failover | approved |  | [specification](032-multi-region-failover/spec.md), [design](032-multi-region-failover/design.md), [plan](032-multi-region-failover/plan.md), [3 notes](032-multi-region-failover/) |
| 033 | Redis Streams for internal notifications and outbound callbacks | building |  | [specification](033-redis-streams/spec.md), [design](033-redis-streams/design.md), [plan](033-redis-streams/plan.md), [4 notes](033-redis-streams/) |
| 034 | Official Rust SDK — release0.3 | built |  | [specification](034-rust-sdk/spec.md), [design](034-rust-sdk/design.md), [plan](034-rust-sdk/plan.md), [3 notes](034-rust-sdk/) |
| 035 | Apache Iceberg writes and step-output destinations | building |  | [specification](035-iceberg-write-steps/spec.md), [design](035-iceberg-write-steps/design.md), [plan](035-iceberg-write-steps/plan.md), [3 notes](035-iceberg-write-steps/) |
| 036 | Elastic scaling driven by telemetry | approved |  | [specification](036-elastic-scaling/spec.md), [design](036-elastic-scaling/design.md), [plan](036-elastic-scaling/plan.md), [3 notes](036-elastic-scaling/) |
| 037 | Explicit compensation failure and uncertain effects | building |  | [specification](037-compensation-safety/spec.md), [design](037-compensation-safety/design.md), [plan](037-compensation-safety/plan.md), [5 notes](037-compensation-safety/) |
| 038 | Claim and transition efficiency | building |  | [design](038-claim-transition-efficiency/design.md), [1 notes](038-claim-transition-efficiency/) |
| 039 | Nested collections and the capacity program | building |  | [design](039-nested-collections/design.md), [1 notes](039-nested-collections/) |
| 040 | OCSF as the standard schema for security and audit events | approved |  | [design](040-ocsf-event-standard/design.md), [1 notes](040-ocsf-event-standard/) |
| 041 | Step logs per run | building |  | [design](041-step-logs/design.md), [4 notes](041-step-logs/) |
| 042 | Stream operators | building |  | [design](042-stream-operators/design.md), [2 notes](042-stream-operators/) |
| 043 | Run input validation | building |  | [design](043-run-input-validation/design.md), [2 notes](043-run-input-validation/) |
| 044 | Workflow as code | approved |  | [design](044-workflow-as-code/design.md), [1 notes](044-workflow-as-code/) |
| 045 | Activity timeouts and retry per failure code | approved |  | [design](045-activity-timeouts/design.md), [1 notes](045-activity-timeouts/) |
| 046 | Package dependencies for TypeScript and Python scripts | approved |  | [design](046-script-dependencies/design.md), [2 notes](046-script-dependencies/) |
| 047 | OAuth resources and a curated integration hub | approved |  | [design](047-oauth-integration-hub/design.md), [2 notes](047-oauth-integration-hub/) |
| 048 | A reference high-availability topology for PostgreSQL, and the platform's side of a failover | approved |  | [design](048-high-availability/design.md) |
| 049 | Partitioning of the journal tables, joined to the retention of feature 020 | approved |  | [design](049-journal-partitioning/design.md) |
| 050 | The Studio catch-up: every executable node kind, the approvals inbox, the audit log | approved |  | [design](050-studio-catch-up/design.md) |
| 051 | A published benchmark against Temporal and Windmill | approved |  | [design](051-competitive-benchmark/design.md) |
| 052 | Hot-path dispatch: a bounded and spread poll, wake on commit, and a throughput gate | approved |  | [design](052-hot-path-dispatch/design.md) |
| 053 | Rolling upgrades with old and new writers on one database | approved |  | [design](053-rolling-upgrades/design.md) |
| 054 | Buffered signals | approved |  | [design](054-buffered-signals/design.md), [1 notes](054-buffered-signals/) |
