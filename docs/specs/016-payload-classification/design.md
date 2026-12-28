---
title: "Design: Per-field payload classification"
type: design
area: specs
number: 016
date: 2026-10-17
summary: "How feature 016 is built, per-field payload classification: the parts it changes, the decisions taken and what stays out."
---

# Design: Per-field payload classification

Release 0.2.0 follows [Architecture decision 0040](../../adr/ADR-0040-release-checkpoints-preserve-incomplete-feature-boundaries.md) for the
implemented-subset checkpoint. General nesting and the eight open feature-014 tasks remain
pending; publication capabilities, authority checks and required technical gates are unchanged.

## Summary

Add an author-declared classification (`public`, `internal`, `pii`, `secret`) to the JSON Schemas the
workflow IR carries, check it at publication, pin its interpretation to the published version, and
disclose values through one new audited operation whose audience follows the level. The structural
inspection of Architecture decision 0028, the declared operation results of Architecture decision 0031 and every payload-free read stay as
they are. The work is dependency-ordered: domain types and permissions, schema walker and publication
check, storage, the use case and endpoint, the grant resource, then the CLI, the Studio, the SDK
setters, the canary and fault suites and the benchmark. Implementation and the integrated release
gates passed for the 0.2.0 checkpoint; current commands, failures and limits are recorded in
[release-gates-2026-10-25.md](release-gates-2026-10-25.md). Earlier session evidence is historical.

## Technical Context

**Language/Version**: Rust 1.98.0 (`rust-toolchain.toml`); the locked TypeScript, Go, Python, .NET and
Java toolchains for the SDK setters; React/TypeScript for the Studio. No toolchain change.

**Primary Dependencies**: existing `jsonschema` 0.58 (already in `crates/infra-schema` and
`crates/infra-ir`, no network or file resolution), `serde_json` in adapter crates only, SQLx
PostgreSQL, Axum. No new crate, no new service, no infrastructure dependency.

**Storage**: PostgreSQL. One additive column (`workflow_versions.classification_rules`) and one additive
table (`payload_reveal_grants`). No change to `payloads`, `run_events`, `runs` or the blob catalog.

**Testing**: domain unit and property tests; adapter tests of the walker over a fixture corpus; real
PostgreSQL integration and fault suites; REST contract tests against OpenAPI; five-SDK conformance for
the builder golden; Studio component tests and a real Chromium journey; the canary suite across every
boundary; a performance run. Each new suite is a registered target in `tests/Cargo.toml`.

**Target Platform**: the existing single-region Linux containers and local Docker Compose; the Studio in
current browsers.

**Project Type**: modular monolith with shared contracts, five SDKs, a CLI and a web Studio.

**Performance Goals**: bound and then measure. Per response: payload at most 256 KiB, carrier at most
64 KiB, at most 1,024 returned nodes, response at most 256 KiB, one cached validator per version and
carrier. Report p50/p95/p99, cache hit ratio, allocations and response size on a stated environment
(Task 016-053). No latency SLO is promised before the numbers exist.

**Constraints**: the domain imports no `serde_json`, Axum, SQLx or `jsonschema` (the walker is an
adapter behind a port); the error set is closed (`details.reason` only); no value, key or schema
fragment reaches a log, span, metric, audit record or error; `begin_safely` for every new transaction
(Architecture decision 0014); the API admission of Architecture decision 0027 is charged once; existing published versions disclose nothing;
secrets and credentials are never classified into the journal by this feature.

**Scale/Scope**: 8 user stories, 29 functional and 6 non-functional requirements, 10 success criteria,
one new endpoint family (1 disclosure, 3 grant operations) and three event reads whose response changes,
2 permissions, 5 audit actions, 1 column, 1 table, 5 error reasons, 7 problem codes, 2 diff codes.

## Constitution Check

These are design checks, not implementation approvals or test results.

