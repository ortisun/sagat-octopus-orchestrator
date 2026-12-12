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

PostgreSQL is the source of truth for execution state. No other component holds the only copy of a
transition.

- **One transaction.** A state transition, the scheduling of the next task, a timer or
  subscription update and the outbox record that announces them MUST commit in one transaction.
- **Append-only journal.** The journal is append-only, with a monotonic sequence per run.
- **Fencing.** A worker's result is accepted only with a valid lease and fencing token. A stale
  attempt is rejected, never merged.
- **Terminal runs stay terminal.** A terminal run never returns to running. Reprocessing opens a
  new run or a new compensation segment and keeps the history.
- **Races.** When a timeout and a signal race, the first commit wins. The other is a no-op, and
  the no-op is audited.

#### Deleting journal rows

Journal rows are deleted on two audited paths only, and only after a verified archive.

**Path one: the purge of a run** (feature 020, Architecture decision 0054).

A run is eligible only when all of these hold:

- Its namespace has an explicit retention policy. Without a policy every run is kept.
- The run is past that policy's retention.
- The run is terminal and so is its whole tree. For a chain, the chain is final.
- Its effects are settled: no unknown outcome or review is unresolved. A run that ended `PARTIAL`
  or `COMPENSATION_FAILED` qualifies only after an authorized, audited human resolution under
  Principle III.
- The further conditions that its design sets are met.

A change that creates a policy, shortens its retention, moves or re-credentials its archive's
destination, or narrows what its archive keeps applies only after a notice period announced to
the namespace's administrators.

The archive:

- keeps every journal entry and the payload values up to the policy's level, and never a secret
  value;
- does not keep the values above that level: they leave with no copy, and the policy says so;
- is written and read back with matching size and SHA-256 before anything is deleted.

The deletion is done by one privileged database function, in bounded transactions:

- Only a retention role can execute the function. No process that holds the runtime credential or
  runs tenant code holds the retention role's credential.
- Only that function records an archive as verified and writes the stub and the purge's state. A
  trigger refuses any other writer.

The first transaction does four things:

1. It takes the run's lock and checks eligibility again.
2. It checks that the archive covers the run's journal up to the last sequence it finds.
   Otherwise it deletes nothing and the run is archived again.
3. It turns the run row into a stub. The stub carries the archive's location, size and SHA-256.
   It refuses every later append to the journal and every other write except the purge's and the
   retirement's own.
4. It commits a value-free audit record with the policy revision and the archive's digest.

The later transactions remove the run's journal and content or, in the mark-only form, leave
them in their month's partition for the second path to drop. An interrupted purge resumes until
nothing of the journal is left. This path also finishes a run left in the mark-only form whose
retirement does not complete. A second audit record commits once the rows are gone.

**Path two: the retirement of a partition** (design 049).

The operator drops a month's partitions of the journal tables, and only under these conditions:

- The operator uses a credential that only the operator's retirement command holds. No process
  that serves requests, runs work or runs tenant code holds it or can obtain it.
- Every run in the partitions has been purged on path one, in full or in its mark-only form
  (which the command may run with that credential). The retention role's records are the
  judge.
- The detached partitions hold no row of a run that is not purged. This is checked before the
  drop.

The drop commits with the retirement's audit record and one audit record per affected tenant.
Every step is recorded, so that a crash resumes from where it stopped. A partition that is missing
without a completed retirement record is detected and alarmed.

**Nothing else deletes or rewrites a journal entry.**

- Never an entry of a run that can still change.
- Never without a verified archive. A policy that keeps no archive is not admitted.
- A journal whose purge has started is removed in full.
- The runtime role holds no `DELETE` or `TRUNCATE` on runs, steps, the journal or payloads.

**The archive after a purge.** It is the only copy of the run's transitions, and it lives outside
the database's transactions and backups. Therefore:

- every read of it is checked against the size and SHA-256 that its stub carries, before it is
  served or used;
- it is deleted only by an audited act under its namespace's policy;
- an archive in a customer's own store is as durable as that store, which the platform does not
  promise;
- for a run that ended `PARTIAL` or `COMPENSATION_FAILED`, it is the step and history evidence
  that Principle III retains.

