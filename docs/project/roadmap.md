---
title: "Roadmap"
type: plan
area: project
date: 2026-12-12
summary: "What is released, what blocks the next release, the versions up to 1.0, how versions are numbered and cut, and what waits on the owner."
---

# Roadmap

Release 1.0.0 requires full functional parity with Temporal, Windmill and DBOS.
The [0.x releases](#the-versions) deliver working parts along the way.
The [comparison](comparison.md) identifies gaps. The [feature index](../specs/README.md)
tracks the work. The [delivery program](../../tasks/plan.md) groups the comparison
into packages. Its [work list](../../tasks/todo.md) links each package to the
behaviour to demonstrate on a self-hosted candidate.

## Implementation priorities

Under the [review delegation](owner-decisions.md#2026-12-25--expert-review-and-budget-enforcement),
prioritise work by the consequences of failure. Keep the release checks below.
The following are acceptance targets. Recheck them on the integration commit.

| Order | Work | Evidence needed |
|---|---|---|
| 1 | Prevent data loss and prove recovery | Edit only a schedule's time and verify the next run retains its input. Crash after a commit, resend the request and verify one transition. Recover ready work after a broker outage and bound the pending outbox without a broker. |
| 2 | Close gaps in durable execution | Exercise early signals, activity deadlines, stale worker results and replay after a worker upgrade. Test application writes and enqueue together under rollback and restart. Reconcile uncertain external effects. |
| 3 | Prove the six SDKs and Studio work together | Start one run in Python, use Go and Java activities, signal from C#, observe in TypeScript and compensate in Rust. Test a published script and an approval from the browser with access revoked. |
| 4 | Measure Rust performance before tuning or automating capacity | Hold arrival rate and total database connections constant. Measure time waiting for locks, database work, bytes per task, queue delay and recovery. Compare equivalent workloads with all three products under the [performance target](#performance-target). |
| 5 | Introduce automation in stages | Verify reactive scaling first. Compare forecasts with observed demand. Reconcile costs and alerts before enabling any optional financial controls. |

The [schedule editor](../../frontend/apps/studio/src/features/schedules/ScheduleFormPage.tsx)
can send an empty input when only the interval changes. The API withholds the old
input and requires an input on replacement. Until the [contract](../../contracts/openapi.yaml)
can preserve it on the server, require explicit confirmation before replacing it.
Test the next scheduled run without displaying its original input in Studio.

## What is released

| Version | Date | What it holds |
|---|---|---|
| [0.1.0](../releases/0.1.0.md) | 2026-10-13 | The foundation, the durable engine, sagas, events and triggers, inline scripts, five SDKs, the Studio, observability, security and tenancy, scale, promotion from git, the command line |
| [0.2.0](../releases/0.2.0.md) | 2026-10-26 | PostgreSQL connections and OpenBao, classification of each payload field, bounded increments of the workflow primitives |
| 0.2.1 | not published | The advisory fixes of the 0.2 line, merged into `main` by pull request #247 on 2026-11-20. It has no tag, no release and no notes, and every file on `main` still says 0.2.0, so a tag now would fail the release workflow's checks. |

What has merged into `develop` since 0.2.0 is in [the unreleased notes](../releases/unreleased.md).
Numbers 0.3.0 and 0.4.0 were used once before, by the numbering that the reset of 2026-10-13
replaced; the notes of that 0.4.0 are kept in
[earlier-numbering](../releases/earlier-numbering/0.4.0.md), outside the folder the release
workflow publishes from.

## Where the work stands on 2026-12-12

- `develop` is about 1,780 commits ahead of `main`, and nothing has merged into it since
  2026-11-27.
- The last run of the whole test stack on `develop` was on 2026-11-13, 1,115 commits ago.
  A merge into `develop` starts no run, so the tree as it stands has never been tested whole.
- Twenty-nine pull requests are open, sixteen of them drafts, several stacked. Work that was
  never pushed sits in the sibling worktrees `sagat-wt-041-sdk-java` (13 files),
  `sagat-wt-016-reveal-race` (5 files) and `sagat-wt-022` (one commit).
- Of the twelve features the index calls `building`, four are nearly built (014, 018, 033,
  043), one is built for its first delivery (037), one has its code built but misses its
  measurement (038: 1,026 transitions per second against a target of 1,513), and six are
  stalled (006, 016, 035, 039, 041, 042). Feature 039 has no code at all.
- Of the features the index calls `approved`, three are partly built in draft pull requests
  (022 in #237, #251 and #287; 044 in a stack of five; 045 and 054 share #295). Seventeen are
  very large. Thirteen have no `spec.md`, so none of them has a specification the owner
  approved under [the principles](../architecture/principles.md#how-work-is-delivered).
- Every approved specification and plan is far above the sizes of
  [the specification standard](../contributing/specification-standard.md): specifications of
  6,700 to 14,800 words, plans of 60 to 107 steps.

## What blocks the next release

A release cut from `develop` today would ship the defects below. Each is release-blocking
under the principles, or freezes something that is not final.

| What | Where | The smallest fix | Carried by |
|---|---|---|---|
| Any reader of a run receives the unsalted SHA-256 of its payloads, so a secret or a personal value can be confirmed by guessing (Gap 665) | `crates/infra-postgres/src/execution.rs:1705`, `crates/api-http/src/dto_exec.rs:642,667`, `dto_schedules.rs:229` | Merge #292, after its run against the old binary | #292, ready |
| The stored audit trail tells a tenant whether an identifier exists in another tenant | `crates/application/src/runs.rs:3196-3215` and the other uses of `CrossTenantAccessDenied` in `crates/application/src` | Merge #304 once it covers every one of them | #304, ready |
| A tenant's NATS connector checks a broker's address and then connects by name, so a second DNS answer or a server's advertised addresses can lead it to the platform's own broker, which is unauthenticated by default | `crates/infra-connectors/src/supervisor.rs:280-295`, `nats.rs:84-92`, `publish.rs:83-109`, `infra/helm/values.yaml:108` | Connect to the addresses the guard checked, as the Redis path does; ignore discovered servers; deny the platform's own addresses; refuse a chart with a broker and no credentials | NATS done by #312 (merged 2026-12-12); the chart check by #316 and the Kafka advertised brokers by #319 (Architecture decision 0157), both merged 2026-12-15 |
| A role change can miss a reveal grant (Gap 2500) | the fix exists only in `sagat-wt-016-reveal-race`, never pushed | Push, finish and review it, or have the owner accept the gap | another session |
| The server offers worker protocol 1.7, but nothing reads the step logs a worker sends with its final report, so a 1.7 worker would lose them | `crates/application/src/worker.rs:76,87`, `crates/infra-postgres/src/workers.rs:210` | Cap the offered minor at 1.6, with a compile-time check removed by the step that builds the reader | done by #310 (merged 2026-12-12) |
| Step-log capture is on by default, with no route to read, tail or delete what it stores | `crates/application/src/worker.rs:250`, `apps/execution-engine/src/settings.rs:527` | Default off; remove the cost figures from the unreleased notes | done by #310 (merged 2026-12-12) |
| Advisories in shipped code: `url` 2.5.8 (its ignore expired on 2026-12-04), `dompurify` through `monaco-editor`, `react-router` 7.18.4; `curve25519-dalek` 4.1.3 if a patch exists. Every ignore in `.cargo/audit.toml` is past its date | `cargo audit`, `npm audit` | Update each in its own pull request; re-date or delete every ignore; audit the four lock files of the Rust SDK | #311; `serde_json` 1.0.157 taken on 2026-12-23 |
| The unreleased notes contradict the code: protocol 1.6 against 1.7, behaviour of 1.8 that no build reaches, schedules said to be off, a heartbeat refusal not mentioned, migrations that hold exclusive locks on `runs` and `steps` through a full scan | `docs/releases/unreleased.md`, `sdks/SPEC.md:287,341-346`, `infra/docker/compose.yaml:156,204` | Rewrite the notes from the code | done on 2026-12-12, in #309 |
| No release-candidate run on the commit that would ship | `release/0.3.0` (#219) is 1,115 commits behind | Close #219, cut the branch again, run the whole stack | at the cut |

These stay out of the next release, because it would freeze a migration, a contract or a
protocol minor that is not final: #237 (its migrations sort below the newest on `develop`, so
an upgraded database would apply them out of order), #291 (the messages of protocol 1.10,
whose decisions are still proposed), #297 (protocol 1.8) and #295.

## The versions

Releases leave on a train every six weeks. A train carries the items it waits for, and riders
that go if their checks are green or take the next train. Unfinished work merges switched off,
with nothing mounted or offered while it is off. One protocol minor per release at most.

### 0.3.0 — ship what `develop` holds, with the holes closed

- **Contains**: 014, 018 (with #294), 016 (with #292), the fix of #304, 033, 037 (first
  delivery), 043 (after its work budget is measured on the CI machine), the code of 038 with
  no throughput claim, the Rust SDK (034), and every fix of the table above.
- **Switched off**: batch operations, reset to a point (its exposure is the owner's call),
  Redis Streams, Iceberg writes (the SDK builders marked experimental), the capacity guard of
  014, lease withdrawal, step-log capture.
- **Protocol**: 1.6. **Upgrade**: stopped, from 0.2.x.
- **Exit**: the security checklist below; the whole stack green on the release commit;
  notes rewritten from the code. About three to four weeks.

### 0.4.0 — signals, timeouts and logs behave as a Temporal user expects

- **Contains**: buffered signals (054) with the first phase of activity timeouts (045), which
  share one publication hold; terminate (needs a short specification); step logs finished at
  protocol 1.7 (041): the reader, the measurements, the read and delete routes, capture in the
  six SDKs.
- **Riders**: concurrency keys and rate limits (#237, with its migrations renumbered), the
  Studio on the Astryx design system (#267).
- **Protocol**: 1.7.

### 0.5.0 — production at volume

- **Contains**: the migration rules and schema check of rolling upgrades (053), partitioning
  of the journal (049) in the last stopped upgrade, search attributes and list filters (020),
  lease withdrawal at protocol 1.8 with the six SDK hosts (006), the SDKs on their public
  registries.
- **Protocol**: 1.8. **Upgrade**: the last stopped one.

### 0.6.0 — the activity contract finished, the speed shown

- **Contains**: protocol 1.9 (the second phase of 045), the hot path (052), a benchmark against
  Temporal and Windmill published with its environment and failures (051), retention and
  purge of the journal after their redesign (020), the documentation site, workflows as code
  on the server and in TypeScript as a preview switched off (044).
- **Protocol**: 1.9. **Upgrade**: the first rolling upgrade, from 0.5.0.

### 0.7.0 — change code safely under running workflows

- **Contains**: workflows as code in Python and Go, a test environment that skips time (the
  first part of 028), worker deployments with named queues and priority (the first part of
  019, protocol 1.10 to 1.12 in the order their contracts merge).

### 0.8.0 — Windmill's first hour

- **Contains**: script packages (046), resources and HTTP routes (the first part of 021), the
  Studio catch-up (050). **Riders**: change capture, approval forms (026).

### 0.9.0 — pass the security and operations reviews

- **Contains**: federated sign-in and API keys (013), custom roles (029), the reference
  topology for availability (048), rolling upgrades proven (053), workflows as code in C#,
  Java and Rust.

### Full functional parity for 1.0.0

The release stays open while any required capability is missing or unverified.
A planned date or the end of the 0.9 series cannot close that gap.
See [Owner decision 2026-12-23-4](owner-decisions.md#2026-12-23--full-functional-parity-for-100).

All editions count, including free, open-source, Enterprise and Cloud offerings.
Every capability must also work in a self-hosted Sagat installation.
See [Owner decision 2026-12-23-5](owner-decisions.md#2026-12-23--editions-covered-by-100).

Record the source, edition and version for each capability. For a continuously updated
service, record the date and the documented behaviour observed on that date.
Map each capability to what a user can do in Sagat, the specification and a reproducible
test on a self-hosted release candidate. Include failure and recovery where the outcome can change.
For a managed feature, document what the provider automates and how the operator obtains
the same result. A test run only on the provider’s service leaves that capability open.
A design, a prototype or a disabled preview leaves the capability open.

The comparison must cover at least these cases.

| Area | What to demonstrate |
|---|---|
| Temporal | Recover workflow code from history, deliver early signals, enforce activity timeouts and change worker versions safely. |
| Windmill | Run scripts with dependencies, build flows and apps, connect resources, handle approvals and operate data pipelines and agents. |
| DBOS | Run workflows from application code, enqueue work transactionally, recover a database write, resume a stream and fork a workflow. |
| SDKs | Configure and run workflows through TypeScript, Go, Python, C#, Java and Rust under the shared conformance suite. |

Keep the existing compatibility and operations requirements. The REST API, error codes
and command line change only by addition. A deprecation lasts at least two minor versions.
The server accepts every worker minor from the 1.0 floor. A run started on 1.0 finishes
on any 1.x. The engine refuses a code change that would replay differently.
Test rolling upgrades and rollback, publish limits, bound storage through retention
and drill backup and restore.

### Core dependencies

[Owner decision 2026-12-25-3](owner-decisions.md#2026-12-25--core-dependencies)
requires the durable Rust core to run with PostgreSQL as its only infrastructure
service in Embedded, Server and Automation. Operators may enable NATS JetStream or
Redis Streams to distribute notifications. PostgreSQL owns execution state and leases.
An integration still needs its destination. Script isolation and access controls still apply.

For each mode, start without either broker. Stop the engine after a commit and verify
that workers recover ready tasks, timers and signals. Check that pending internal
notifications stay bounded and that external deliveries survive. Compare recovery
and resource use with each broker enabled, including an outage.

The [production baseline](../architecture/principles.md#delivery-constraints) still
requires a broker. The [proposed amendment](../adr/ADR-0161-optional-internal-notifications.md)
requires owner approval. Recovery and performance in this configuration remain unverified.

#### Defaults for new installations

[Owner decision 2026-12-25-4](owner-decisions.md#2026-12-25--defaults-for-new-installations)
sets PostgreSQL alone as the default for the core in all three modes. Sagat will
automatically recommend enabling NATS JetStream or Redis Streams when load metrics
support that advice. Show the operator the measurements, observation period and
reason for the recommendation. Only the operator can enable a broker.

Verify that a fresh installation starts without provisioning a broker and that an
upgrade preserves the existing transport. Replay sustained load, a short spike and
a shortage of workers. Check that the advice distinguishes notification delays
from a lack of workers. Ignoring it must leave the configuration unchanged.
The thresholds and the benefit of each transport still need measurements.

### Execution modes

[Owner decision 2026-12-23-7](owner-decisions.md#2026-12-23--execution-modes)
includes three modes in the 1.0.0 scope. They share the Rust core, durable execution
rules and SDK contracts. A mode describes where work runs. A graph or a workflow
function describes what work to do.

| Mode | How the user runs work | What to demonstrate |
|---|---|---|
| Embedded | The application hosts durable workflow execution through its SDK. | Stop the application after a committed step. Restart it and resume from durable state. Identify every required process. |
| Server | A central service coordinates distributed workers. | Replace a worker, reject its stale result and recover the task according to its retry and reconciliation policy. |
| Automation | The platform manages scripts, integrations and apps. | Run a published script under quotas. Revoke its access to a resource and verify that the next attempt is denied and audited. |

The [technical proposal](../adr/ADR-0159-three-execution-modes-share-one-durable-core.md)
keeps workflow functions in SDK workers and third-party code in isolation.

#### Embedded layouts

[Owner decision 2026-12-23-8](owner-decisions.md#2026-12-23--embedded-layouts)
includes both layouts in Embedded. Each must work without a central Sagat service.
The application runs the workflow function through the SDK in both layouts.

| Layout | Required components | What to demonstrate |
|---|---|---|
| In-process | Application, SDK and PostgreSQL only | Start without a separate Sagat process. Stop the application after a commit and resume the workflow after restart. |
| Local sidecar | Application, SDK, a local helper process and PostgreSQL | Stop the sidecar after a commit but before its reply. Reconnect and retry the same request without committing the transition twice. |

Run both tests without a broker. Compare the durable outcomes and include the sidecar in
resource measurements. Neither layout is verified yet.
Both layouts follow the [core dependency requirements](#core-dependencies).
The design must explain how in-process execution preserves the separation between
user code and the engine.

#### SDK integration

[Owner decision 2026-12-24-1](owner-decisions.md#2026-12-24--sdk-integration-with-the-rust-core)
sets how the six SDKs reach the same Rust core. Each SDK exposes an API natural to
its language. The common contract defines what a call means.

| Execution layout | Connection to the core | What to demonstrate |
|---|---|---|
| Embedded in the application | Native bindings through a foreign function interface (FFI) | Run without a separate service. Reject an incompatible native library before starting work. |
| Embedded with a local sidecar | gRPC to the local helper | Reconnect after a lost reply and recover the committed outcome. |
| Server | gRPC to the distributed execution service | Preserve worker compatibility and reject results from expired leases. |

The [existing REST API for clients and Studio](../architecture/sdk-contract.md#wire-protocol)
remains available. The [technical proposal](../adr/ADR-0160-sdk-bindings-to-the-rust-core.md)
describes compatibility checks and the work still needed for safe native bindings.

### Adaptive worker scaling

[Owner decision 2026-12-25-5](owner-decisions.md#2026-12-25--adaptive-worker-scaling)
requires workers to adapt to load with or without Kubernetes. The Rust core must
adjust how many tasks a worker can accept at once, respecting CPU and memory limits,
tenant quotas and the PostgreSQL connection budget. When the limit drops, stop
accepting new tasks until capacity is available. Preserve leases for work in progress.

[Architecture decision 0072](../adr/ADR-0072-scaling-decisions-are-deterministic-recorded-and-published-not-applied-by-the-platform.md)
keeps replica counts and hard resource limits under the deployment environment's
control. The [Helm chart](../../infra/helm/templates/worker-pools.yaml) already
supports KEDA scaling on queue depth and age. The local adjustment must also work
on a single host without a cluster or an external autoscaler.

[Elastic scaling](../specs/036-elastic-scaling/spec.md) places live concurrency
changes in User story 036-08, after the first delivery. The worker design still
needs to show how all six SDKs observe the same limits and preserve heartbeats.
[Policy management](#scaling-policies-in-the-sdks) requires operator credentials.

Before closing this work, repeat the same workload on a single host and on Kubernetes.

- Raise load, then constrain CPU and memory separately. Compare throughput, queue
  delay and peak resource use against fixed concurrency at the same resource limits.
- Remove telemetry and verify that the worker holds its last safe capacity. Restore
  telemetry and check that local adjustments and replica changes do not compete.
- Lower concurrency during a long task. Verify that its lease stays valid, that new
  claims respect the limit and that the operator can inspect and freeze the policy.

#### Scaling policies in the SDKs

[Owner decision 2026-12-25-6](owner-decisions.md#2026-12-25--scaling-policies-in-the-sdks)
includes scaling policy management in TypeScript, Go, Python, C#, Java and Rust
before 1.0.0. Keep REST and the operator command line in the first delivery.
The SDKs will use the same versioned [operator contract](../specs/036-elastic-scaling/contracts/operator-scaling.openapi.yaml).

| Operator permission | What each SDK must support |
|---|---|
| `scaling:read` | Inspect policies and versions, monitor signals, decisions and desired capacity, read the audit trail and simulate a policy without applying it. |
| `scaling:manage` | Create, replace and delete policies managed through the API and restore a policy version. |
| `scaling:override` | Create and revoke temporary overrides, including a freeze. |

Use the [separate operator endpoint](../adr/ADR-0074-platform-operators-act-through-their-own-listener-and-outside-data-comes-from-allowlisted-sources.md).
A workflow or tenant credential grants no platform access. Keep deployment ceilings
in configuration. The server evaluates simulations and enforces permissions.

Run shared conformance scenarios in all six languages with the same inputs and
expected results. Check that a simulation leaves capacity and policy history unchanged.
Compare the returned decision with REST. Check that editing a file-owned policy
returns `OWNED_BY_CONFIG`, a read-only operator cannot write and a tenant token
cannot access the operator endpoint. Verify audit records for changes and refusals
without exposing credentials. These checks are pending.

#### Scaling metrics

[Owner decision 2026-12-25-7](owner-decisions.md#2026-12-25--scaling-metrics)
includes three sources of scaling data before 1.0.0.

| Source | How the platform obtains a measurement |
|---|---|
| Internal | Sagat measures its own work, such as queue depth and the age of ready tasks. |
| External | Sagat reads an approved source configured by an operator, such as a monitoring service or a broker queue. |
| Custom | An authorised publisher uses any of the six SDKs to submit a sample for a declared signal, such as the number of orders awaiting processing. |

The [operator contract](../specs/036-elastic-scaling/contracts/operator-scaling.openapi.yaml)
requires `scaling:publish` to submit samples. This permission grants no authority
to edit policies. The server checks the value, size, rate and lifetime of each
submission. Only a policy using a fresh signal can act on it. A missing or expired
measurement must never count as zero load.

Under [Requirement 036-024](../specs/036-elastic-scaling/spec.md), operators publish
first. Tenant publication needs a separate permission and quota. A tenant's signal
can affect capacity only after an operator admits it to a policy and caps its influence.

Success criterion 036-023 requires the same tests for all six SDKs. Verify acceptance,
typed refusals, expiry and audit records for successful and rejected submissions.
These tests are pending.

#### Scaling in Studio

[Owner decision 2026-12-25-8](owner-decisions.md#2026-12-25--scaling-in-studio)
adds visual scaling management to Studio before 1.0.0. Operators must be able to
answer four questions without leaving Studio.

| Question | What Studio must show or allow |
|---|---|
| What is happening now? | Real-time dashboards with signal values, freshness and the source of capacity figures. Mark missing data and stale readings. |
| Why did capacity change? | Decision history with the policy version, inputs, limits, outcome and reason. Distinguish recommendations, desired capacity and observed capacity. |
| What would this policy do? | Create, edit, restore and remove policies. Simulate with current or supplied samples without changing live capacity. |
| How can I intervene? | Apply and revoke temporary overrides, freeze a policy or pause automatic scaling. Show the reason, actor and outcome in the audit trail. |

Use a separate operator session. A tenant login grants no administrative access.
[Requirement 036-069](../specs/036-elastic-scaling/spec.md) keeps validation,
authorisation and evaluation on the server. Success criterion 036-024 requires
browser tests, including rejected changes and recovery from lost updates.
This work remains open.

#### Predictive scaling

[Owner decision 2026-12-25-9](owner-decisions.md#2026-12-25--predictive-scaling)
adds optional forecasting before 1.0.0. The Rust core can use recurring patterns
and seasonal peaks to prepare capacity ahead of demand. Existing policies remain
reactive. An operator must explicitly enable automatic use of forecasts. Policy
limits, freezes and the global switch still apply.

| Available evidence | Expected behaviour |
|---|---|
| Current measurements and a reliable forecast | Show the forecast horizon, confidence and expected demand. Apply the policy mode and limits. |
| Current measurements but insufficient history, low confidence or a failed forecast | Follow the reactive policy and explain why the forecast was ignored. |
| No usable current measurements | Hold capacity and report the missing data even if a forecast exists. |

[Requirement 036-070](../specs/036-elastic-scaling/spec.md) bounds forecasting work.
For Success criterion 036-025, compare the hybrid and reactive policies on the same
workloads. Report queue delay, idle capacity and the CPU, memory and storage used
by forecasting. The model, thresholds and performance results remain open.

#### Cost management

[Owner decision 2026-12-25-10](owner-decisions.md#2026-12-25--cost-management)
adds cost management before 1.0.0. Operators can configure unit prices for self-hosted
infrastructure without a cloud account. Keep the existing `costCeiling` replica limit
separate from monetary budgets.

- Set a budget by tenant, workflow or worker pool with an amount, currency and period.
- Show measured usage, estimated cost to date and the forecast for the end of the period.
  Explain how shared capacity was allocated and flag missing prices.
- Alert on configured thresholds and recommend savings with their expected effect on
  throughput or queue delay. Automatic optimisation requires explicit operator opt-in.

For example, an hour of work valued at BRL 12 can appear in a tenant report, a
workflow report and a pool report. The deployment total for that hour is still BRL 12.

[Requirement 036-071](../specs/036-elastic-scaling/spec.md) protects work in progress
and tenant boundaries. Success criterion 036-026 requires reconciliation of shared
usage and tests of alerts, forecasts and optional automatic actions. Evidence is pending.

#### Budget enforcement

[Delegated decision 2026-12-25-12](owner-decisions.md#2026-12-25--expert-review-and-budget-enforcement)
keeps the default useful without risking an outage. A budget is a control on future
work. Accepted runs and delayed usage reports can take spending beyond the budget.

| Condition | Behaviour |
|---|---|
| Default | Alert and recommend. Start with configurable alerts at 80% and 100% of the period budget. Show projected overruns separately. |
| Forecast alone, incomplete usage or missing prices | Explain the uncertainty. Apply no financial restriction. |
| Tenant or workflow budget reached | Only with explicit operator policy, limit, defer or refuse new independent starts for that scope. Preserve running work and its recovery. |
| Shared pool budget reached | Reduce only verified idle capacity above reservations and availability floors. One tenant cannot throttle another. |
| Critical exception | Require operator authorisation, a reason, scope, expiry and revocation. Retain safety limits and audit the outcome. |

[Requirement 036-072](../specs/036-elastic-scaling/spec.md) covers these controls.
Success criterion 036-027 requires a shared-pool recovery test and a common SDK
contract. Neither the controls nor their performance have been verified.

### Hybrid authoring

[Owner decision 2026-12-24-2](owner-decisions.md#2026-12-24--hybrid-workflow-authoring)
includes hybrid authoring in 1.0.0. An author can combine a graph edited in Studio,
a JSON or YAML definition, procedural workflow code and isolated inline scripts in
one workflow. The [authoring model](../architecture/workflow-ir-and-sdk-modes.md#hybrid-authoring)
describes which parts Studio can edit and how the engine links their histories.

The following evidence is still required.

- Run the planned `code-graph-mixed` scenario in the six SDKs. It covers a code parent,
  a graph child and a code grandchild under
  [Requirement 044-018](../specs/044-workflow-as-code/design.md#9-children-continue-as-new-and-mixing).
- Demonstrate one order workflow end to end. Publish the graph from YAML, open it in
  Studio and add a script that normalises the order. Have a procedural child request
  an approval when the order exceeds a limit. Show the result in the parent graph.
- Restart the SDK worker while approval is pending. Verify that replay preserves
  the pending request and the recorded script result. Check both histories and
  confirm that editing the graph preserved the version references.

#### Code and Studio synchronisation

[Owner decision 2026-12-25-1](owner-decisions.md#2026-12-25--code-and-studio-synchronisation)
requires two-way editing for compatible structures in 1.0.0. Studio will keep complex
procedural logic in dedicated code blocks. The [authoring model](../architecture/workflow-ir-and-sdk-modes.md#editing-code-and-graphs)
explains the boundary between editable nodes and preserved code.

This work needs a separate authoring specification. Define the supported constructs
for each of the six SDKs, how edits map back to source and how conflicts are resolved.
The following acceptance cases are pending.

- **Code to Studio.** Change a supported approval condition in source. Reopen the graph
  and verify the condition and both outgoing routes.
- **Studio to code.** Edit the condition visually, export the source and reopen it.
  Verify the intended change in the source and the same routing for inputs on both sides of the threshold.
- **Preservation.** Place a complex function between editable steps. Change an adjacent
  step in Studio. Verify that the function, its reference and its connections survive
  the round trip. A stale edit or an unsupported conversion must leave the original intact.

### Versioning and GitOps

[Owner decision 2026-12-25-2](owner-decisions.md#2026-12-25--versioning-and-gitops)
keeps Git optional for 1.0.0. Teams can work entirely in Sagat. Drafts are editable
and published versions are immutable. PostgreSQL remains authoritative for execution
state. A Git merge, promotion or rollback never switches an existing run to another version.

[Feature 011](../specs/011-gitops-versioning/spec.md) covers the manifest and the
[CLI commands](../runbooks/gitops.md#the-command-line) for comparing, publishing,
promoting and rolling back versions. The planned
[repository synchronisation](../specs/028-developer-tooling/spec.md) covers workflow
documents first. It is separate from [editing code in Studio](#code-and-studio-synchronisation).

| Path | Expected behaviour under User story 028-05 |
|---|---|
| Sagat to Git | A namespace can connect to GitHub or GitLab. Activating a version records an export in the same transaction. By default, the exporter updates a branch per workflow and keeps at most one pull request open. |
| Git to Sagat | A change on the tracked branch imports a draft with its source commit. Import never publishes. A configured policy can also request publication if the provider confirms required reviews. |
| Concurrent edits | Under Requirement 028-035, show the last synchronised document, current draft and repository revision. A person chooses `TAKE_REPOSITORY` or `KEEP_DRAFT`. The synchroniser never merges conflicting documents automatically. |

Before closing this work, demonstrate the following cases.

- Publish and roll back without a repository. Resume a suspended run on its original
  version and verify that a new run uses the selected version.
- Interrupt the Git provider during activation. Verify that publication succeeds,
  then restore the provider and check that retrying creates no duplicate pull request.
- Edit both sides, miss the webhook and let reconciliation detect the conflict.
  Verify that the draft survives and that a newer commit invalidates the old resolution.
  Check the audit trail and confirm that no secret values leave the namespace in an export.

### Work to map before 1.0.0

Include every capability needed for parity in the 0.x plan, even when it has no
assigned release. The following groups need a capability-by-capability check.

- Internal apps (027), pipelines (024), agents and MCP (025), elastic scaling (036),
  trigger operators (042), Iceberg beyond append (035), additional script languages
  (023) and User story 037-04.
- Client-side encryption (031), a second region (032), calls between namespaces (030),
  nested collections (039), security events (040) and key management (015).
- Developer tooling (028), the integration hub (047), step policies (022) and the
  remaining connectors and channels (021 and 026).
- The [DBOS comparison](comparison.md#dbos-workflows). Identify the specifications
  needed for each gap before assigning it to a release.

The owner still decides the reference versions, comparison dates, treatment of later
upstream changes and any proposed scope exception. A gap stays open until resolved.
The [principles](../architecture/principles.md) still govern specification approval,
isolation and transaction boundaries.

### Very large features are built in slices

Each slice has a short specification, within the sizes of the standard, that the owner
approves. The slice is what a train carries; the feature is closed when its last slice ships.

## Performance target

Aim for at least 2× the sustained throughput and 50% lower resource use per equivalent
operation against each of Temporal, Windmill and DBOS.
[Owner decision 2026-12-23-6](owner-decisions.md#2026-12-23--throughput-and-resource-use)
sets an engineering goal. The [functional requirements for 1.0.0](#full-functional-parity-for-100)
remain unchanged.

The [benchmark design](../specs/051-competitive-benchmark/design.md) covers Sagat,
Temporal and Windmill. Extending the comparison to DBOS and defining how to measure
resource savings remain open. See the [proposed measurements](comparison.md#measuring-the-performance-target).

## How versions are numbered and cut

Proposed by the release engineer and adopted with the plan (Owner decision 2026-12-12-1). The
repairs that need the owner's own hands are marked so in "What waits on the owner".

- **One number for every artifact**: the server, the chart, the six SDKs, the Studio, the
  OpenAPI and AsyncAPI documents. One tag `vX.Y.Z` and the Go module tag `sdks/go/vX.Y.Z`.
  The release branch raises the version from the last released number on `develop`.
  Run `bash scripts/release-version.sh --release` before cutting a tag. This checks
  the distribution manifests, including the chart, both API documents and the lake
  runner. The development check reports the Rust SDK and AsyncAPI at 0.3.0 while
  the workspace is at 0.2.0. The release check rejects those differences.
- **The protocol minor is its own counter**, taken when its contract merges. A reservation is
  not a promise, and a minor is never reused once a tagged build has spoken it. Every release
  states the minor the server serves and the minor each SDK offers.
- **Compatibility**: CI tests the SDKs of release N and of release N-1 against the server of
  release N. The N-1 test is new.
- **Support**: before 1.0, the latest minor gets fixes and the one before it security fixes for
  at least 90 days. From 1.0, N and N-1 get fixes.
- **Cutting a release under Gitflow**: cut `release/X.Y.0` from `develop`; raise every version;
  write the notes from the code; run the whole stack on that commit, mutation testing included;
  open the pull request into `main`; the owner merges and tags; merge `main` back into
  `develop`; move the upgrade test's baseline to the new tag.

### Repairs before the first train

1. Publish 0.2.1 from a new `hotfix/0.2.1`: a commit that raises the versions and adds the
   notes, then the tag on its merge commit. Or record that 0.2.1 is not published.
2. Close #219 and keep its candidate as `archive/release-0.3.0-rc-a4f6e9db`.
3. Fix the repository's branch ruleset: its rules (no deletion, no force push) apply to the
   malformed pattern `refs/heads/"main","release/**/*"`, which names no branch, so `main`, the
   release branches and the tags have no protection. Point Dependabot at `develop` instead of `main`.
4. Run the whole stack on `develop` every night, which revises Owner decision 2026-11-05-1.

### Checks to add

- **Migration order**: each new migration sorts above the newest at the last tag and at the
  merge base; no two share a version; each has its down migration; `migrate` refuses a pending
  version below the newest applied one. Done: `scripts/check-migration-order.py` (#315, on every
  pull request) checks the first three, and `migrate` refuses, under the migration lock, a pending
  version below the newest applied one (#322). A hotfix merged forward is the one exception; it
  carries `-- hotfix: X.Y.Z` and must be identical to the file at tag `vX.Y.Z`.
- **Offered minor**: a compile-time check that the server offers no minor whose reader is not
  built, and a test that the minor table of `sdks/SPEC.md` matches the server's constants. Done:
  `scripts/check-offered-minor.py` (#318, on every pull request) compares the two and requires the
  compile-time assertion for every minor defined above the offered one.
- **Protocol against the last tag**: compare `contracts/worker.proto` with the one of the last
  release tag, not only with a baseline that can be regenerated. Done:
  `scripts/check-protocol-against-release.py` (#317, `buf breaking` in the contracts job of a release).
- **Release notes**: every switch that turned on by default since the last tag is named in the
  notes; the notes of a version name that version. Done: `scripts/check-release-notes.py` (#321,
  on every pull request), which also checks that the `--help` defaults of a switch agree.
- **A mixed fleet**: an SDK of the last release against the candidate server. Done (#323): for a release,
  `scripts/test-released-sdk-compat.sh` plays every scenario the last release had with its own SDKs, and
  `scripts/check-released-scenarios.py`, on every pull request, refuses an undeclared change to those scenarios
  and their expected results. Engines of two releases on one database are Task 053-6 of design 053.
- **Down migrations with data**: every down of a migration added since the last release is run with the rows
  the older schema cannot hold. Done (#325): `downs_with_data` of `integration_platform_foundation` applies the
  43 migrations one by one and, at each, proves that the down passes on an empty database and restores the schema,
  and that it refuses, with SQLSTATE `55000`, for each row its guard protects and for no ordinary row.
  `crates/infra-postgres/tests/down_migrations.rs`, on every pull request that changes `infra-postgres`, refuses a
  migration that is not declared there. Four pieces of data go without a refusal; the
  [control plane runbook](../runbooks/control-plane.md#what-a-rollback-loses) names them, and the owner accepted
  them (Owner decision 2026-12-19-1).

### Security exit checklist of every release

1. The cross-tenant battery passes as the runtime role, and a foreign resource is
   indistinguishable from a missing one in the body, in the audit and in timing.
2. A canary secret and a canary personal value never appear in the journal read, logs, spans,
   metrics, audit, errors or test output; no API returns a digest of a classified payload.
3. `cargo audit --deny warnings` on the four lock files and `npm audit --omit=dev` pass; every
   ignore has a current date and a reason.
4. Every security-definer function pins its `search_path`; the runtime role's grants match the
   privilege audit; nobody may create objects in `public`.
5. Every outbound client connects only to the addresses the guard checked and never reaches the
   platform's own stores.
6. Every new operation is classified for every role and denies by default; every feature that
   is switched off mounts no route.
7. The whole stack passes on the release commit.
8. Every open security gap of high or medium severity is fixed, or listed in the notes with the
   owner's recorded acceptance.

## Where the reviewers disagreed

- **Workflows as code in one SDK first.** The product strategist ships it in TypeScript first,
  as a preview. Design 044 requires all six SDKs to offer it before it ships (Success criterion
  044-001), while Principle IV lets an SDK that does not offer it say so. Shipping it one
  language at a time needs the owner to amend the design.
- **Heartbeat details and completion by token.** The product strategist moves them from feature
  019 into protocol 1.9. They are user stories of 019's design; moving them changes both
  designs.
- **Protocols 1.7 and 1.8 in one release.** The architecture reviewer puts them together; the
  plan above keeps them one release apart, so that each train carries one minor and six SDKs
  move once per train.
- **Partitioning of the journal.** Its conversion needs the writers stopped. The plan ships it
  in the last stopped upgrade (0.5.0), which requires amending Requirement 049-004 and Owner
  decision 2026-11-24-521, or building the conversion under the online rules of design 053.

## What waits on the owner

For 1.0.0, choose the reference versions and comparison dates for Temporal, Windmill and DBOS.
Decide how to handle capabilities added after that comparison. The release date remains
open until the scope and the work to prove it are known.

1.  **The delegation of Owner decision 2026-11-24-4** ends when 0.3.0 is published, which the
    train brings months nearer. Keep that end, or say what follows it.
2.  **Merge #309, #292, #304 and #294**, answer Owner question 1958, add the lines of
    `infra/docker/.env.example` that agents may not write, and decide whether reset to a point
    stays exposed.
3.  **The work of other sessions that was never pushed**, above all Gap 2500 in
    `sagat-wt-016-reveal-race`.
4.  **The repairs that need the owner's hands**: the tag of 0.2.1 and the merge of #219's
    replacement into `main`, the branch ruleset in the repository's settings, and the nightly
    run, which revises Owner decision 2026-11-05-1.
5.  **The designs the disagreements touch**: workflows as code one language at a time (design
    044), heartbeat details in protocol 1.9 (designs 019 and 045), the conversion of design 049.
6.  **The specifications**. Approve each slice of the very large features and review
    the [features with only a design](../../tasks/plan.md#preparação-das-especificações).
    Fourteen of those designs are approved and five are marked as building.
7.  **Later**: registry credentials by 0.5.0, Gap 1101 (deletion with no archive) by 0.6.0, and
    a small budget for paid runners by 0.6.0, without which no performance claim and no
    reference topology on Kubernetes can be made.

## History

| Date | Change |
|---|---|
| 2026-12-25 | Set [implementation priorities and budget safeguards](owner-decisions.md#2026-12-25--expert-review-and-budget-enforcement) under the review delegation. |
| 2026-12-25 | Include [cost management](owner-decisions.md#2026-12-25--cost-management) for tenants, workflows and worker pools. |
| 2026-12-25 | Add [optional predictive scaling](owner-decisions.md#2026-12-25--predictive-scaling) alongside reactive policies. |
| 2026-12-25 | Add [visual scaling management in Studio](owner-decisions.md#2026-12-25--scaling-in-studio) for authorised operators. |
| 2026-12-25 | Include [internal, external and SDK-published custom metrics](owner-decisions.md#2026-12-25--scaling-metrics) in scaling decisions. |
| 2026-12-25 | Include [scaling policy management in all six SDKs](owner-decisions.md#2026-12-25--scaling-policies-in-the-sdks) with operator permissions and auditing. |
| 2026-12-25 | Require adaptive worker concurrency in Rust within CPU and memory limits, with or without Kubernetes. |
| 2026-12-25 | Default new installations to PostgreSQL alone and recommend optional brokers from measured load. Leave activation to the operator. |
| 2026-12-25 | Require the durable core to run on PostgreSQL alone in all three modes and retain optional NATS and Redis notifications. |
| 2026-12-25 | Keep internal versioning independent of Git and include optional two-way repository synchronisation. |
| 2026-12-25 | Require two-way editing of supported structures and preservation of complex code blocks. |
| 2026-12-24 | Include hybrid workflow authoring and a recovery scenario in the 1.0.0 scope. |
| 2026-12-24 | Record native and gRPC access to the shared Rust core across the six SDKs. |
| 2026-12-23 | Include both in-process and local sidecar layouts in Embedded. |
| 2026-12-23 | Include Embedded, Server and Automation in the 1.0.0 scope. |
| 2026-12-23 | Record the engineering target for throughput and resource use. |
| 2026-12-23 | Include all editions and require self-hosted evidence for every capability. |
| 2026-12-23 | Require full functional parity with all three products for 1.0.0. |
| 2026-12-19 | The reorganisation of the project merged (#309). The last check to add is done (#325): every down of the 43 migrations added after 0.2.0 is run with data. The owner accepted the four losses of a rollback that the runbook names (Owner decision 2026-12-19-1). |
| 2026-12-16 | The mixed-fleet check is done (#323): the five SDKs of 0.2.0 pass its 60 scenarios against the current server. One check to add is left, the down migrations with data. |
| 2026-12-15 | The chart check (#316) and the Kafka advertised brokers (#319) closed. Four of the checks to add are done: migration order (#315, and the refusal in `migrate`, #322), protocol against the last tag (#317), offered minor (#318) and release notes (#321). The conformance scenario of schedules waits for the backfill to finish (#320). |
| 2026-12-12 | Adopted by the owner (Owner decision 2026-12-12-1). The plan of versions redone by six reviewers on the real state of each feature: what blocks the next release, eight trains up to 1.0, the versioning policy, the checks to add and the security exit checklist. The notes of the earlier 0.4.0 move to `docs/releases/earlier-numbering/`. |
| 2026-12-11 | Rewritten around the order of work of the comparison. The earlier table of gates for each feature is in the history of this file. |