| Principle | Before research | After design | Evidence / future gate |
|---|---|---|---|
| I - durable atomic transitions | Pass | Pass | The feature participates in no state transition, scheduling, timer, subscription or outbox write. Its own writes (grant plus audit, reveal read plus audit) are single transactions. `data-model.md` section 4; Task 016-029, Task 016-035, Task 016-036. |
| II - pure domain, inward dependencies | Pass | Pass | `Level`, `Audience` and the visibility function are pure domain; the walker and validator are adapter code in `crates/infra-schema` behind an application port; `scripts/check-architecture.py` stays green (`jsonschema` is not a domain dependency). No empty mapper: the HTTP body type is the one necessary wire boundary, as for inspection. Task 016-011, Task 016-054. |
| III - at-least-once effects | Pass (not applicable) | Pass (not applicable) | No external effect. A retried reveal audits again by design (`data-model.md` section 5). |
| IV - pinned, compatible | Pass | Pass | `classification_rules` pins the interpretation to the version; legacy is `0`; IR and OpenAPI changes are additive; five-SDK golden. Task 016-006, Task 016-008, Task 016-020, Task 016-042. |
| V - isolation of code, tenant and secrets | Pass | Pass | Tenant-scoped joins and composite foreign keys; opaque `404`; `secret` never returned; no oracle for callers without structure permission; classification is not the secret store (Decision 287). Task 016-025, Task 016-049, Task 016-051. |
| VI - observability and audit | Pass | Pass | Span, closed-label metrics, five audit actions, typed errors with remediation, canary across logs, spans and metrics. Task 016-030, Task 016-049. |
| VII - inbox/outbox | Pass | Pass | The feature neither writes the outbox nor consumes events, and does not change how events are admitted, deduplicated or dispatched. It restricts what the inbox and dead-letter reads return (User story 016-08, Decision 302): a read-side change with no effect on the transaction that stores an event. Task 016-057 to Task 016-064. |
| VIII - failure tested, contracts verified, honest | Pass | Pass | Crash before and after the audit commit, audit failure, duplicate reveal, grant revoked mid-flight, restart with an empty cache, concurrent publish; OpenAPI and IR schema compiled in CI; nothing ticked without evidence. Task 016-033, Task 016-050. |

**Governance gate**: no new ADR (Decision 290). Architecture decision 0033 is the decision. The owner answered the four product
questions on 2026-10-17 (P1 grant list, P2 restrict event values now, P3 restrictive readings, P4 audited
self-grant); the answers are an addendum to Architecture decision 0033's Consequences and rows of `docs/project/owner-decisions.md`.
A change of the audience table in Architecture decision 0033 would need a new ADR before it is built.

## Project Structure

### Documentation (this feature)

```text
docs/specs/016-payload-classification/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── analysis.md
├── contracts/
│   └── README.md
├── checklists/requirements.md
└── tasks.md
```

### Source code (where the work lands)