These two paths, that archive and the surviving-timeline rule of the Delivery Constraints are the
only exceptions to two rules of this principle: that PostgreSQL is the source of truth and no
other component holds the only copy of a transition, and that the journal is append-only with a
monotonic sequence per run.

*Rationale:* a transition lost after the commit, or applied twice, cannot be repaired afterwards;
history is removed only by a deliberate, audited act once nothing can depend on it any more.
Sources: Architecture decision 0002, Architecture decision 0054, design 049,
`docs/architecture/execution-semantics.md`.

### II. Modular Domain, Ports and Adapters

The platform is a Rust modular monolith, with a crate per bounded context. A process is split out
only after measurement shows the need.

- The domain crate MUST NOT depend on a web framework, a SQL driver, a broker client, a
  Kubernetes client or `serde_json` as a representation of business rules. Serde on wire and
  adapter types is allowed.
- Layers depend inwards only (domain ← application ← adapters ← apps), and the dependency graph
  MUST stay acyclic.
- Mappers and DTOs MUST NOT be created without independent semantics. Modules share types and map
  only at a boundary that needs it.

*Enforced by:* `scripts/check-architecture.py` (CI job `architecture`), which reads
`cargo metadata` and fails on a forbidden or non-allowlisted domain dependency, a forbidden
layer edge or a cycle. *Not enforced by tooling:* the rule against empty mappers (review).
Sources: Architecture decision 0001.

### III. External Effects Are At-Least-Once; Sagas Compensate, They Do Not Roll Back

The platform MUST NOT promise exactly-once for an external effect.

- A critical effect requires an idempotency key or a reconciliation lookup.
- An unknown external outcome defaults to consultation or human review. This includes
  compensation outcomes and the stop and drain paths.
- Absent or false risk metadata MUST NOT authorize repeat or defensive compensation.
- An unknown original effect MUST be resolved by consultation, or by an authorized, audited human
  decision, before it is repeated.

A compensation asks the provider to undo what was done. It is a step of its own, planned in
reverse dependency order, and it uses the same lease, fencing, retry, deadline and audit
machinery as any other step.

**The qualification exception.** Two acts are allowed only with an explicit, version-pinned
integration qualification: a defensive compensation of an unknown original effect, and a safe
repetition of an unknown compensation outcome.

- A qualification consists of authoritative provider guarantees, adapter tests, a stable effect
  identity and current authorization.
- It MUST cover applied, absent and late original effects, and pending, unknown or late
  compensation outcomes.
- Acceptance is not finality. Only an authoritative final outcome can establish automatic
  compensation success.
- An existing authorized, audited human resolution may also conclude a workflow as compensated,
  keeping its human provenance. It MUST NOT be presented as provider-confirmed settlement, and it
  MUST NOT qualify an integration.
- A missing or invalid qualification refuses the exception and keeps consultation or review. The
  platform validates the qualification reference and authority, not the truth of a third party's
  guarantee.

**How a saga fails.**

- An effect that cannot be undone ends the run `PARTIAL`.
- A compensation failure defaults to an authorized, audited human decision.
- Only an explicit saga's failure policy, in its immutable published version, may select `fail`,
  which ends the run `COMPENSATION_FAILED`, for a known permanent failure after its retry policy
  or a known non-retryable failure.
- Unknown, accepted or pending compensation outcomes MUST instead follow consultation or review,
  or the qualified safe-repeat rule. Exhausting the attempts MUST NOT discard that uncertainty.
- A terminal failure retains the state and the step and history evidence. It promises no active
  review queue after the run is terminal, and it does not declare the effects resolved.
- Cancellation and deadlines MUST NOT replace a pending compensation review or discard evidence
  of an unresolved effect.
- Independent compensations remain eligible, and dependencies keep their order.
- A terminal failure MUST wait until all eligible independent planned compensations have settled
  and the blocked dependents are terminally suppressed. A terminal run MUST have no active,
  runnable or review-waiting compensation.

*Rationale:* a provider that does not deduplicate can still do an effect twice, and the product
must say so rather than hide it. Sources: Architecture decision 0004, Architecture decision 0005,
Architecture decision 0010, Architecture decision 0076, feature 037.

