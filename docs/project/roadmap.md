---
title: "Roadmap"
type: plan
area: project
date: 2026-12-12
summary: "What is released, what blocks the next release, the versions up to 1.0, how versions are numbered and cut, and what waits on the owner."
---

# Roadmap

This page says what comes next and in what order. The state of each feature is in
[the index of the features](../specs/README.md). The reasons for the order are in
[the comparison with Temporal and Windmill](comparison.md).

The plan of versions below was redone on 2026-12-12 by six reviewers working apart: two
auditors of the real state of every feature, a release engineer, a product strategist, the
architecture reviewer and the security reviewer. The owner adopted it on the same day (Owner
decision 2026-12-12-1), in place of Owner decision 2026-11-24-1, which had held release 0.3.0
until every approved feature was built.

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

### 1.0.0 — the promise

No new capability. The REST API, the error codes and the command line change only by
addition, and a deprecation lives at least two minors. The server accepts every worker minor
from the 1.0 floor. A run started on 1.0 finishes on any 1.x, and a code change that would
replay differently is refused, never applied silently. Rolling upgrades between minors with a
tested rollback. Retention keeps storage bounded, the limits are published, and backup and
restore are drilled. At the current pace, about December 2027.

### Cut until a customer asks

Internal apps (027), data pipelines (024), AI agents as designed (025; a guide and a thin MCP
server over the public API instead), elastic scaling (036), the trigger operators of 042,
Iceberg beyond append (035), the scripts in PHP, PowerShell and Rust (023), User story 037-04.

**After 1.0**: client-side encryption (031), a second region (032), calls between namespaces
(030), nested collections (039), the security-event standard (040), OpenBao as the key
authority (015), most of 028, the integration hub (047), the rest of 022, and the remaining
connectors and channels of 021 and 026.

### Very large features are built in slices

Each slice has a short specification, within the sizes of the standard, that the owner
approves. The slice is what a train carries; the feature is closed when its last slice ships.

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
6.  **The specifications**: the slices of the very large features, and an owner-approved
    `spec.md` for each of the thirteen features that have none.
7.  **Later**: registry credentials by 0.5.0, Gap 1101 (deletion with no archive) by 0.6.0, and
    a small budget for paid runners by 0.6.0, without which no performance claim and no
    reference topology on Kubernetes can be made.

## History

| Date | Change |
|---|---|
| 2026-12-19 | The reorganisation of the project merged (#309). The last check to add is done (#325): every down of the 43 migrations added after 0.2.0 is run with data. The owner accepted the four losses of a rollback that the runbook names (Owner decision 2026-12-19-1). |
| 2026-12-16 | The mixed-fleet check is done (#323): the five SDKs of 0.2.0 pass its 60 scenarios against the current server. One check to add is left, the down migrations with data. |
| 2026-12-15 | The chart check (#316) and the Kafka advertised brokers (#319) closed. Four of the checks to add are done: migration order (#315, and the refusal in `migrate`, #322), protocol against the last tag (#317), offered minor (#318) and release notes (#321). The conformance scenario of schedules waits for the backfill to finish (#320). |
| 2026-12-12 | Adopted by the owner (Owner decision 2026-12-12-1). The plan of versions redone by six reviewers on the real state of each feature: what blocks the next release, eight trains up to 1.0, the versioning policy, the checks to add and the security exit checklist. The notes of the earlier 0.4.0 move to `docs/releases/earlier-numbering/`. |
| 2026-12-11 | Rewritten around the order of work of the comparison. The earlier table of gates for each feature is in the history of this file. |
