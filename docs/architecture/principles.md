---
title: "The principles"
type: concept
area: architecture
date: 2026-10-09
summary: "The eight principles every change obeys, the constraints on delivery, how work is delivered and who decides."
---

# The principles

These are the rules every change to Sagat Octopus Orchestrator obeys: eight principles of the
platform, the constraints on what is delivered, how work is delivered, and who decides. This
page outranks every other document in the repository. It was called the constitution until
2026-12-11, and older documents still use that name.

## Core Principles

### I. State and Retry Semantics Are Explicit and Durable

PostgreSQL is the source of truth for execution state; no other component holds the only copy of
a transition. A state transition, the scheduling of the next task, a timer or subscription update
and the outbox record that announces them MUST commit in one transaction. The journal is
append-only with a monotonic per-run sequence. A worker's result is accepted only with a valid
lease and fencing token; a stale attempt is rejected, never merged. A terminal run never returns
to running: reprocessing opens a new run or a new compensation segment and keeps the history.
When a timeout and a signal race, the first commit wins and the other is a no-op that is audited.

Journal rows are deleted on two audited paths only, and only after a verified archive:

- **Per-run purge** (feature 020, Architecture decision 0054). A run is eligible only under its namespace's explicit
  retention policy (without a policy every run is kept), once it is past that policy's retention,
  terminal with its whole tree terminal and, for a chain, the chain final, with its effects settled
  (no unresolved unknown outcome or review, and a run that ended `PARTIAL` or `COMPENSATION_FAILED`
  only after an authorized, audited human resolution under Principle III), and under the further
  conditions its design sets. A change that creates a policy, shortens its retention, moves or
  re-credentials its archive's destination, or narrows what its archive keeps applies only after a
  notice period announced to the namespace's administrators. The archive keeps every journal entry
  and the payload values up to the policy's level, never a secret value; values above that level
  leave with no copy, and the policy says so. It is written and read back with matching size and
  SHA-256 before anything is deleted. One privileged database function, executable only by a
  retention role whose credential no process that holds the runtime credential or runs tenant code
  holds, then works in bounded transactions; only that role's function records an archive as
  verified and writes the stub and the purge's state, and a trigger refuses any other writer. The
  first transaction takes the run's lock, checks eligibility again, checks that the archive covers
  the run's journal up to the last sequence it finds (otherwise it deletes nothing and the run is
  archived again), turns the run row into a stub that carries the archive's location, size and
  SHA-256 and refuses every later append to its journal and every other write but the purge's and
  the retirement's own, and commits a value-free audit record with the policy revision and the
  archive's digest. The others remove the run's journal and content, or, in the mark-only form,
  leave them in their month's partition for the second path to drop; an interrupted purge resumes
  until nothing of the journal is left; a run left in the mark-only form whose retirement does not
  complete is finished by this path; and a second audit record commits once its rows are gone.
- **Partition retirement** (design 049). The operator, with a credential that only the operator's
  retirement command holds and that no process that serves requests, runs work or runs tenant code
  holds or can obtain, drops a month's partitions of the journal tables only when every run in
  them has been purged on the first path, in full or in its mark-only form (which the command may
  run with that credential), judged by the retention role's records, and only after checking that
  the detached partitions hold no row of a run that is not purged. The drop commits with the
  retirement's audit record and one per affected tenant; every step is recorded, so that a crash
  resumes from where it stopped; and a partition that is missing without a completed retirement
  record is detected and alarmed.

Nothing else deletes or rewrites a journal entry: never an entry of a run that can still change,
never without a verified archive (a policy that keeps no archive is not admitted), and a journal
whose purge has started is removed in full; the runtime role holds no `DELETE` or `TRUNCATE` on
runs, steps, the journal or payloads. After a purge the verified archive is the only copy of that
run's transitions, outside the database's transactions and backups: every read of it is checked
against the size and SHA-256 its stub carries before it is served or used; it is deleted only by
an audited act under its namespace's policy; and an archive in a customer's own store is as
durable as that store, which the platform does not promise. For a run that ended `PARTIAL` or
`COMPENSATION_FAILED`, that archive is the step and history evidence that Principle III retains.
These paths and that copy, with the surviving-timeline rule of the Delivery Constraints, are the
only exceptions to the first and third sentences of this principle.