### IV. Compatibility Is Versioned and Pinned

- A published workflow version is immutable. A run's pin names exactly one version at any moment.
  A running workflow is never migrated automatically to a new version.
- Wire contracts (OpenAPI, Protobuf, AsyncAPI, the workflow IR schema) are versioned. A change
  MUST NOT break runs in progress.
- The SDK protocol has one semantic contract. The six official SDKs (TypeScript, Go, Python, C#,
  Java, Rust) pass the same conformance suite and MUST NOT fork the server semantics.
- Toolchains and dependencies are pinned (`rust-toolchain.toml`, `Cargo.lock`, locked CI builds).

#### Two models of a workflow

A workflow is written in one of two models. Both share one engine, one journal and the one
semantic contract above.

- **The graph model.** The published version is the declarative IR, drawn in the Studio or
  compiled by an SDK builder. The engine interprets it.
- **The procedural model** (workflow as code). The published version names a workflow function by
  the digest of its code and declares the envelope that the function may use: activities,
  secrets, signals, child workflows, scripts and approvals.

The procedural function runs in an SDK worker, never in a platform process: not in the control
plane, the scheduler, the engine or the API, and not for replay checks or queries either
(Principle V). It is replayed deterministically against the run's journal. It proposes commands,
and the server decides. These rules apply to it:

- **Commands are checked.** Each command is checked against the version's envelope, the current
  authorization, and the ceilings and quotas of the run and of its namespace (history length,
  payload size and fan-out among them). A command can therefore ask for nothing that a graph
  version with the same declarations could not. An envelope entry that releases a secret names
  its activities exactly.
- **A completion is one transaction.** A workflow task's completion is a worker result under
  Principle I (valid lease, fencing token). It commits all or nothing: the journal events of the
  completion and of every command; the steps, timers, waits and subscriptions they create; the
  outbox; and the next state of the workflow task, decided from the journal. A command refused by
  the checks refuses the whole completion.

  The command that ends the run is not applied while an accepted signal, update or cancellation
  is still unseen by the function, or while an obligation of the run that the function cannot
  settle is open (an aborting saga scope, a step under review or with an unknown outcome). That
  command is deferred and the deferral is journaled. The rest of the completion commits all or
  nothing, and the function sees those events or that settlement in a later activation.
- **Waits resolve once.** A wait ends by the first commit of its timeout or its event, as in
  Principle I. A signal that arrives after the wait timed out is not dropped. It is kept in the
  journal for the next activation.
- **No secret reaches the function, and only the run's own history does.** A workflow task
  carries no secret value and no capability to resolve one. The envelope's secrets are released
  only to the activities whose entry lists them, under Principle V. The history the function
  receives is a projection of that run's own journal. It is delivered only to a session whose
  current membership and binding to the workflow type authorize it, checked again on every
  delivery. A classified field reaches the function only under the same classification rules as a
  step that reads that field. The SDK's determinism guard is not a security control.
- **The worker's memory is a cache** that replay can discard and rebuild, never a record.
- **Effects are activities.** Code outside an activity may run again on every replay, so the
  workflow function MUST NOT perform an external effect itself. Effects are activities under
  Principle III. An unknown outcome reaches the function as unknown, never as a failure. The
  SDK's determinism guard refuses or reports an effect outside an activity.
- **A diverging replay commits nothing.** A replay that diverges from the journal MUST stop with a
  typed, audited non-determinism error and commit none of its commands. The server judges the
  match against its own record of the commands, not against the worker's verdict.