```text
crates/domain/src/classification.rs                  # new: Level, Audience, Visibility, ClassificationRules
crates/domain/src/identity.rs                        # PayloadReadInternal, PayloadRevealPii; Admin = ALL minus reveal
crates/domain/src/audit.rs                           # five actions, collapse rules
crates/domain/tests/{classification.rs,identity.rs}
crates/application/src/payload_disclosure.rs         # new: prepare/disclose use case, ports (store, projector)
crates/application/src/reveal_grants.rs              # new: grant use case and port
crates/application/src/{api_admission.rs,definitions.rs,diff.rs,events.rs,connectors.rs}   # events.rs, connectors.rs: US08
crates/infra-schema/src/classification.rs            # new: publication check, walker, projector, validator cache
crates/infra-ir/src/{classification_check.rs,schema.rs,convert.rs,lib.rs,diff.rs}
crates/infra-postgres/migrations/<timestamp>_payload_classification.{up,down}.sql
crates/infra-postgres/src/{payload_disclosure.rs,reveal_grants.rs,definitions.rs,events.rs,connectors.rs}   # events.rs, connectors.rs: US08
crates/infra-postgres/storage-classification.json    # the two new text columns
crates/api-http/src/routes/{payload_disclosure.rs,reveal_grants.rs,events.rs,connectors.rs}   # events.rs, connectors.rs: US08
crates/api-http/src/{error.rs,lib.rs,exec.rs,dto_gov.rs,dto_events.rs}
apps/cli/src/{workflow.rs,args.rs,reveal.rs}
frontend/apps/studio/src/features/runs/{PayloadDisclosure.tsx,NodePanel.tsx,RunDetailPage.tsx}
frontend/apps/studio/src/features/workflows/WorkflowSettings.tsx   # classification report
frontend/apps/studio/src/api/schema.d.ts             # generated from OpenAPI
sdks/{typescript,go,python,dotnet,java}/             # outputSchema setters, node outputSchema option
contracts/{workflow.schema.json,openapi.yaml}
tests/contract/payload-classification/               # IR corpus, OpenAPI, audience matrix, events
tests/{contract,integration,e2e}/events-webhooks-messaging/   # existing readers of event data updated for US08
tests/integration/payload-classification/            # real PostgreSQL
tests/fault/payload-classification/                  # crashes, audit failure, races
tests/e2e/payload-classification/                    # API + engine + CLI
tests/contract/sdk-conformance/scenarios/classification.json   # + expected/
tests/performance/payload-classification/            # + tests/performance/reports/payload-classification.md
frontend/e2e/tests/payload-disclosure.spec.ts
docs/runbooks/payload-classification.md              # new
docs/runbooks/events.md                              # US08: what GET events and dead letters return now
docs/reference/{workflow-document.md,api.md,cli.md}  # regenerated
```

The disclosure use case copies the *shape* of `crates/application/src/payloads.rs` (a `prepare` that
authorizes and resolves, a `disclose` that reads and audits) without sharing its types: the structural
projection has no value to carry and the new result has no use for its tree type except in the
`structure-only` arm, where it reuses `PayloadStructure` unchanged. The walker and the validator live in
one adapter crate so that publication (`infra-ir`) and runtime disclosure interpret an annotation with
the same code.

## Phase 0 - Research and decisions

`research.md` records the repository evidence, decisions D261-D290 and D302-D306, gaps G272-G293 and the owner's
answers of 2026-10-17 to the four product questions. Nothing blocks code on a product question any more.
What stays undecided (event field classification, dead-letter reveal on the list, retention, taint
tracking, a membership surface) is listed at the end of `research.md`.

## Phase 1 - Design and contracts

- `data-model.md`: types, tables, lifecycle, failure table, tenant boundary and the map from
  requirement to code.
- `contracts/README.md`: the exact IR keyword and carrier list, publication findings, OpenAPI
  operations and schemas, the audience matrix, audit actions and telemetry.
- `quickstart.md`: how to validate each story, separating what can run today (document checks) from
  suites that exist only once built.
- `tasks.md`: dependency-ordered tasks, tests before implementation.

## Phase 2 - Dependency-ordered implementation

1. **Foundations (blocks everything)**: contract schema and fixtures; domain `Level`, `Audience`,
   `Visibility`, permissions, audit actions; unit tests first.
2. **User story 016-01 (publication)**: walker and publication check in `infra-schema`/`infra-ir`; migration and
   publish path pinning `classification_rules`; `validate`, diff findings; OpenAPI problem codes.
3. **User story 016-02 + User story 016-04 core (disclosure of input and result)**: application use case, store, projector,
   endpoint, admission; the canary suite starts here and grows with each surface.
4. **User story 016-03 (reveal)**: grant table and resource, reveal path, audit; CLI grants (P1 decided: per-namespace list).
5. **User story 016-08 (event values)**: tests first, then the OpenAPI change, application, stores, routes; the
   repository's own readers of `data`, `body` and `headers` are updated with it. Depends on the grant
   table and the reveal path of step 4.
6. **User story 016-05 (step outputs)**: node-level `outputSchema` in the IR, codec and journal selector; SDK
   setters and golden.