*Rationale:* a transition lost after the commit, or applied twice, cannot be repaired afterwards;
history is removed only by a deliberate, audited act once nothing can depend on it any more.
Sources: Architecture decision 0002, Architecture decision 0054, design 049, `docs/architecture/execution-semantics.md`.

### II. Modular Domain, Ports and Adapters

The platform is a Rust modular monolith (a crate per bounded context); a process is split out
only after measurement shows the need. The domain crate MUST NOT depend on a web framework, SQL
driver, broker client, Kubernetes client or `serde_json` as a representation of business rules;
serde on wire and adapter types is allowed. Layers depend inwards only (domain ← application ←
adapters ← apps) and the dependency graph MUST stay acyclic. Mappers and DTOs MUST NOT be created
without independent semantics: modules share types and map only at a boundary that needs it.

*Enforced by:* `scripts/check-architecture.py` (CI job `architecture`), which reads
`cargo metadata` and fails on a forbidden or non-allowlisted domain dependency, a forbidden
layer edge or a cycle. *Not enforced by tooling:* the rule against empty mappers (review).
Sources: Architecture decision 0001.

### III. External Effects Are At-Least-Once; Sagas Compensate, They Do Not Roll Back

The platform MUST NOT promise exactly-once for an external effect. A critical effect requires an
idempotency key or a reconciliation lookup. Unknown external outcomes default to consultation or
human review, including compensation outcomes and stop/drain paths; absent or false risk metadata
MUST NOT authorize repeat or defensive compensation. An unknown original effect MUST be resolved
by consultation or an authorized, audited human decision before it is repeated.

A compensation asks the provider to undo what was done; it is a step of its own, planned in reverse
dependency order, using the same lease, fencing, retry, deadline and audit machinery. Defensive
compensation of an unknown original effect, or safe repetition of an unknown compensation outcome,
requires an explicit version-pinned integration qualification: authoritative provider guarantees,
adapter tests, stable effect identity and current authorization. It MUST cover applied, absent and
late original effects and pending, unknown or late compensation outcomes. Acceptance is not finality:
only an authoritative final outcome can establish automatic compensation success. Existing
authorized, audited human resolution may also conclude a workflow as compensated, retaining human
provenance; it MUST NOT be presented as provider-confirmed settlement or qualify an integration.
A missing or invalid qualification refuses the exception and preserves consultation/review; the platform validates the
qualification reference and authority, not the truth of a third party's guarantee.

An effect that cannot be undone ends the run `PARTIAL`. Compensation failure defaults to an
authorized, audited human decision. Only an explicit saga's failure policy in its immutable
published version may select `fail` to end the run
`COMPENSATION_FAILED` for known permanent failure after its retry policy or known non-retryable
failure. Unknown, accepted or pending compensation outcomes MUST instead follow consultation/review
or the qualified safe-repeat rule; exhausting attempts MUST NOT discard that uncertainty. Terminal
failure retains state and step/history evidence, without promising an active post-terminal review queue or declaring the effects resolved. Cancellation and deadlines
MUST NOT replace a pending compensation review or discard unresolved-effect evidence. Independent
compensations remain eligible and dependencies retain their order. Terminal failure MUST wait for
all eligible independent planned compensations to settle and blocked dependents to be terminally
suppressed; a terminal run MUST have no active, runnable or review-waiting compensation.

*Rationale:* a provider that does not deduplicate can still do an effect twice, and the product
must say so rather than hide it. Sources: Architecture decision 0004, Architecture decision 0005, Architecture decision 0010, Architecture decision 0076, feature 037.

### IV. Compatibility Is Versioned and Pinned