- **A pin changes only by a verified move.** An open procedural run moves to another version only
  when all of these hold:
  - A person allowed to operate the run and to activate the target version asks for the move
    explicitly, for that run. Where the namespace requires approval, the target is approved for
    activation.
  - The move is applied in one transaction, with the run locked.
  - No workflow task is leased, and the run has not completed an activation past the one that was
    verified.
  - The server finds that a replay of the run's own history against the target code reproduces
    the journaled commands and any recorded deferral. It also finds that every outstanding step
    fits the target's envelope, and that the target admits every accepted signal, update and
    cancellation that the function has not yet seen.

  Events committed after that activation and not yet seen by the function are delivered in the
  next activation, on the target code. Each move is journaled and audited. A refused move leaves
  the run unchanged. A completion from a session of the former pin is stale. No policy moves runs
  by itself, so this is not an automatic migration.

  The version a run started on stays its origin, and its pin names the version its workflow tasks
  run. Version markers in the code of a later version let it branch for histories written under
  an earlier one, so that a verified move can succeed. That code reaches a running run only
  through such a move. A run continued as new is a new run under Principle I and may pin another
  version.
- **The history format is a wire contract.** The history and command format that the code replays
  is versioned under the rule above.
- **Determinism is proven per language.** The procedural model MUST NOT ship in an SDK before that
  language's determinism study and the shared replay conformance scenarios pass. An SDK that does
  not offer it says so in its declared capabilities, and the suite reports those scenarios as not
  offered, never as passed.

The Studio draws the declarative IR and shows a procedural run as the graph observed from its
journal. Imperative code that cannot be converted to the IR is not promised a round trip.

*Rationale:* a durable run outlives the release that started it, whichever model wrote it, and two
models stay one product only if they share the journal, the fence and the conformance suite.
Sources: Architecture decision 0003, Architecture decision 0007, design 044 and its records
Architecture decision 0103 to Architecture decision 0109, `docs/architecture/overview.md`
(invariant 1), `docs/architecture/workflow-ir-and-sdk-modes.md`, Owner decision 2026-11-24-3.

### V. Code, Tenant Boundary and Secrets Are Isolated

**Code and tenants.**

- Untrusted code MUST NOT run inline in the control plane or scheduler process. It runs isolated,
  under quotas, with no scheduler credentials, no database access, and only the secrets and
  egress that its lease allows.
- No language or compiler counts as a sandbox by itself.
- Credentials, SQL, messages and audit retain tenant scope.
- Tenant and namespace identifiers MUST NOT be metric labels. Authorized logs, spans and durable
  queries provide tenant-specific diagnosis.
- Another tenant's resource is indistinguishable from a missing one, and the attempt is audited.

**Secrets.** Secrets in workflow definitions are logical references. They are resolved at
execution time, under current authorization and a current task-scoped capability. Secret values
MUST NOT reach workflow state, the journal, logs, audit records, telemetry or ordinary management
and read API responses. The executor-read exception is limited to three declared cases:

1. **Ordinary task execution.** The executor receives only the secrets that its immutable task
   definition declares, all or nothing. The authenticated caller's current membership,
   worker/activity binding and pool-delivery policy, and the workflow publisher's permission to
   use every declared secret, MUST authorize that disclosure.
2. **A managed database capability.** It may disclose only the selected credential of its pinned
   connection revision, to the lease-owning `database-runner` with `database:execute`, under the
   current publisher/initiator and secret-access rules of that capability. This exception does
   not itself authorize database execution, and it does not relax the isolation rule above.
3. **A declared resource.** A resource that the immutable task definition of a step declares may
   disclose to that step's executor:
   - the non-secret settings of its pinned revision;
   - for an OAuth credential, only its current access token. Never a refresh token, a client
     secret, or a private or signing key.

   An access token disclosed this way is a secret value under this principle. One with no stated
   expiry is disclosed only to a managed integration runner. Any other secret that one of the
   resource's slots binds reaches an executor only as a declared secret of case 1, under that
   case's checks and the authorities listed here. When that executor is a managed integration
   runner, the delivery of that secret is bound like managed delivery.

   The authenticated caller's current membership, worker/activity binding and pool-delivery
   policy, the publisher's and initiator's permission to use the resource and to cause effects
   through it, and the secret-access rules of its slots MUST authorize that disclosure.
   Delivery to a managed integration runner is bound like managed database delivery. Delivery to
   an ordinary worker or a sandbox runner is bound like ordinary delivery. A workflow task of
   Principle IV is not such an executor.

**Checks on every disclosure.**

- Every path MUST validate the current tenant and namespace scope, the exact task, instance and
  attempt identity, the generation, a matching capability token and an unexpired lease.
