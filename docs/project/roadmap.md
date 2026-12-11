---
title: "Roadmap with gates and dependencies"
type: plan
area: project
date: 2026-10-07
summary: "Feature033 adds Redis Streams to the0.3 release scope: selectable internal notification transport and an additional callback destination."
---

# Roadmap with gates and dependencies

| Order | Feature | Demonstrable deliverable | Gate |
|---|---|---|---|
| 1 | 001 Platform Foundation | API/auth/namespace/schema, proto and local docker | Contract tests and tenant isolation |
| 2 | 002 Durable Engine | Run 2 steps and resume after crash | Fault injection outbox/lease |
| 3 | 003 Sagas | reserve→fail→compensate and reconciliation | External ambiguity simulation |
| 4 | 004 Events & Messaging | webhook→inbox→wait/signal, NATS/Kafka/SQS | Duplicate/out-of-order/DLQ |
| 6 | 005 Inline Scripts | publish/build/sandbox TS, Python, C# | Egress/resource isolation |
| 7 | 006 SDKs | five SDKs with a common contract | Compliance matrix per SDK |
| 8 | 007 Studio | editing, publish, runtime DAG + timeline | E2E author-to-run |
| 9 | 008 Observability | OTel, alerts, run operations | Diagnosis by correlation |
| 5 | 009 Security | advanced RBAC, secrets, tenant quotas | Pen-test and escape checks |
| 10 | 010 Scale & HA | sharding, fairness, HA and benchmarks | Throughput and recoverability |
| 11 | 011 GitOps & Versioning | versioning, promotion, diff, rollback | Old runs preserved |
| 12 | 012 Developer Experience | CLI, local testing on the real engine (no emulator), docs and examples | End-to-end onboarding |
| 13 | 013 Federated Login | Studio and CLI sign-in through each organization's OIDC or SAML provider, just-in-time provisioning, SCIM 2.0 users and groups, member management, session revocation ([design](../specs/013-federated-login/design.md)) | In 0.3.0 (Owner decision 2026-11-24-1); design drafted 2026-11-24, in review; Architecture decision 0140 to Architecture decision 0142 proposed |
| 14 | 014 Workflow Primitives | forEach/map, loops, approval, switch, Query/Update, Continue-As-New | 0.3 work in progress; two tasks remain open in [tasks.md](../specs/014-workflow-primitives/plan.md) (Task 014-043, the release gates, and Task 014-044, the documentation); [increment evidence](../specs/014-workflow-primitives/implementation-ledger.md) |
| 39 | 039 Nested Collections | General nesting of the 014 primitives and the capacity program it needs (holder discovery, sweeper, creator, runnable predicate, activation), moved out of 014 by Owner decision 2026-11-12-6 ([design](../specs/039-nested-collections/design.md)) | Draft placeholder; needs Architecture decision 0078 accepted and its open items decided by the owner |
| 40 | 040 OCSF Event Standard | The audit trail, then security incidents and alerts, available in the Open Cybersecurity Schema Framework shape as a projection of the native record, so a SIEM reads them without a custom parser ([design](../specs/040-ocsf-event-standard/design.md)) | Draft; needs the owner's answers to Owner question 040-001 to Owner question 040-007 |
| 42 | 042 Stream Operators | Reactive-stream operators as declared data, evaluated by the engine: on a trigger (debounce, window, filter, map, distinct, skip, take, ignoreElements, flatMap between the inbox and the start of a run) and on a `forEach` (filter, map, flatMap, skip, take, distinct, window by count), asked for by the owner on 2026-11-13 ([design](../specs/042-stream-operators/design.md)) | Draft. The server half of the collection operators (slice 1) is built on `develop`, traced requirement by requirement in [traceability](traceability.md) (2026-11-14) with its measurement in the [validation report](../specs/042-stream-operators/validation-report.md); none of its 53 tasks is ticked, because a design that is not approved keeps its tasks unticked. Owner answered Owner question 042-001 to Owner question 042-009 (Owner decision 2026-11-13-15): the collection operators (S0, S1) are in release 0.3.0, the trigger operators (S2 to S5) in a later release; Architecture decision 0086 and Architecture decision 0087 accepted (Owner decision 2026-11-13-17) and revised after the review of 2026-11-13 |
| 15 | 015 OpenTelemetry and OpenBao | all three signals through a Collector; OpenBao as the secret and key authority | Draft specification only (was the second 013; renumbered by the owner on 2026-10-16) |
| 16 | 016 Payload Classification | per-field classification (`public`, `internal`, `pii`, `secret`) of run payloads, audited disclosure by level, `payload:reveal-pii` | Implemented and merged into 0.2.0; final integration gates passed on 2026-10-26 ([evidence](../specs/016-payload-classification/release-gates-2026-10-25.md)); includes the documented event-read break. Eight feature-014 tasks remain open under Architecture decision 0040 |
| 17 | 017 Database Connections | UI-managed PostgreSQL connections and OpenBao secrets shared by SDK, visual and ad hoc workflows/steps ([spec](../specs/017-database-connections/spec.md)) | Implemented and merged into 0.2.0; real PostgreSQL/OpenBao faults, five-SDK/UI parity, full Compose and recovery passed ([evidence](../specs/017-database-connections/verification.md)). Production installation remains operator-managed |
| 18 | 018 Schedules and Bulk Operations | first-class schedules (overlap, backfill, catch-up, pause, trigger-now), batch operations over a run selection, reset to a point as a new run, Signal/Update-with-Start, business workflow ids ([spec](../specs/018-schedules-bulk-operations/spec.md)) | Approved by the owner on 2026-10-29 (Architecture decision 0050 accepted); in implementation, progress in its `tasks.md`. Needs 019, 020 and 022 only for the tasks marked blocked there |
| 19 | 019 Worker Deployments and Dispatch | worker deployment versions (pinned/auto-upgrade, ramp, drain), priority and fairness keys, heartbeat checkpoints, task-token completion, push dispatch, opt-in warm script containers, worker insights ([spec](../specs/019-worker-deployments-dispatch/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0051 and Architecture decision 0052 proposed |
| 20 | 020 Visibility, Analytics and Archival | classified search attributes, a bounded list query language and saved views; journal-derived analytics projection with pluggable sinks; verified archival under a namespace retention policy ([spec](../specs/020-visibility-analytics-archival/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0053 and Architecture decision 0054 proposed |
| 21 | 021 Integration Resources and Triggers | typed resources and managed operations (HTTP, GraphQL, S3, SMTP, Slack), variables, PostgreSQL CDC, custom HTTP routes, WebSocket, MQTT, Pub/Sub, Service Bus and e-mail triggers ([spec](../specs/021-integration-resources-triggers/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0055 accepted with its 2026-11-24 amendment (delegate, Owner decision 2026-11-24-4); readiness review 2026-11-24 with build slices in its plan |
| 22 | 022 Flow Control and Step Policies | step result cache, early return, failure handlers, concurrency limits by key, standalone steps, draft test mode ([spec](../specs/022-flow-control-step-policies/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0056 accepted. Release 0.3.0 slice (Owner decision 2026-11-13-11): concurrency limits by key (US02) plus rate limits per window with buffering (US07, Architecture decision 0088 accepted); specified and planned, not built |
| 23 | 023 Additional Script Languages | Bash, PowerShell, PHP and Rust scripts in the feature-005 sandbox model ([spec](../specs/023-script-languages/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0057 accepted with its 2026-11-24 amendment (delegate, Owner decision 2026-11-24-4); readiness review 2026-11-24 with build slices in its plan |
| 24 | 024 Data Engines and Pipelines | MySQL/MariaDB, SQL Server, BigQuery, Snowflake, DuckDB; sandboxed DuckDB/Polars transforms, data assets, lineage, freshness, write-audit-publish ([spec](../specs/024-data-engines-pipelines/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0058 proposed |
| 25 | 025 AI Agents and MCP | durable agent step, MCP server and client, LLM provider resources ([spec](../specs/025-ai-agents-mcp/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0059 and Architecture decision 0060 proposed |
| 26 | 026 Invocation and Human Surfaces | generated and public forms, run-and-wait, per-workflow OpenAPI, Workflow Streams, approvals and notifications through channels ([spec](../specs/026-invocation-human-surfaces/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0061 and Architecture decision 0068 accepted with their 2026-11-24 amendments (delegate, Owner decision 2026-11-24-4); readiness review 2026-11-24 with build slices in its plan |
| 27 | 027 Internal Apps | bounded app builder over declared operations, viewer-narrowed sessions, sandboxed custom components ([spec](../specs/027-internal-apps/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0062 proposed; scope admitted by constitution 5.0.0 (Owner question 1360 answered by Owner decision 2026-11-24-2) |
| 28 | 028 Developer Tooling | time-skipping test environment, SDK interceptors, VS Code extension, Studio↔Git sync, curated template hub ([spec](../specs/028-developer-tooling/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0063 proposed |
| 29 | 029 Custom Roles and Folders | custom roles, groups, folders with ACLs, per-operation access lists ([spec](../specs/029-custom-roles-folders/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0064 proposed; IdP groups depend on 013 |
| 30 | 030 Cross-namespace Services | Nexus-like service contracts and operations within one tenant ([spec](../specs/030-cross-namespace-services/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0065 proposed |
| 31 | 031 Client-side Encryption | SDK payload codecs with customer-held keys, codec server, opacity checks at publication ([spec](../specs/031-client-side-encryption/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), not built; Architecture decision 0066 proposed |
| 32 | 032 Multi-region Failover | active-passive cells with fenced region epochs ([spec](../specs/032-multi-region-failover/spec.md)) | Approved for implementation (Owner decision 2026-11-11-1), in 0.3.0, not built; Architecture decision 0067 accepted (Owner decision 2026-11-24-507); the constitution amendment is applied in 5.0.0 (Owner decision 2026-11-24-2); builds after design 048 |
| 35 | 035 Iceberg Writes and Step-Output Destinations | managed workflow steps that append, overwrite or upsert records into customer Apache Iceberg tables (REST, Glue, Hive, JDBC catalogs; S3, GCS, ADLS storage) through a new 017 connection kind, recovered by an effect-key lookup in the table history; synchronous step-output destinations (Iceberg, PostgreSQL, object storage, ClickHouse, broker streams), with the asynchronous mode in 020 ([spec](../specs/035-iceberg-write-steps/spec.md)) | Specified and planned (2026-10-27); Architecture decision 0071 accepted and implementation started 2026-11-02; 20 of its 129 tasks ticked with their evidence in [tasks.md](../specs/035-iceberg-write-steps/plan.md) |
| 41 | 041 Step Logs per Run | The lines a step's code logs are sent by the worker (protocol 1.7, six SDKs), stored per attempt beside the journal with ceilings, redaction and a retention period, and read through `GET /runs/{runId}/logs`, a live stream and a Studio screen, chosen for 0.3.0 by Owner decision 2026-11-13-9 ([design](../specs/041-step-logs/design.md)) | Approved on 2026-11-16 ([design doc](../specs/041-step-logs/design.md), its Status line and approval record), after the architecture, security and correctness reviews and `egm-review`; owner answers Owner decision 2026-11-13-14 and Owner decision 2026-11-13-18; Architecture decision 0084 and Architecture decision 0085 accepted (Owner decision 2026-11-13-17) and revised; 2 of its 32 tasks ticked |

**Realistic milestones:** M0=contracts and journal spike; M1=durable vertical slice; M2=sagas/events; M3=scripts and first SDK; M4=Studio; M5=enterprise hardening; M6=multi-SDK/HA. Avoid estimates without team composition and benchmark.

Feature033 adds Redis Streams to the0.3 release scope: selectable internal notification transport
and an additional callback destination. PostgreSQL/gRPC semantics stay unchanged. Track its
[acceptance tasks](../specs/033-redis-streams/plan.md) and actual validation evidence alongside the
remaining feature014 gates; its implementation does not waive those release requirements.

Feature036 (Elastic scaling driven by telemetry) was proposed 2026-10-28 as the follow-up of
feature010: lag for Kafka, NATS and SQS consumers, balanced Kafka partition assignment, scaling signals and
policies declared by configuration and through the management interface, pulled sources, and horizontal and
vertical decisions with an explanation. It has a [spec](../specs/036-elastic-scaling/spec.md) with five
clarifications, a [plan](../specs/036-elastic-scaling/design.md), Architecture decision 0072 to Architecture decision 0074 (accepted 2026-11-24 under the owner's delegation) and
[94 tasks](../specs/036-elastic-scaling/plan.md) for the first delivery; the owner approved it for implementation on
2026-11-11 (Owner decision 2026-11-11-1); nothing implemented. The owner decided Owner question 1703 and Owner question 1706–Owner question 1709 (first delivery: consumer lag, balanced
partitions, policies by configuration and API, pulled sources, export to the autoscaling provider). Owner question 1700–Owner question 1702,
Owner question 1704 and Owner question 1710 were decided on 2026-11-24 under the owner's delegation, as recommended (Owner decisions 2026-11-24-500
to 2026-11-24-504); the plan's "Readiness against `develop` (2026-11-24)" lists the build slices.

**Dependencies:** `001 → 002 → {003,004,009} → {005,006,007} → {008,011,012} → 010`, with cross-cutting security from 001; later phases can advance in parallel once contracts stabilize.

**Release 0.3.0 is the full-parity release (Owner decision 2026-11-24-1, 2026-11-24):** everything above that is not built is in
0.3.0, together with these new designs, numbered here so that parallel sessions do not take the same number:

| Design | Subject |
|---|---|
| 044 | Workflow as code: a procedural code-first mode replayed against the journal in the six SDKs (Owner decision 2026-11-24-3), starting with a determinism study per language |
| 045 | Activity timeouts (schedule-to-start, schedule-to-close, heartbeat timeout per activity) and non-retryable error types |
| 046 | Package dependencies for TypeScript and Python scripts under a supply-chain policy (gap G97 of feature 005) |
| 047 | OAuth resources and a curated integration hub |
| 048 | A reference high-availability topology for PostgreSQL and rolling upgrades with N and N-1 writers |
| 049 | Partitioning of `run_events`, `payloads` and the other journal tables, joined to the retention of 020 |
| 050 | The Studio catch-up: every executable node kind, the approvals inbox, the audit log ([design](../specs/050-studio-catch-up/design.md), drafted 2026-11-24, in review; Architecture decision 0143 and Architecture decision 0144 proposed; Architecture decision 0101 accepted with conditions, Owner decision 2026-11-24-700) |
| 051 | A published benchmark of the same workflow shapes on this platform, Temporal and Windmill, crash-recovery time included |

**Features 027, 028 and 029 are ready for the build (2026-11-24):** re-read against `develop`, their stale lines fixed,
their open questions answered, Architecture decision 0062, Architecture decision 0063 and Architecture decision 0064 accepted and their checklist items settled under the
owner's delegation (Owner decisions 2026-11-24-701 to 2026-11-24-716); each `tasks.md` ends with build slices for two
parallel builders. Identity-provider groups and member management, which 029 waited for, are design 013's.

013 (federated login) and 015 (OpenTelemetry and OpenBao) keep their numbers and get their specifications. The constitution
is amended to admit this scope (Owner decision 2026-11-24-2): version 5.0.0, described in its
Sync Impact Report. Constitution 5.1.0 (Owner decision 2026-11-25-3)
admits 020's per-run purge and 049's partition retirement after a verified archive, a third declared set of
Principle V for 021 and 047, and design 052's throughput gate (its report).

**Parity drafts 018–032 (2026-10-26):** proposed to bring Temporal and Windmill capabilities into the platform's architecture. The owner approved 018 on 2026-10-29 and 019 to 032 for implementation on 2026-11-11 (Owner decision 2026-11-11-1); 019 to 032 are not built. Suggested order, for the owner to confirm: `{018, 019, 020, 022} → {021, 026, 028, 029} → {023, 024, 025, 027, 030, 031} → 032`, because 018 consumes 020's run selector, 025 and 027 consume 022's standalone steps and 026's Streams and forms, 031 uses 028's interceptors, 029's identity-provider groups wait for 013, and 032 needed a constitution amendment (made in 5.0.0 on 2026-11-24). The cross-feature notes are in SPECIFICATION-INDEX.md.

### Capacity increment in progress — 2026-10-29

Feature014's [dormant ChildRoot Acquire](../specs/014-workflow-primitives/capacity-acquire.md)
adds fenced possession transfer and original-key reconciliation beside Vacate/Finish. Native and
integrated acceptance is in progress; canonical tasks and the release remain open. Runnable work,
sweeper/callers, claim guards, nested admission and quota/backfill remain required before activation.

### Approved direction — compensation safety, 2026-11-01

[Feature 037](../specs/037-compensation-safety/spec.md) records approved S1-B/S2-B: preserve review
across cancellation, retain explicit truthful terminal failure and qualify uncertain-effect recovery.
Dependencies: 003/014 execution, 009 authority and shared SDK/Studio contracts. Gate order: reviewed
Constitution/ADR adoption diff → approved detailed design → traced red-first implementation and
persistence/fault/client acceptance → provider qualification where applicable. The approved
[delivery plan](../specs/037-compensation-safety/design.md) is now in implementation verification;
no completion, new service, qualified provider, merge, release or date is implied. Delivery 1
enables no qualification exception. US04 remains a provider-evidence/design gate; full feature
acceptance cannot be declared from the first delivery.