7. **User story 016-06 (Studio)** and CLI `--values`.
8. **User story 016-07 (report)**: Studio settings panel, CLI validate report.
9. **Release gates**: fault suite, canary across all boundaries, benchmark, runbook, documentation,
   traceability, Architecture decision 0033 follow-up note. `source: "result"` ships when the G21 change is merged.

## Rollout, compatibility and rollback

The caller-specific receipt format remains inactive until every control plane and execution engine is upgraded and the operator
activates `caller-scoped-receipts-v1` under the mixed-version checks of
[Architecture decision 0162](../../adr/ADR-0162-caller-scoped-receipts-require-a-write-fence.md). The operator command requires
at least one live writer of each kind and every live writer compatible, then the database switches the write format in the same
transaction. The requirement cannot be removed while any caller-scoped receipt survives.
Before activation, upgraded writers store the authenticated subject with the original key. A different
subject gets a conflict independent of the input. After activation, the command scope includes the subject.
For Updates, the run or chain lock still serializes the revision check. The new addresses are
`RUN_CALLER:<subject>` and `CHAIN_CALLER:<subject>`. The address is already part of the primary key.
This preserves the old uniqueness rule without rebuilding either receipt table or index. A proven
owner can still retry a pre-activation command or Update. The new checks apply to incoming writes.
The expansion bounds lock and statement waits to two seconds. Run it with writers stopped.
The [validation migration](../../../crates/infra-postgres/migrations/20270223000100_caller_receipts_validate.up.sql)
then scans existing rows in a separate transaction with a two-second lock timeout. It releases the
expansion's exclusive locks before the scans and leaves the constraints enforced on new writes.

The runtime role reads through row security. Upgraded receipt transactions identify the format
locally while holding the epoch lock. An old process returning before its heartbeat cannot use a
legacy receipt to compare inputs. The marker distinguishes versions. It grants no identity or
permission. The [two-version test](../../../tests/integration/payload-classification/rolling_receipts.rs)
holds the old heartbeat behind a database lock through activation and a replay.

Only reset lookups read `run_resets`. Starts and signals use separate statements so that a lock on
pending resets cannot block either operation. Each lookup checks the actor and the receipt in one snapshot.

When a new process reads a receipt written by a previous release, a start receipt is replayed only
when the referenced run's `started_by` proves the caller. A pending reset receipt is replayed only when the referenced
register row proves the actor. An unowned legacy signal or chain-signal receipt is detected by tenant, old scope and
key without reading its request hash, then refused uniformly before a second effect. The signal receipt of a legacy
signal-with-start can be compared only after the start receipt proves the same caller; the two receipts and the run
were committed together. A paired `.served` marker distinguishes a legacy receipt written for a pre-existing
business-id holder; `started_by` does not prove who made that later request, so such a receipt is not replayed through
the legacy fallback. Keeping old rows is insufficient for rollback. A previous binary cannot locate a
new subject-specific scope.

The inbox records the authenticated subject of an API publisher in the admission
transaction. The key remains tenant, namespace, source and event id. Within the
deduplication window only that subject can detect a changed body. An API caller
whose subject differs, or whose event was stored by a previous writer without a
subject, receives the ordinary duplicate answer regardless of content. A trace
or an audit record cannot establish ownership. Webhooks and connectors retain
their source-specific comparisons.

Migration `20270222000000` adds a nullable column without a default or a new index.
It needs a short exclusive table lock and no rewrite. Older writers omit the
column. All API instances must be upgraded before relying on the new comparison
rule. The publisher expires with its inbox row. Downgrade refuses to discard
publisher evidence while any such row remains.

Expand first: the migration adds a defaulted `NOT NULL` column and a table, both ignored by the
previous release (an older engine never reads `classification_rules` and never touches the grant table).
Publish and disclosure ship together behind the same release; there is no feature flag because the
operation is additive and discloses nothing for a version without annotations. Rolling back the
application leaves the column and table in place (the migration's `down` removes them only on an
explicit down-migration, after which versions revert to disclosing nothing). No stored run, journal
event or payload is rewritten. Old Studios and clients keep working: they never call the new paths. The exception is the three event
reads of User story 016-08, whose response changes for every client that read the values (Gap 292); that change is
announced in the release notes and has no switch.