- Ordinary delivery uses that token as a bearer capability, together with the current caller's
  authorities above. It does not also bind the disclosure to the original lease-owning worker
  session.
- Managed delivery (database and integration runner) MUST also verify the recorded lease-owning
  executor subject and the live session.
- Revalidate those authorities, and the selected input or secret revision, after provider I/O.
  Stale authority, or a selection that no longer matches its capability, refuses the
  disclosure.
- A value-free disclosure audit MUST commit before the values are returned. A failed required
  check or audit refuses the disclosure.
- The executor-read exception grants neither general secret reads nor permission to reveal
  classified-secret payload fields.

Authentication and authorization fail closed.

*Release-blocking if violated:* cross-tenant read or write, sandbox escape, unauthorized script
execution, secret exposure, quota bypass, incorrect webhook signature, replay of a financial
request. Sources: Architecture decision 0006, `docs/architecture/security-and-sandbox.md`.

### VI. Observability and Audit Are Part of the Feature

- Every feature emits OpenTelemetry traces and metrics on its critical path, structured logs
  without sensitive data, and typed errors (`code`, `retryable`, `traceId`, no payload or secret).
- Metrics MUST NOT carry high-cardinality identifiers. Those belong in logs and spans.
- Publish, trigger, cancel, rerun, manual override, secret access, quota and policy changes are
  audited.
- The runtime graph shown to users is a projection of the persisted journal, never of ephemeral
  telemetry, and its lag is displayed.

*Rationale:* an operator must be able to explain a run after the fact from evidence that was
written in the same transaction as the decision. Sources: Architecture decision 0008,
`docs/architecture/observability-slo.md`.

### VII. Events Are Redeliverable; Inbox and Outbox Are the Contract

Every message can arrive twice, late or out of order.

- Outgoing messages are written to the outbox in the transaction that caused them. Incoming
  messages are deduplicated through the inbox before they act.
- The selected internal notification transport carries hints and references, never the only
  record of a task. NATS JetStream, and the Redis Streams alternative in Architecture decision
  0069, remain subordinate to PostgreSQL. Transport acceptance does not grant a worker lease and
  does not prove an external effect.
- A reconciliation loop re-emits the outbox and finds ready tasks that were never delivered.
- A consumer MUST tolerate duplicates. Backpressure and a dead-letter path are part of the design
  of every integration (Kafka, NATS, SQS, webhooks).

*Rationale:* broker delivery is a hint; the database is the record. Sources: Architecture decision
0002, `docs/architecture/overview.md` (invariants 4 and 5),
`docs/architecture/storage-and-events.md`.

### VIII. Failure Is Tested and Contracts Are Verified, Honestly

- Each feature plans and runs these tests:
  - tests for crashes at the critical points, duplicate delivery, the race between a timeout and
    a signal, a lost broker delivery, a failed compensation and a restart;
  - unit, integration (real PostgreSQL), contract, security and end-to-end tests.
- Contracts are linted or compiled in CI.
- Test results are real and reported as they are. A failing or skipped test is stated, a gap is
  explained, and a number is never invented.
- A guarantee that is not proven MUST NOT be faked. A placeholder is marked explicitly as a
  pending decision or test.

*Rationale:* durability claims are only as good as the failure that was injected.
Sources: `docs/contributing/testing.md`.

## Delivery Constraints

- **Technology baseline (V1).** Rust (Tokio, Axum, tonic, SQLx) with a pinned stable toolchain;
  PostgreSQL as the authority; NATS JetStream notifications, with the configurable Redis Streams
  alternative governed by Architecture decision 0069; two authoring models on one engine, the
  graph-native declarative IR and the procedural code-first model of Principle IV; one writable
  region per cell, with high availability inside the region. NATS remains supported. This does
  not approve arbitrary transports, changes to delivery authority, or removal of the broker from
  a production profile. Other baseline changes require a new architecture decision record
  (Governance).
