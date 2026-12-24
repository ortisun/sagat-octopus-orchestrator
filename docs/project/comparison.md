---
title: "Sagat compared with Temporal, Windmill and DBOS"
type: reference
area: project
date: 2026-12-11
summary: "How Sagat compares with Temporal, Windmill and DBOS, and what remains to prove before 1.0.0."
---

# Sagat compared with Temporal, Windmill and DBOS

[Release 1.0.0](roadmap.md#full-functional-parity-for-100) requires full functional parity
with all three products across all editions, including Enterprise and Cloud.
Every capability must be available in self-hosted Sagat. The tables cover known gaps.
The inventory of capabilities by edition and version is still incomplete.

The facts about Temporal and Windmill were read from their own documentation, changelogs and
security advisories on 2026-12-11. Maturity labels and prices change: open the linked page
before quoting one. The state of Sagat is what the code on `develop` showed on that day
(commit `0a234395`), read from the sources and the tests; nothing was run for this page.

| Word in the Sagat column | Meaning |
|---|---|
| built | the code and its tests are on `develop` |
| partly | some of it is on `develop`; the cell says what is missing |
| off by default | built, behind a switch that a deployment must turn on |
| in a branch | in an open pull request, not on `develop` |
| specified | a specification or a design exists; no code |
| absent | not specified and not built |

## The products

**Temporal** runs workflows written as ordinary code in eight languages and replays their
history to recover them. Its server is MIT licensed and stores state in Cassandra, PostgreSQL
or MySQL; Temporal Cloud sells it by the action. It has no visual builder, no connectors and
no hosted workers: the customer runs every worker
([what Temporal is not](https://docs.temporal.io/evaluate/understanding-temporal)). In 2026 it
shipped worker versioning, priority and fairness, activities without a workflow, and a Rust
SDK, and raised 550 million dollars at a valuation of 12.55 billion
([announcement](https://temporal.io/blog/temporal-raises-usd550m-series-e-at-usd12-55b-valuation-ai)).

**Windmill** runs scripts in more than twenty languages on its own workers, composes them
into flows in a browser, and builds internal apps on top. Everything is in one PostgreSQL
database. It is an at-least-once engine by its own description
([comparison with its peers](https://www.windmill.dev/docs/compared_to/peers.md)). Its
community edition is AGPLv3 and is capped at 3 workspaces and 50 users; the broker triggers,
concurrency limits, autoscaling, OpenTelemetry, SAML and audit export are in the paid edition
([pricing](https://www.windmill.dev/pricing)).

**DBOS** runs durable functions from application code. The [DBOS comparison](#dbos-workflows)
covers the transaction and recovery cases to prove in Sagat.

**Sagat** is one Rust server with PostgreSQL as the only authority, six SDKs held to one
conformance suite, a declarative workflow document, sagas as a primitive, scripts in a
sandbox, and a tenant boundary enforced in every table. It is MIT licensed with no paid
edition. The last release is 0.2.0, of 2026-10-26.

## Where Sagat is ahead today

These are built and tested on `develop`, and neither competitor has them in this form.

1.  **Sagas are a primitive, not a pattern.** A saga node compensates in reverse order with
    its own retry budget, reconciles an effect whose outcome is unknown, and stops for an
    operator when a compensation fails. Temporal documents sagas as a pattern with helper
    classes in two SDKs
    ([saga pattern](https://docs.temporal.io/design-patterns/saga-pattern)); Windmill's error
    handler runs one failure step and rolls nothing back
    ([error handler](https://www.windmill.dev/docs/flows/flow_error_handler.md)).
2.  **No history limit to design around.** A run's state is rows in PostgreSQL, not a history
    that is replayed. Temporal ends an execution at 51,200 events or 50 MB
    ([limits](https://docs.temporal.io/workflow-execution/event)), which is why its users
    learn continue-as-new early. Sagat limits the bytes of run data, the instances of a tree
    and its depth.
3.  **A tenant boundary that was built in.** Tenants, workspaces and namespaces, seven roles,
    quotas on about forty resources, classification of each payload field, and an audit log.
    Self-hosted Temporal ships an authorizer that allows everything and no audit log
    ([security](https://docs.temporal.io/self-hosted-guide/security)). Windmill runs jobs with
    isolation off by default and published two cross-workspace remote code execution
    advisories in 2026
    ([isolation](https://www.windmill.dev/docs/advanced/security_isolation.md),
    [advisory](https://github.com/windmill-labs/windmill/security/advisories/GHSA-2jfj-x8j7-7mfh)).
4.  **Both halves in one product.** Durable primitives (signals, declared queries and
    updates, child workflows, timers of up to 366 days, schedules with catch-up) and the
    integration surface (webhooks with HMAC, OIDC or mutual TLS, Kafka, NATS and SQS with dead
    letters, scripts in five languages, a visual editor). Temporal has the first half only;
    Windmill has the second and says to pick Temporal when durable workflows are part of the
    product's own code.
5.  **Open without a paywall.** Kafka, NATS and SQS triggers, concurrency quotas,
    OpenTelemetry, Prometheus metrics and the audit log are in the one MIT edition. In
    Windmill each of those is in the paid edition.
6.  **One conformance suite for six SDKs.** 78 scenarios run against TypeScript, Go, Python,
    C#, Java and Rust, so no SDK drifts from the server's semantics.

Being ahead on these does not offset what follows. A team that evaluates Sagat against
Temporal meets the gaps of the next section in its first week.

## Capability by capability

### Durable execution

| Capability | Temporal | Windmill | Sagat today |
|---|---|---|---|
| Workflows written as code, recovered by replay | Yes, in eight SDKs ([definition](https://docs.temporal.io/workflow-definition)) | Version 2 since March 2026; determinism is not enforced, and a running workflow cannot continue on a new version ([workflows as code](https://www.windmill.dev/docs/core_concepts/workflows_as_code.md)) | in a branch: a TypeScript runtime and replayer in pull request 290; no server side, no other SDK (feature 044) |
| Declarative workflow graph | No | Yes, OpenFlow ([OpenFlow](https://www.windmill.dev/docs/openflow.md)) | built: sixteen kinds of node; nesting inside a collection is specified only (feature 039) |
| Retries | Initial interval, coefficient, maximum, non-retryable error types ([retry policies](https://docs.temporal.io/encyclopedia/retry-policies)) | Constant or exponential, no jitter | partly: attempts, fixed or exponential, jitter; no list of non-retryable codes (feature 045) |
| Activity timeouts | Schedule-to-start, start-to-close, schedule-to-close, heartbeat ([timeouts](https://docs.temporal.io/encyclopedia/detecting-activity-failures)) | A step timeout and a flow timeout | partly: a timeout for each attempt and a lease renewed by heartbeat; the other three are specified (feature 045) |
| Heartbeat details and completion by token | Yes | No | absent |
| Durable timers | Yes, up to 100 years in the cloud | Yes | built: up to 366 days |
| Signals | Yes; buffered when the workflow is not waiting; signal-with-start is atomic ([messages](https://docs.temporal.io/sending-messages)) | No signals; a suspended flow is resumed with a payload | partly: signal and signal-with-start built; a signal to a run that is not waiting is refused (feature 054 specified) |
| Queries and updates | Handlers in workflow code; update-with-start | No | built, as declared expressions over declared run state, not handler code |
| Child workflows, continue-as-new | Yes | Sub-flows; no continue-as-new | built |
| Sagas and compensation | A pattern | No | built |
| Cancel, terminate, pause, reset | Cancel, terminate, reset; pause is pre-release | Cancel; restart from a step in the paid edition | partly: pause, resume, cancel, retry a step, resolve a step, rerun, reset of an ended run; no terminate; reset of an open run is off by default |
| Idempotent starts and business identifiers | Workflow id with reuse and conflict policies | No idempotency key documented | built |
| Activities without a workflow | Yes, since September 2026 ([standalone activities](https://docs.temporal.io/standalone-activity)) | Every script is one | specified (feature 022) |

### Scheduling, flow control and visibility

| Capability | Temporal | Windmill | Sagat today |
|---|---|---|---|
| Schedules | Overlap policies, backfill, jitter, catch-up window ([schedules](https://docs.temporal.io/schedule)) | Cron; a late occurrence is skipped ([scheduling](https://www.windmill.dev/docs/core_concepts/scheduling.md)) | built, on by default: calendars, cron, intervals, five overlap policies, backfill, catch-up |
| Batch operations | Yes | Limited | off by default: cancel, signal, rerun, retry, pause, resume over a selection |
| Queues, priority, fairness | Task queues; priority and fairness since May 2026 ([priority and fairness](https://docs.temporal.io/develop/task-queue-priority-fairness)) | Worker tags; priority in the paid edition | partly: routing by activity name, a quota for each activity, fairness between tenants; named queues and priority are specified (feature 019) |
| Concurrency keys and rate limits | A rate limit for a queue and for a fairness key | Paid edition | in a branch: pull request 237 (feature 022) |
| Step cache, debounce | No | Cache in the free edition; debounce in the paid one | specified (features 022 and 042) |
| Worker versioning | Deployments, pinned or auto-upgrade, ramping by percentage ([worker versioning](https://docs.temporal.io/production-deployment/worker-deployments/worker-versioning)) | Scripts are pinned by hash | specified (feature 019); a run pins its workflow version, and workers can be drained |
| Search and listing of runs | Search attributes and a query language ([list filter](https://docs.temporal.io/list-filter)) | Filters in the interface | partly: a list filtered by workflow, origin, status, business identifier and schedule; search attributes are specified (feature 020) |
| Retention and archival | Retention by namespace; archival is experimental | 30 days at most in the free edition | absent in code: runs are never deleted; specified (features 020 and 049) |
| Step logs | No; logs are the worker's | Yes, with streaming | partly: ingest, storage, quotas and retention built; the read operations, the SDK capture and the Studio screen are in branches (feature 041) |

### Integration surface

| Capability | Temporal | Windmill | Sagat today |
|---|---|---|---|
| Triggers | None; the client starts workflows | Webhooks, HTTP routes, WebSocket, PostgreSQL change capture, e-mail in the free edition; Kafka, NATS, SQS in the paid one | partly: webhooks, Kafka, NATS, SQS, cron, with dead letters and redelivery; no HTTP routes, change capture, MQTT, WebSocket or e-mail |
| Scripts run by the platform | No | More than twenty languages, with package imports ([languages](https://www.windmill.dev/docs/script_editor.md)) | partly: TypeScript, Python, C#, Go and Java in a container for each run; no third-party packages (feature 046) and no warm workers |
| Resources, variables, OAuth, a hub | No | Typed resources, OAuth with refresh, more than 200 resource types | partly: sealed secrets, OpenBao, typed database connections; resources, OAuth and a hub are specified (features 021 and 047) |
| Database steps, data pipelines | No | SQL in many engines; DuckDB and pipelines (alpha) | partly: a PostgreSQL step; Iceberg writes off by default and unfinished; pipelines specified (feature 024) |
| AI agents and MCP | Integrations with agent frameworks since October 2026 ([integrations](https://temporal.io/blog/ai-framework-integrations)) | Agent steps and an MCP server | specified (feature 025) |
| Calls between namespaces | Nexus ([Nexus](https://docs.temporal.io/nexus)) | No | specified (feature 030) |
| Approvals by a person | A signal, by recipe | Approval pages; forms in the paid edition | partly: an approval node and operations; no inbox or forms in the Studio (features 026 and 050) |
| Internal apps | No | Low-code and full-code apps | specified (feature 027) |

### SDKs and developer experience

| Capability | Temporal | Windmill | Sagat today |
|---|---|---|---|
| SDKs | Go, Java, Python, TypeScript, .NET, Ruby, PHP, Rust | Clients for TypeScript, Python, Rust; code runs as scripts | built: six SDKs with a client, a worker host and builders of the workflow document |
| Local testing | Time-skipping test server and a replayer ([testing](https://docs.temporal.io/develop/java/testing-suite)) | Step mocking, tests on deploy | partly: `sagat worker dev --mocks`, `script test`, `doctor`; no time-skipping server (feature 028) |
| Visual editor | No | Yes | partly: the Studio draws ten kinds of node; it does not draw switch, the loops, the newer approval or continue-as-new (feature 050) |
| Git and promotion | The customer's own pipeline | Sync both ways; free up to 2 users | partly: validate, diff, publish, promote and roll back from git; sync from the platform back to git is specified |
| Public documentation site | Yes | Yes | absent: the documentation is the `docs/` folder of the repository |

### Security and tenancy

| Capability | Temporal | Windmill | Sagat today |
|---|---|---|---|
| Tenants and roles | Namespaces; roles in the cloud only | Workspaces, folders, groups; custom roles in the paid edition | partly: tenants, workspaces, namespaces, seven roles; custom roles and folders specified (feature 029) |
| Sign-in | SAML and SCIM in the cloud | OIDC free up to 10 users; SAML and SCIM paid | partly: one external OIDC issuer and mutual TLS for workers; no SAML, SCIM or API keys (feature 013) |
| Audit | Control plane only, in the cloud | Paid for export | built |
| Encryption on the client | Payload codec ([data conversion](https://docs.temporal.io/dataconversion)) | No | specified (feature 031) |
| Isolation of user code | The customer's worker | Off by default | built: no network interface, mediated egress, declared secrets only |

### Operations

| Capability | Temporal | Windmill | Sagat today |
|---|---|---|---|
| Deployment | Four services; shard count fixed at setup ([server](https://docs.temporal.io/temporal-service/temporal-server)) | One binary and PostgreSQL | partly: Compose and a Helm chart with autoscaling of the engine; six processes, no single binary |
| Availability | Replication is experimental self-hosted; multi-region in the cloud | Replicas; running jobs are lost at failover | partly: stateless replicas over 64 fenced shards and a recovery drill; a reference topology and rolling upgrades are specified (features 048 and 053) |
| Observability | Prometheus; tracing through interceptors | Paid edition | built: traces, metrics, 40 alert rules |
| Managed service | Temporal Cloud, 50 dollars for a million actions ([pricing](https://docs.temporal.io/cloud/pricing)) | Windmill Cloud | absent |
| Published throughput | None current; a 2023 post reached 1,350 state transitions a second on a tuned 4-core MySQL ([post](https://temporal.io/blog/scaling-temporal-the-basics)) | Its own comparison: about 50 ms added for each job ([benchmarks](https://www.windmill.dev/docs/misc/benchmarks/competitors.md)) | measured on one machine: 1,026 transitions a second with one API replica and 16 workers (2026-11-12); a comparison against either competitor has never been run (feature 051) |
| Licence | MIT | AGPLv3 with a proprietary paid edition | MIT |

## Where Sagat is behind

In the order a team evaluating it would notice:

1.  **Workflows as code.** It is the reason people choose Temporal. Sagat has one TypeScript
    runtime in a draft pull request and nothing on the server.
2.  **The activity contract.** Three of the four timeouts, heartbeat details, completion by
    token, non-retryable error codes and terminate are missing; an early signal is refused.
    Each is small, and together they are what "it behaves like Temporal" means to an engineer.
3.  **No proof of speed.** The best measurement is 1,026 transitions a second on a laptop,
    lower than the 1,513 measured in October. Nothing has been measured against Temporal or
    Windmill on the same hardware.
4.  **Runs are never deleted.** There is no retention, no archival and no partitioning of
    the journal, and listing has five filters. This blocks production use at any volume.
5.  **Worker versioning, named queues, priority, rate limits.** Specified or in a branch.
6.  **Scripts cannot import a package**, and there are no warm workers, resources, OAuth or
    a hub. This is Windmill's whole first hour.
7.  **The Studio trails the engine.** It cannot draw several of the node kinds the engine
    runs, and has no approvals inbox, no forms and no audit page.
8.  **Enterprise sign-in.** No SAML, SCIM, API keys or custom roles.
9.  **Operations at scale.** No reference topology for a highly available PostgreSQL, no
    rolling upgrade, no second region.
10. **No public documentation site, and no managed service.**

## Measuring the performance target

The [engineering target](roadmap.md#performance-target) is unverified.
Compare Sagat separately with Temporal, Windmill and DBOS for each equivalent workload.
Start with the chain of three activities and the parallel fan-out in
[design 051](../specs/051-competitive-benchmark/design.md).

The following method is proposed for the comparison. Use the same hardware limits,
input data, history, latency bounds, security controls, transaction boundaries and durability settings.
Count a completed workflow with the expected outcome once, including the cost of retries.

| Measure | Proposed comparison for each workload and competitor |
|---|---|
| Sustained throughput | Aim for at least 2× the competitor's maximum sustainable rate of equivalent workflows per second. |
| CPU per operation | At a common rate both products sustain, aim for at least 50% fewer CPU-seconds per completed workflow. |
| Memory per operation | At that same rate, integrate memory usage over time and divide by completed workflows. Aim for at least 50% fewer GiB-seconds per workflow. |

Include workers, services and the database. Report CPU and memory separately.
Also report peak memory, database log bytes, tail latency, failures and crash recovery.
Publish the configurations, raw results and reproduction command, including runs where Sagat misses the target.

Design 051 measures peak memory. Measuring GiB-seconds requires samples throughout the run.
The proposed method and the DBOS workload adapter still need design work.
Leave results open where the operations differ or measurements are missing.

## Checking managed features on a self-hosted installation

For each managed feature, record the provider’s documented behaviour, the infrastructure
the operator must supply and the result of the equivalent test on Sagat.
These examples describe evidence still needed for the comparison.

| Capability | Evidence from a self-hosted installation |
|---|---|
| Identity and access | Revoke group membership and verify that the affected user loses access without affecting another tenant. |
| Audit export | Export authorised events to an operator-controlled destination and verify that protected values stay hidden. |
| Regional recovery | Interrupt the primary region, verify that only one writer can commit and measure recovery time and lost work. |

## DBOS workflows

The [DBOS library](https://docs.dbos.dev/architecture) runs in the application.
Sagat clients currently submit work to a service.
The [Embedded mode](roadmap.md#execution-modes) calls for execution inside the application.
A client that only submits a remote run leaves that comparison open.

| Capability | What Sagat must demonstrate |
|---|---|
| [Embedded execution](roadmap.md#embedded-layouts) | Demonstrate recovery with the application, SDK and PostgreSQL alone. Repeat with a local sidecar and interrupt it independently. |
| [Transactional enqueue](https://docs.dbos.dev/python/tutorials/queue-tutorial) | Roll back the business change and the queued work together. Recover the committed work after a crash. |
| [Database transactions](https://docs.dbos.dev/golang/tutorials/transaction-tutorial) | Recover a committed business write and its result without repeating the mutation. The current database runner sends an uncertain write to manual review. |
| [Messages, events and streams](https://docs.dbos.dev/golang/tutorials/workflow-communication) | Reconnect a reader and resume at its saved position. |
| [Forking](https://docs.dbos.dev/rust/tutorials/workflow-management) | Start a separate execution at a chosen step and preserve the history of its source. |

A transactional database guarantee applies only within the transaction that records the
effect. External effects still require idempotency or reconciliation.

## What it takes to compete

This order guides intermediate deliveries. All three comparisons count towards 1.0.0.

| Order | Deliver | Features | Why now |
|---|---|---|---|
| 1 | The activity contract: the three timeouts, heartbeat details, completion by token, non-retryable codes, terminate, buffered signals | 045, 054, part of 014 | Small, self-contained, and the first thing a Temporal user tests |
| 2 | A published benchmark against Temporal and Windmill on the same hardware, and the hot-path work it shows is needed | 051, 052, 038 | Without a number there is no claim; with a bad number the next choice is clear |
| 3 | Retention, archival and partitioning of the journal; search attributes and a list filter | 020, 049 | Production use is not possible while runs are never deleted |
| 4 | Workflows as code on the server and in TypeScript, with a replay test and a way to change code under running workflows; then Python and Go | 044 | The largest absence; it needs the contract of item 1 to be stable first |
| 5 | Worker versioning, named queues, priority, concurrency keys and rate limits | 019, 022 | What a team needs before its second deploy |
| 6 | Scripts with packages and warm workers; resources, OAuth and the hub; HTTP-route and change-capture triggers | 046, 021, 047 | Windmill's first hour |
| 7 | The Studio draws everything the engine runs; approvals inbox and forms | 050, 026 | The visual half of the claim |
| 8 | SAML, SCIM, API keys, custom roles; a reference topology for availability and rolling upgrades | 013, 029, 048, 053 | What a security review and an operations review ask for |
| 9 | A documentation site, a Rust quickstart, and one migration guide from each competitor | none yet | Nobody adopts what they cannot read |
| Before 1.0 | AI agents and MCP, pipelines, internal apps, calls between namespaces, client encryption and a second region | 025, 024, 027, 030, 031, 032 | Check each against the release scope |
| Before 1.0 | Embedded workflows, transactional enqueue, database recovery, streams and forks | Mapping pending | Prove the DBOS use cases under failure |

## How this page is kept

This page is rewritten when a row changes: a feature reaches `develop`, or a competitor
ships something that moves a cell. The assessment of 2026-11-11 that preceded it is kept as
[a verification note](../verification/2026-11-11-parity-with-temporal-and-windmill.md).

## History

| Date | Change |
|---|---|
| 2026-12-23 | Compare both Embedded layouts against the same durable outcome. |
| 2026-12-23 | Distinguish Embedded execution from remote submission through an SDK. |
| 2026-12-23 | Propose separate throughput, CPU and memory comparisons for each workload. |
| 2026-12-23 | Describe how to verify managed capabilities on a self-hosted installation. |
| 2026-12-23 | Include DBOS and link the open comparisons to the 1.0.0 criteria. |
| 2026-12-11 | Written from the vendors' documentation and from the code on `develop`. |