A published workflow version is immutable and a run's pin names exactly one version at any
moment; there is no automatic migration of a running workflow to a new version. Wire contracts
(OpenAPI, Protobuf, AsyncAPI, the workflow IR schema) are versioned, and a change MUST NOT break
runs in progress. The SDK protocol has one semantic contract: the six official SDKs (TypeScript,
Go, Python, C#, Java, Rust) pass the same conformance suite and MUST NOT fork the server
semantics. Toolchains and dependencies are pinned (`rust-toolchain.toml`, `Cargo.lock`, locked CI
builds).

A workflow is written in one of two models that share one engine, one journal and this one
semantic contract. In the **graph model** the published version is the declarative IR, drawn in
the Studio or compiled by an SDK builder, and the engine interprets it. In the **procedural
model** (workflow as code) the published version names a workflow function by the digest of its
code and declares the envelope it may use (activities, secrets, signals, child workflows, scripts,
approvals). The function runs in an SDK worker, never in a platform process (the control plane,
the scheduler, the engine and the API, replay checks and queries included; Principle V), and is
replayed deterministically against the run's journal. It proposes commands, and the server
decides:

- **Commands are checked.** Each command is checked against the version's envelope, the current
  authorization and the ceilings and quotas of the run and of its namespace (history length,
  payload size and fan-out among them), so that a command can ask for nothing that a graph version
  with the same declarations could not. An envelope entry that releases a secret names its
  activities exactly.
- **A completion is one transaction.** A workflow task's completion is a worker result under
  Principle I (valid lease, fencing token) and commits all or nothing: the journal events of the
  completion and of every command, the steps, timers, waits and subscriptions they create, the
  outbox, and the next state of the workflow task decided from the journal. A command refused by
  the checks refuses the whole completion. The command that ends the run is not applied while an
  accepted signal, update or cancellation is still unseen by the function, or while an obligation
  of the run that the function cannot settle is open (an aborting saga scope, a step under review
  or with an unknown outcome): it is deferred, and the deferral journaled, the rest of the
  completion commits all or nothing, and the function sees those events or that settlement in a
  later activation.
- **Waits resolve once.** A wait ends by the first commit of its timeout or its event, as in
  Principle I; a signal that arrives after the wait timed out is not dropped but kept in the
  journal for the next activation.
- **No secret and only the run's own history reach the function.** A workflow task carries no
  secret value and no capability to resolve one; the envelope's secrets are released only to the
  activities whose entry lists them, under Principle V. The history it receives is a projection of
  that run's own journal, delivered only to a session whose current membership and binding to the
  workflow type authorize it, checked again on every delivery; a classified field reaches it only
  under the same classification rules as a step that reads that field. The SDK's determinism guard
  is not a security control.
- **The worker's memory is a cache** that replay can discard and rebuild, never a record.
- **Effects are activities.** Code outside an activity may run again on every replay, so the
  workflow function MUST NOT perform an external effect itself: effects are activities under
  Principle III, an unknown outcome reaches the function as unknown, never as a failure, and the
  SDK's determinism guard refuses or reports an effect outside an activity.
- **A diverging replay commits nothing.** A replay that diverges from the journal MUST stop with
  a typed, audited non-determinism error and commit none of its commands; the server judges the
  match against its own record of the commands, not the worker's verdict.
- **A pin changes only by a verified move.** An open procedural run moves to another version only
  on an explicit request per run by a person allowed to operate the run and to activate the target
  version, to a target approved for activation where the namespace requires approval. The move is
  applied in one transaction with the run locked, only while no workflow task is leased and the
  run has not completed an activation past the one that was verified, and only when the server
  finds that a replay of the run's own history against the target code reproduces the journaled
  commands and any recorded deferral, every outstanding step fits the target's envelope and the target admits every accepted
  signal, update and cancellation that the function has not yet seen; events committed after that
  activation and not yet seen by the function are delivered in the next activation, on the target
  code. Each move is journaled and audited, a refused move leaves the run unchanged, a completion
  from a session of the former pin is stale, and no policy moves runs by itself; that is not an
  automatic migration. The version a run started on stays its origin; its pin names the version
  its workflow tasks run. Version markers in the code of a later version let it branch for
  histories written under an earlier one, so that a verified move can succeed; that code reaches a
  running run only through such a move. A run continued as new is a new run under Principle I and
  may pin another version.
- **The history format is a wire contract.** The history and command format that the code
  replays is versioned under the rule above.
- **Determinism is proven per language.** The procedural model MUST NOT ship in an SDK before
  that language's determinism study and the shared replay conformance scenarios pass; an SDK that
  does not offer it says so in its declared capabilities, and the suite reports those scenarios as
  not offered, never as passed.

The Studio draws the declarative IR and shows a procedural run as the graph observed from its
journal; imperative code that cannot be converted to the IR is not promised a round trip.

*Rationale:* a durable run outlives the release that started it, whichever model wrote it, and two
models stay one product only if they share the journal, the fence and the conformance suite.
Sources: Architecture decision 0003, Architecture decision 0007, design 044 and its records Architecture decision 0103 to Architecture decision 0109,
`docs/architecture/overview.md` (invariant 1), `docs/architecture/workflow-ir-and-sdk-modes.md`,
Owner decision 2026-11-24-3.

### V. Code, Tenant Boundary and Secrets Are Isolated

Untrusted code MUST NOT run inline in the control plane or scheduler process: it runs isolated,
under quotas, with no scheduler credentials, no database access and only the secrets and egress
its lease allows. No language or compiler counts as a sandbox by itself. Credentials, SQL,
messages and audit retain tenant scope. Tenant and namespace identifiers MUST NOT be metric
labels; authorized logs, spans and durable queries provide tenant-specific diagnosis. Another
tenant's resource is indistinguishable from a missing one and the attempt is audited.

Secrets in workflow definitions are logical references, resolved at execution time under current
authorization and a current task-scoped capability. Secret values MUST NOT reach workflow state,
the journal, logs, audit records, telemetry or ordinary management/read API responses. The
executor-read exception is limited to three declared sets:

- Ordinary task execution receives only the secrets declared by its immutable task definition,
  all or nothing. The authenticated caller's current membership, worker/activity binding,
  pool-delivery policy and the workflow
  publisher's permission to use every declared secret MUST authorize that disclosure.
- A managed database capability may disclose only the selected credential of its pinned
  connection revision to the lease-owning `database-runner` with `database:execute`, under the
  current publisher/initiator and secret-access rules of that capability. This disclosure
  exception does not itself authorize database execution or relax the isolation rule above.
- A declared resource may disclose, to the executor of a step whose immutable task definition
  declares it, the non-secret settings of its pinned revision and, for an OAuth credential, only
  its current access token, never a refresh token, a client secret or a private or signing key. An
  access token so disclosed is a secret value under this principle, and one with no stated expiry
  is disclosed only to a managed integration runner. Any other secret that one of its slots binds
  reaches an executor only as a declared secret of the first set, under that set's checks and the
  resource's authorities below, bound like managed delivery when that executor is a managed
  integration runner. The authenticated caller's current
  membership, worker/activity binding and pool-delivery policy, the publisher's and initiator's
  permission to use the resource and to cause effects through it, and the secret-access rules of
  its slots MUST authorize that disclosure. Delivery to a managed integration runner is bound like
  managed database delivery; delivery to an ordinary worker or a sandbox runner is bound like
  ordinary delivery. A workflow task of Principle IV is not such an executor.

Every path MUST validate current tenant/namespace scope, exact task/instance/attempt identity,
generation, matching capability token and unexpired lease. Ordinary delivery uses that token as
a bearer capability together with the current caller's authorities above; it does not additionally
bind disclosure to the original lease-owning worker session. Managed delivery (database and
integration runner) MUST also verify the recorded lease-owning executor subject and live session. Revalidate those
authorities and the selected input/secret revision after provider I/O; stale authority or a
selection that no longer matches its capability refuses disclosure. A value-free disclosure audit
MUST commit before returning values. A failed required check or audit refuses disclosure.
This exception grants neither general secret reads nor permission to reveal classified-secret
payload fields. Authentication and authorization fail closed.

*Release-blocking if violated:* cross-tenant read or write, sandbox escape, unauthorized script
execution, secret exposure, quota bypass, incorrect webhook signature, replay of a financial
request. Sources: Architecture decision 0006, `docs/architecture/security-and-sandbox.md`.

### VI. Observability and Audit Are Part of the Feature

Every feature emits OpenTelemetry traces and metrics on its critical path, structured logs without
sensitive data, and typed errors (`code`, `retryable`, `traceId`, no payload or secret). Metrics
MUST NOT carry high-cardinality identifiers; those belong in logs and spans. Publish, trigger,
cancel, rerun, manual override, secret access, quota and policy changes are audited. The runtime
graph shown to users is a projection of the persisted journal, never of ephemeral telemetry, and
its lag is displayed.

*Rationale:* an operator must be able to explain a run after the fact from evidence that was
written in the same transaction as the decision. Sources: Architecture decision 0008,
`docs/architecture/observability-slo.md`.

### VII. Events Are Redeliverable; Inbox and Outbox Are the Contract

Every message can arrive twice, late or out of order. Outgoing messages are written to the outbox
in the transaction that caused them; incoming messages are deduplicated through the inbox before
they act. The selected internal notification transport carries hints/references, never the only
record of a task. NATS JetStream and the Redis Streams alternative in Architecture decision 0069 remain subordinate
to PostgreSQL; transport acceptance does not grant a worker lease or prove an external effect.
A reconciliation loop re-emits the outbox and finds ready tasks that were never delivered. A
consumer MUST tolerate duplicates, and backpressure and a dead-letter path are part of the design
of every integration (Kafka, NATS, SQS, webhooks).

*Rationale:* broker delivery is a hint; the database is the record. Sources: Architecture decision 0002,
`docs/architecture/overview.md` (invariants 4 and 5), `docs/architecture/storage-and-events.md`.

### VIII. Failure Is Tested and Contracts Are Verified, Honestly

Each feature plans and runs tests for crashes at the critical points, duplicate delivery, the
timeout/signal race, a lost broker delivery, a failed compensation and a restart, besides unit,
integration (real PostgreSQL), contract, security and end-to-end tests. Contracts are linted or
compiled in CI. Test results are real and reported as they are: a failing or skipped test is
stated, a gap is explained, and a number is never invented. A guarantee that is not proven MUST
NOT be faked: a placeholder is marked explicitly as a pending decision or test.

*Rationale:* durability claims are only as good as the failure that was injected.
Sources: `docs/contributing/testing.md`.

## Delivery Constraints

- **Technology baseline (V1):** Rust (Tokio, Axum, tonic, SQLx) with a pinned stable toolchain;
  PostgreSQL as authority; NATS JetStream notifications with the configurable Redis Streams
  alternative governed by Architecture decision 0069; two authoring models on one engine, the graph-native
  declarative IR and the procedural code-first model of Principle IV; one writable region per
  cell, with high availability inside the region. NATS remains supported. This does not approve
  arbitrary transports, changes to delivery authority or removal of the broker from a production
  profile. Other baseline changes require a new architecture decision record (Governance).
- **Regions:** a cell is one PostgreSQL authority with its object store and its processes. It may
  declare standby regions and fail over active-passive: an operator's activation, committed in one
  transaction, raises a region epoch that the database itself enforces on leases, fences and
  writes, so that nothing granted before the activation can act on the new authority after it; an
  unplanned activation first needs the operator's written attestation that the former primary is
  fenced (feature 032, Architecture decision 0067). Cells share no data and no transaction spans two cells; different
  cells may have their writable region in different regions. Cross-region failover is offered for
  production only after its region drill passes (no acknowledged work lost in the synchronous
  quorum mode, and the loss of the asynchronous mode counted and reported as specified) and its
  commit-latency benchmark is published, each with its environment and failures; until then a
  release may contain it built, but not offered for production. A replication mode or an
  unplanned or forced activation that can lose acknowledged work says so before it is chosen,
  counts and reports after a failover what it can read and states the window it cannot, and never
  claims a recovery point objective of zero. In such a mode Principle I holds on the surviving
  timeline: what is keyed by a journal sequence carries the region epoch, downstream consumers
  receive a tombstone for what the loss undid, and the report lists the runs whose published
  terminal state was undone. Changes that reduce authority (revocations of credentials, sessions,
  memberships, bindings and grants; rotations and deletions of secrets) are reported as durable
  only once the standby region holds them, in every mode; after an activation that can have lost
  one, every session and token issued before the activation is invalidated, and the report lists
  the changes of authority it can read and states the window it cannot.
- **Admitted scope:** workflow as code (Principle IV); internal apps built in the Studio over
  declared workflow operations, whose sessions carry only the intersection of their viewer's
  current authority and the operations the pinned app version declares, and whose author code runs
  only in an isolated frame that holds no credential and receives no value its author could not
  read (feature 027, Architecture decision 0062; a delegated execution mode would need its own ADR and an
  amendment); a curated integration and template hub (features 021, 028 and design 047) whose only
  sources are the index signed in the release and indexes the operator configures with keys the
  operator pins, where every item and everything it pulls in is pinned by digest in its signed
  index and verified before import, items are imported as drafts under the same publication,
  signature, secret and isolation rules as authored content, and no item adds code, a template or
  an expression that a platform process evaluates beyond what authored content of the same kind
  may carry.
- **Out of scope for V1:** two regions accepting writes for the same cell (multi-region
  active-active inside a cell, with merged histories or conflict resolution); exactly-once physical
  execution of external effects; an open marketplace (publishing by tenants or third parties,
  unsigned or unpinned sources, ratings, payments); a generic application builder with its own
  backend, database or server-side author code; wire, protocol or history compatibility with
  another engine (running Temporal or Restate SDKs against this server, importing their
  histories); distributed transactions across cells; WASM as a mandatory runtime; and automatic
  migration of arbitrary code.
- **Targets are not promises:** throughput, latency and SLO figures are benchmark criteria to
  verify on a stated environment (hardware, configuration, workload), not commitments. A benchmark
  report states the environment and the failures, not only the throughput.
- **Security-by-default:** seed data, development credentials and any development token issuer are
  for the development environment only and MUST NOT ship in the production image (Requirement 001-004;
  gaps G10 and G12 of feature 001).

## How work is delivered

- **Specification first.** A feature is written down before it is built, in three documents in
  `docs/specs/<number>-<name>/`: `spec.md` says what the platform will do and for whom,
  `design.md` says how it is built, and `plan.md` lists the steps and the proof that closes each.
  [The specification standard](../contributing/specification-standard.md) sets their sections,
  their size and their states.
- **Approval.** Only the owner approves a specification, by setting its state to `approved`. An
  agent MUST NOT set that state, and MUST NOT build a feature whose specification is not
  approved. A reviewer's report is advice to the author; it approves nothing.
- **Review.** A design, and any change that crosses a trust boundary or a transaction boundary,
  is read by reviewers who did not write it, before it is merged. They are given the change and
  the specification, never the author's conclusion. The review happens in the pull request: a
  finding is fixed, or answered there with the reason it stands. A finding about security is
  fixed or accepted by the owner, never by an agent.
- **Owner decisions.** Product, scope, budget, release and security-exception decisions belong
  to the owner and are recorded in [the owner decisions](../project/owner-decisions.md). A step
  that depends on one names it and is not ticked before the owner has decided. Until release
  0.3.0 is published, an act recorded there as decided by the delegate named in Owner decision
  2026-11-24-4 counts as the owner's, within the scope of that decision. These stay with the
  owner whatever the delegation says: acts that need the owner's own hands or credentials,
  publishing a release, spending money, creating accounts, acts outside this repository that
  cannot be undone, amending this page, approving a specification, and every security
  exception.
- **Proof.** A step of a plan is ticked only when the test or the command it names has run and
  passed. Nobody reports a result that was not seen. A failing or flaky test is a defect to
  explain, not to retry until it passes and not to delete.
- **One delivery.** The specification, the contracts, the tests, the documentation and the code
  of a change are merged together. Work is traced from a requirement to an automated test, the
  contract, the metrics, logs without sensitive data, a run that can be reproduced, and a page a
  user can follow.
- **The documents and the code agree.** The living pages under `docs/` describe the platform as
  it is. A change of behaviour changes its page in the same pull request, and the page is
  written first when the change is being decided. When the code and a page disagree, the one
  that is wrong is fixed; they are never left apart.
  [The documentation standard](../contributing/documentation-standard.md) says where each
  change goes and how a page is written.
- **Plain words.** Documents and code comments write words in full and name things by what they
  are: "Requirement 7", "Step 14", "Architecture decision 0110", never a letter standing for a
  word. Identifiers written in the older form (`Task 022-064`, `Decision 041-119`,
  `Gap 2093`) keep their numbers, so that a search still finds them.
- **What a pull request must pass.** Formatting; the lints of the packages it changes; the
  architecture rules (`scripts/check-architecture.py`); the document check
  (`scripts/check-docs.py --strict`: no link that leads nowhere, no page missing from its
  index); the unit tests of the packages it changes and of the packages that depend on them;
  and the integration suites it changes. A change to the code that runs a lease or a completion
  also runs the suite that budgets what they cost the database; a change to step-log code runs
  the step-log suites; a change to a contract runs the suites and packages that read it.
  `scripts/select-test-targets.py` decides which, and its header lists every rule. A merge into
  `develop` starts no run.
- **What a release must pass.** Everything: every test, formatting, the lints of the whole
  workspace, the architecture rules, the contract checks (OpenAPI, Protobuf, AsyncAPI, the
  schema of the workflow document), the upgrade, compose, scale and native-runner checks and the
  dependency advisory audit. A release is a push to `main`, `release/**` or `hotfix/**`, a tag
  `v*`, a pull request into one of those branches, a manual run, or a change to the workflow
  file itself.
- **Branches and commits.** Gitflow: `main` holds releases and `develop` is the integration
  branch; work happens on `feature/<number>-<name>`, `bugfix/<name>`, `release/<version>` and
  `hotfix/<version>` and reaches `develop` or `main` only through a pull request merged with a
  merge commit. Commit messages follow Conventional Commits. `AGENTS.md` holds the detail.

## Governance

This page outranks every other practice and guidance in the repository. Where `AGENTS.md`, a
specification, a design or a runbook disagrees with it, this page wins and the other document
is corrected.

**Architecture decision records** under [`docs/adr/`](../adr/README.md) record how a principle
is met. A change that departs from an accepted decision MUST open a new record, with the
measurements, the failure tests, the operating cost and the compatibility with runs in flight,
and MUST update the documents that depend on it. The semantics are never changed silently.

**Amendments** are made by a pull request that changes this page, states the new version and
what the change obliges, and updates the documents the change touches. The owner merges it;
nobody else does.

**Versions** follow semantic versioning. Major: a principle is removed or redefined in a way
that breaks what was built on it, or the way work is delivered changes. Minor: a principle or a
section is added, or its guidance grows. Patch: wording that changes no obligation.

**Conformance.** A design says, in its Decisions and its Security sections, how it meets the
principles it touches, and its reviewers read it against this page. A departure that cannot be
avoided is written in the design with the simpler alternative that was rejected, and the owner
accepts it before the design is built.

## History

| Date | Version | Change |
|---|---|---|
| 2026-12-11 | 6.0.0 | "How work is delivered" replaces "Development Workflow and Quality Gates". A feature is three documents; only the owner approves a specification; review happens in the pull request, by the three repository reviewers, and its reports are no longer committed; the review plugin and its procedure are removed (Owner decision 2026-12-11-2); the checks of document form, approval records and agent configuration are removed; a pull request now also passes formatting, lints and the architecture rules. Takes effect when the owner merges the pull request that carries it. |
| 2026-11-26 | 5.1.0 | Last version of the earlier process. The amendments from 2.0.0 to 5.1.0 are in the history of this file, which was `docs/constitution.md` until 2026-12-11. |

**Version**: 6.0.0 | **Ratified**: 2026-10-11 | **Last amended**: 2026-12-11