- **Regions.**
  - A cell is one PostgreSQL authority with its object store and its processes. Cells share no
    data, and no transaction spans two cells. Different cells may have their writable region in
    different regions.
  - A cell may declare standby regions and fail over active-passive. An operator's activation
    commits in one transaction and raises a region epoch. The database itself enforces that epoch
    on leases, fences and writes, so that nothing granted before the activation can act on the new
    authority after it. An unplanned activation first needs the operator's written attestation
    that the former primary is fenced (feature 032, Architecture decision 0067).
  - Cross-region failover is offered for production only after both of these are done: its region
    drill passes (no acknowledged work lost in the synchronous quorum mode, and the loss of the
    asynchronous mode counted and reported as specified), and its commit-latency benchmark is
    published. Each comes with its environment and failures. Until both are done, a release may
    contain failover built, but not offered for production.
  - A replication mode, or an unplanned or forced activation, that can lose acknowledged work says
    so before it is chosen. After a failover it counts and reports what it can read and states the
    window it cannot. It never claims a recovery point objective of zero.
  - In such a mode Principle I holds on the surviving timeline. What is keyed by a journal
    sequence carries the region epoch. Downstream consumers receive a tombstone for what the loss
    undid. The report lists the runs whose published terminal state was undone.
  - Changes that reduce authority (revocations of credentials, sessions, memberships, bindings
    and grants; rotations and deletions of secrets) are reported as durable only once the standby
    region holds them, in every mode. After an activation that can have lost one, every session
    and token issued before the activation is invalidated, and the report lists the changes of
    authority it can read and states the window it cannot.
- **Admitted scope.**
  - Workflow as code (Principle IV).
  - Internal apps built in the Studio over declared workflow operations. Their sessions carry
    only the intersection of their viewer's current authority and the operations that the pinned
    app version declares. Their author code runs only in an isolated frame that holds no
    credential and receives no value its author could not read (feature 027, Architecture
    decision 0062). A delegated execution mode would need its own architecture decision record
    and an amendment.
  - A curated hub of integrations and templates (features 021 and 028, design 047):
    - Its only sources are the index signed in the release and the indexes that the operator
      configures with keys the operator pins.
    - Every item, and everything it pulls in, is pinned by digest in its signed index and
      verified before import.
    - Items are imported as drafts, under the same publication, signature, secret and isolation
      rules as authored content.
    - No item adds code, a template or an expression that a platform process evaluates beyond
      what authored content of the same kind may carry.
- **Out of scope for V1.**
  - Two regions accepting writes for the same cell (multi-region active-active inside a cell,
    with merged histories or conflict resolution).
  - Exactly-once physical execution of external effects.
  - An open marketplace: publishing by tenants or third parties, unsigned or unpinned sources,
    ratings, payments.
  - A generic application builder with its own backend, database or server-side author code.
  - Wire, protocol or history compatibility with another engine (running Temporal or Restate SDKs
    against this server, importing their histories).
  - Distributed transactions across cells.
  - WASM as a mandatory runtime.
  - Automatic migration of arbitrary code.
- **Targets are not promises.** Throughput, latency and SLO figures are benchmark criteria to
  verify on a stated environment (hardware, configuration, workload), not commitments. A
  benchmark report states the environment and the failures, not only the throughput.
- **Security by default.** Seed data, development credentials and any development token issuer
  are for the development environment only and MUST NOT ship in the production image
  (Requirement 001-004; rows G10 and G12 of the research of feature 001).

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
| 2026-12-11 | 6.0.0 | "How work is delivered" replaces "Development Workflow and Quality Gates". A feature is three documents; only the owner approves a specification; review happens in the pull request, by the three repository reviewers, and its reports are no longer committed; the review plugin and its procedure are removed (Owner decision 2026-12-11-2); the checks of document form, approval records and agent configuration are removed; a pull request now also passes formatting, lints and the architecture rules. The eight principles and the delivery constraints are rewritten in short sentences and lists, with no change to what they oblige. Takes effect when the owner merges the pull request that carries it. |
| 2026-11-26 | 5.1.0 | Last version of the earlier process. The amendments from 2.0.0 to 5.1.0 are in the history of this file, which was `docs/constitution.md` until 2026-12-11. |

**Version**: 6.0.0 | **Ratified**: 2026-10-11 | **Last amended**: 2026-12-11