Immutable execution restoration uses the codec's `parse_stored` entry point, not publication
validation. Both share structural and executable conversion checks; only new publications apply
classification and carrier-schema authoring checks. Declared Query/Update snapshots use the same
stored-version distinction. Stored document bytes and classification pins are unchanged; disclosure
continues to fail closed independently. The frozen v0.1.0 IR contract accepts unknown schema
extensions, including annotations whose values are invalid under the new authoring rules.

## Risks and mitigations

| Risk | Mitigation / evidence required |
|---|---|
| A walker bug discloses a `pii` or `secret` value | The domain visibility function is pure and exhaustively tested; the walker only ever raises levels (`max`); the canary suite covers every level in values and keys, under `allOf`/`oneOf`/`$ref`, undeclared, truncated; property tests assert monotonicity (no child below its parent) |
| An evaluator and validator disagree about the shape | The validity gate runs first on the whole payload; any doubt (cycle, budget, unsupported) ends as structure only, never as a value |
| `jsonschema` 0.58 reacts to the unknown keyword | Task 016-013 proves the validation result is identical with and without annotations; fallback: compile a stripped copy |
| An annotated root makes every unannotated child public | `CLASSIFICATION_INHERITED_OPEN` warning, the report and the diff findings (Gap 286) |
| Restricting event values breaks clients that read `data`, `body` or `headers` (Gap 292) | Owner decision Decision 302; OpenAPI descriptions, API reference, runbook and release notes; the repository's own readers (contract and e2e suites) updated in Task 016-064; Studio, CLI and SDKs read none of them (checked) |
| Cost of compiling and validating per response | Bounds, cache, one admission charge; measured (Task 016-053); a request cannot exceed 256 KiB of payload and 64 KiB of schema |
| Reveal audit records grow without bound | They are bounded by the namespace API bucket (Architecture decision 0027) and the number of holders; the audit retention of feature 009 applies |
| A grant outlives a demotion or a removed member | The grant row cascades with the membership, a trigger removes the subject's grants when the role changes (Decision 663), and the effective check also requires `payload:read-internal` at read time |
| A published document is read differently by a later release | `classification_rules` pins the interpreter; version 1 is never reinterpreted |
| Studio or CLI echo a revealed value into a store, log or clipboard history | No persistence, abort and clear on change, the CLI prints to stdout only, control characters neutralised; Studio storage assertions in the Chromium journey |
| Dependency on unmerged branches (run result; 014) | Recorded in the spec; `source: "result"` is its own task gated on G21; nothing links to files absent from this branch |

## Complexity Tracking

| Item | Why it is needed | Simpler alternative rejected |
|---|---|---|
| A grant table outside the role-to-permission matrix | Architecture decision 0033 requires `payload:reveal-pii` to be granted explicitly while the roles stay six; G39's pattern for narrower control is a list at the resource | Granting it by role (not explicit), a seventh role (breaks one role per membership), a tenant-wide flag (wider than needed); the owner chose the list on 2026-10-17 |
| `workflow_versions.classification_rules` | Makes "immutable with the version" true of the interpretation, not only of the document | Storing nothing (a later release reinterprets old versions); a derived index per version (a second artifact to keep consistent) |
| A second payload operation beside `payload-inspections` | Different audience, different response, different policy; the old one must not change | Changing the old response (breaks clients); a policy switch on one operation (two shapes under one id) |
| A per-process validator cache | Compiling a 64 KiB schema per request dominates the cost | Compile per request (simple, expensive); a shared cache (needs invalidation the immutable version removes) |
| Projection computed inside the read transaction | The audit record has to describe what the answer contains and must precede the bytes | Audit before knowing the content (records a reveal that returned no `pii`); project after commit (the audit would not precede the decision) |
