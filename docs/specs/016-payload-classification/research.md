---
title: "Research: per-field payload classification"
type: record
area: specs
date: 2026-10-17
---

# Research: per-field payload classification

**Date**: 2026-10-16. The direction is decided by Architecture decision 0033 (owner decision of 2026-10-16). This file
records what the repository was found to contain, the design Decision 261 onward that fill the points
Architecture decision 0033 leaves to the specification, the Gap 272 onward, and the owner's answers of 2026-10-17 to the
four product questions P1 to P4 (Decision 275, Decision 302 to Decision 306, Decision 265). Nothing here is implemented. No new ADR is
proposed (see Decision 290).

**Numbering.** Feature 014 took Decision 291 to Decision 301 on `feature/workflow-primitives`, so the decisions of the
owner's answers of 2026-10-17 are Decision 302 to Decision 306 (they were first written as Decision 291 to Decision 295). The decisions of
this feature are Decision 261 to Decision 290 and Decision 302 to Decision 306; the gaps are Gap 272 to Gap 293. Next free: Decision 307 and Gap 294.

## Baseline verified in this repository

| Evidence | Consequence for 016 |
|---|---|
| `contracts/workflow.schema.json`: root `inputSchema` and `outputSchema` are `{"type": "object"}`; node schemas (`activity`, `script`, `waitEvent`, `child`, ...) have **no** `outputSchema`; `base` has `additionalProperties: true` | The only schemas that exist for values are the two workflow ones. Step outputs have no carrier, so node-level `outputSchema` is new IR (Decision 262). Unknown node keys are tolerated and ignored by an older engine. |
| `crates/infra-ir/src/{schema.rs,convert.rs,lib.rs}`: the codec validates the document against the embedded schema, converts to the domain, compiles expressions, canonicalises and hashes; `canonical_json` keeps the whole document | An annotation survives into the stored `document` and its digest without domain changes; the codec is where publication checks go. |
| `crates/infra-schema/src/lib.rs`: `compile` (no network, no file, linear-time `pattern`), `validate` returns `"{path} breaks {rule}"` only, `Schemas: RunInputChecker` | The schema machinery and its non-echoing discipline exist; the walker belongs here, and `iter_errors` text (which repeats instance values) must not be used on instance data. |
| `crates/application/src/runs.rs`, `blobs.rs`: `RunInputChecker` runs only for a claim-check descriptor; an inline run input is not validated against `inputSchema` at start | Inputs are not guaranteed to match their schema; the validity gate must run at disclosure (Decision 269, Gap 273). |
| `crates/application/src/payloads.rs`, `crates/infra-postgres/src/payload_inspection.rs`, `crates/api-http/src/routes/payload_inspection.rs`, `crates/infra-ir/src/payload_projection.rs` | The model for the new operation: closed selector, `prepare`/`inspect` split, one transaction for read plus audit, bytes only after commit, external payloads by catalog provenance only, bounded projection. |
| `crates/infra-postgres/src/execution.rs` (event insert): `payload_digest` is set only for `StepCompleted`, `WaitSatisfied`, `ReconciliationConcluded` | These are the journal events a `journal` selector can disclose; step *inputs* are not retained as payloads. |
| `crates/domain/src/identity.rs`: `Permission::ALL` has 36 entries and **is** the Admin role; `Role` has six variants; `RunPayloadInspect` is held by Operator and Admin; `Principal` has one role; `memberships` has one row per `(tenant, subject)` | Adding a permission to `ALL` would silently grant it to Admin (Decision 276). A pii grant cannot be a second role. |
| `crates/application/src/api_admission.rs`: `ApiOperation::PayloadInspect => [RunRead, RunPayloadInspect]` | The admission class for the new operation (`PayloadDisclose => [RunRead]`). |
| `crates/domain/src/audit.rs`: `PayloadInspected`/`PayloadInspectionDenied`, `collapses_repeats`, `repeat_window` 300 s | The audit pattern to reuse; pii reveals deliberately do not collapse (Decision 277). |
| `docs/runbooks/control-plane.md` section 8 and `apps/control-plane`: memberships are created by `provision-tenant` and `seed-dev` only; there is no membership REST or CLI | A per-membership flag needs a new management surface exactly as a grant list does (P1). |
| `openapi.yaml` `getInboxEvent` returns `data`; `listConnectorDeadLetters` returns `body` and `headers`; both need only `event:read` (viewer holds it); `dto_events.rs` `EventBody`, `DeadLetterBody` | **Existing value disclosure** that contradicts the premise of Architecture decision 0033 (Gap 272); restricted by Decision 302. |
| `openapi.yaml` `JournalEvent.payloadRef`: "SHA-256 of the output payload" visible to `run:read` | A plain digest of a guessable payload confirms a guess, whatever its level (Gap 275). |
| `openapi.yaml` `Error.code` is a closed set of ten; refinements are `details.reason`; `DefinitionProblem.code` is the refinement for `validate`; `crates/api-http/src/error.rs` `definition_details` | The reasons and codes of Decision 272/D273 follow these mechanisms. |
| `sdks/*`: all five builders take `inputSchema` as a free-form map; Go and Python have `outputSchema`, TypeScript, Java and C# do not; none has a node-level `outputSchema`; no SDK client method for `payload-inspections` | SDK work is the missing setters plus one shared golden; helpers are unnecessary (Decision 284). |
| `apps/cli/src/workflow.rs` `inspect_run`: prints status, journal and attempts, "No payload is shown" | The CLI extension point (Decision 286). |
| `frontend/apps/studio/src/features/runs/{PayloadInspection.tsx,NodePanel.tsx,RunDetailPage.tsx}`; `frontend/e2e/tests/payload-inspection.spec.ts`; `tests/e2e/workflow-studio/payload_inspection.rs` | The Studio extension point and the canary test models. |
| `crates/telemetry/src/redact.rs` | A scrubber exists; it is defense in depth, not the policy (Architecture decision 0028). |
| Branch state: this worktree is cut from `bugfix/owner-decisions`. `runs.result_digest` (migration `20261110000000`) is on `bugfix/run-result`; Architecture decision 0030/0031/0032 and feature 014 are on `feature/workflow-primitives` | Dependencies are recorded in the spec; links to files that are not on this branch are avoided. |

## Decisions

### Decision 261 — The annotation is the JSON Schema keyword `x-sagat-classification`

**Decision**: one string-valued keyword, `x-sagat-classification`, with the four levels. **Rationale**:
JSON Schema 2020-12 treats unknown keywords as annotations; an `x-` prefix cannot collide with a
future standard keyword; `sagat` avoids collisions with other tools that read `x-classification`.
**Alternatives**: a bare `classification` (could collide with a future vocabulary); a custom
`$vocabulary` meta-schema (heavy, and the `jsonschema` crate would need the vocabulary to be
declared); a side map `{pointer: level}` next to the schema (drifts from the schema it describes,
needs pointer maintenance on edit, and is invisible to a schema author's tools). **Risk**: that
`jsonschema` 0.58 rejects or reacts to an unknown keyword; Task 016-013 proves it does not, and the
fallback is to compile a copy with the annotation removed.

### Decision 262 — Carriers: the two workflow schemas plus an optional node `outputSchema`

**Decision**: read the annotation in `inputSchema`, `outputSchema`, and a new optional `outputSchema`
on `activity`, `script`, `waitEvent` and `child` nodes. **Rationale**: Architecture decision 0033 says "the JSON Schema of
a value in the workflow IR", but the IR has schemas only for the run input and the (now stored) run
result. Without a node schema the only step output a reader could disclose would be none, so the
step-output story (User story 016-05) needs the new key. It is additive and ignored by an older engine.
**Alternatives**: workflow-level carriers only (smaller; User story 016-05 would be cut and operators could still
read input and result; this is the cheapest cut if the owner wants one); a separate `classification`
document per workflow (a second pinned artifact, more machinery); infer a schema from the value (the
`infer` function in `infra-schema` exists for scripts; inference cannot decide a level). Node `inputSchema`
is not added: a step input is not retained as a payload, so there is nothing to disclose.

### Decision 263 — Annotations outside the carriers are rejected

**Decision**: an annotation in declared state, a Query or Update schema, `humanApproval.formSchema` or
anywhere else is a publication error (`CLASSIFICATION_NOT_APPLICABLE`). **Rationale**: Architecture decision 0031 discloses
a declared operation result by its own explicit policy and this feature leaves it unchanged; silently
accepting an annotation there would let an author believe a `pii` or `secret` mark protects a result that
is disclosed anyway. **Alternatives**: accept and ignore (false assurance); interpret it for operation
results (changes Architecture decision 0031, which this feature must not do).

### Decision 264 — Levels, order and inheritance exactly as Architecture decision 0033, with the root default made explicit

**Decision**: order `public < internal < pii < secret`; an annotated node sets the level of what it
governs; an unannotated declared node inherits its parent; the root of a carrier with no annotation is
`pii`. **Consequence made visible**: because an unannotated child inherits, putting `public` on a root
makes every unannotated declared child `public`. That is what Architecture decision 0033 point 1 says; the mitigation is
the `validate` report and the `CLASSIFICATION_INHERITED_OPEN` warning (User story 016-07), not a different rule.
**Alternative**: annotation applies to the node only and every unannotated node is `pii` (safer by
default, but contradicts point 1 and forces an annotation on every leaf).

### Decision 265 — A value no schema declares is at least `pii` (decided by the owner, 2026-10-17, P3)

**Decision**: an undeclared property, an item no `prefixItems`/`items` governs, and anything under an
unsupported keyword has effective level `max(inherited, pii)`. **Rationale**: "nothing is disclosed by
omission" (Architecture decision 0033 point 2). A producer that adds `ssn` to a `public` object whose schema allows
additional properties must not publish it. **Deviation**: a literal reading of point 1 ("applies to
everything under it") would make the extra property `public`. The stricter rule changes no declared
case and is invisible to a closed schema (`additionalProperties: false`), which the examples use. An
author who wants an open map public annotates `additionalProperties` with `public`. **Alternative**:
literal inheritance (simpler to explain, leaks undeclared data). The owner confirmed the restrictive
reading on 2026-10-17, together with its companion: a carrier with no annotation is `pii` throughout
(a reveal holder sees it) and a payload with no carrier at all is structure only for everyone (Decision 269).

### Decision 266 — The strictest annotation among all governing subschemas wins; no branch is chosen by the data

**Decision**: for `allOf`, `anyOf`, `oneOf` and `$ref`, the effective level at a location is the
maximum over every subschema that could govern it. **Rationale**: it is deterministic, it needs no
evaluation of which branch matched (which would make the level depend on the value), and it can only
err toward hiding. **Alternative**: evaluate the matching branch (value-dependent levels; cost; a
mismatch between validator and walker becomes a leak).

### Decision 267 — A closed set of supported keywords; an annotation under any other applicator is refused

**Decision**: the walker interprets `type`, `properties`, `additionalProperties`, `items`,
`prefixItems`, `$ref` (inside the carrier), `$defs`, `allOf`, `anyOf`, `oneOf`. An annotation under
`patternProperties`, `if`/`then`/`else`, `dependentSchemas`, `contains`, `propertyNames`, `not`,
`unevaluated*` or `$dynamicRef` is `CLASSIFICATION_UNSUPPORTED_KEYWORD`. **Rationale**: a keyword the
walker does not understand cannot be trusted to place the annotation on the right instance location;
refusing is the only way not to guess. Values that only such a keyword governs are undeclared (Decision 265),
so they are `pii`. **Alternative**: support `patternProperties` now (needs regex evaluation per key;
the linear-time engine makes it possible; deferred, not forbidden, and recorded as a candidate for
classification rules version 2).

### Decision 268 — A declared descendant that is looser than its parent is a publication error, inline or through `$ref`

**Decision**: `CLASSIFICATION_LOOSENED` is an error everywhere, including for a `$defs` entry annotated
`public` that is used under a `pii` parent; the evaluator also clamps with `max`. **Rationale**: one
simple rule an author can predict; a shared definition annotated at its definition cannot be used in a
stricter context, so authors annotate at the use site and leave shared definitions unmarked (they then
inherit). **Alternative**: error for inline only and clamp silently through `$ref` (hides a surprising
result; rejected). An unmarked root counts as `pii` for this rule, so a `public` child under an
unmarked root is refused with a message that names the root.

### Decision 269 — Disclosure is gated by the validity of the whole payload against its pinned carrier

**Decision**: compile the carrier, call `is_valid` on the parsed instance; only then walk and project.
Otherwise `structure-only` for a caller with `run:payload:inspect`, `unavailable/NOT_DISCLOSABLE` for
the rest, with the reasons of the contract. **Rationale**: Architecture decision 0033 point 5; a payload that does not
match its schema cannot be classified field by field, and an inline run input is not validated at start
(Gap 273), so mismatches will happen. `is_valid` produces no message, so nothing about the instance is
echoed. The `NOT_DISCLOSABLE` answer is the same for invalid, schema-less and legacy, so it is not an
oracle for a caller who may not see structure. **Alternative**: disclose the valid parts (the walk cannot
trust positions in an invalid value); fail with an error (an error body is a channel).

### Decision 270 — The interpretation is pinned with the version: `workflow_versions.classification_rules`

**Decision**: store a small integer with each published version; `0` for every earlier version
(annotations are not read), `1` for the rules of this document. **Rationale**: Architecture decision 0033 point 4 says
the classification is immutable with the version. The *document* is immutable, but the *code that
interprets it* is not; a later release that supports `patternProperties` would change what version 1's
annotations mean. Pinning the rules version makes "immutable" true of the meaning. It also makes the
legacy guarantee exact: version 0 reads nothing, even for a document that happens to contain the key.
**Alternatives**: nothing (silent reinterpretation); store a computed effective-level index per version
at publish (fast, but a second artifact to keep consistent with the document, and the runtime still needs
an interpreter for the instance walk); put the rules in `apiVersion` (Architecture decision 0032 forbids a new public
revision for additive changes).

### Decision 271 — A new operation, `payload-disclosures`, not a change to `payload-inspections`

**Decision**: add `POST /runs/{runId}/payload-disclosures` with policy `classified-v1`; leave
`payload-inspections` and its `structure-only-v1` response as they are. **Rationale**: Architecture decision 0028 says a
later disclosure policy requires a new decision (Architecture decision 0033) and tests, and the existing endpoint's
audience is Admin and Operator by `run:payload:inspect`; the new one has a different audience (viewer for
`public`) and a different response. Changing the old response would break the Studio and any client.
**Alternative**: a `policy` field on the old endpoint (two shapes behind one operation id; a client
that does not send it must keep today's answer, so the new behaviour is opt-in either way).

### Decision 272 — Result states are not errors; there are five error reasons

**Decision**: `kind` and `reason` values in a `200` answer describe the payload; errors are
`PII_REVEAL_NOT_GRANTED` (403), `CLASSIFICATION` (422 on publish) and, for the grants,
`UNKNOWN_SUBJECT`, `ROLE_CANNOT_REVEAL` (Decision 274) and `GRANT_LIMIT`. All in `details.reason` over the
closed `Error.code`.
**Rationale**: the `Error.code` set is closed; Architecture decision 0028 draws the same line ("result states, not error
codes").

### Decision 273 — A reveal is a deliberate act: it needs `reveal: ["pii"]`, not only a grant

**Decision**: a holder of the grant who does not send `reveal` gets no `pii` value (an inspector sees
the node withheld with `REVEAL_NOT_REQUESTED`) and no reveal is audited. **Rationale**: the audit then records an intentional
act, not every view of a run by someone who happens to hold the right; the Studio asks for confirmation
once per view. **Alternative**: reveal whenever permitted (simpler call, audit noise and accidental
exposure, and `pii` values in every view of the holder).

### Decision 274 — Permissions: `payload:read-internal` for three roles, `payload:reveal-pii` for none; a reveal also needs read-internal

**Decision**: `payload:read-internal` goes to `developer`, `operator`, `admin` (the audience Architecture decision 0033
names, expressed in the existing role-to-permission table, not by testing role names). `pii` needs a
reveal grant **and** `payload:read-internal`, so that a principal never sees a stricter level than a
looser one; granting to a subject whose role lacks it is refused (`ROLE_CANNOT_REVEAL`) and a later
demotion makes the grant inert. **Alternative**: let a grant alone suffice (a `viewer` could then see
`pii` and not `internal`, which breaks the nesting argument of Requirement 016-009).

### Decision 275 — The grant is a per-namespace list (decided by the owner, 2026-10-17, P1)

**Decision**: `payload_reveal_grants(tenant, namespace, subject)`, managed through
`membership:manage`, REST and CLI. **Rationale**: it follows G39's own answer to "no custom roles"
(resource-level control where the resource is: worker bindings, a secret's access list, the pools of
owner decision 9), limits the reach to a namespace (and so to an environment: dev, staging, prod),
leaves `Principal` and the six roles untouched, is revoked by deleting the membership
(cascade), and each change is audited. The cost is one table, three endpoints and a CLI command.
**Alternatives** rejected by the owner: a tenant-wide flag on the membership, adding the permission to
`admin`, a seventh role (see P1 below).

### Decision 276 — Admin does not hold `payload:reveal-pii`; `Permission::ALL` stops defining Admin

**Decision**: `Role::Admin` becomes `ALL` minus `PayloadRevealPii`, through an explicit constant with a
test that compares it to `ALL`. **Rationale**: Architecture decision 0033 says "granted explicitly"; the current
`Admin => &Permission::ALL` would grant it by default. G49 says an administrator is trusted with secrets,
but trust in an administrator is not the owner's wording for personal data.

### Decision 277 — Audit model

**Decision**: every `pii` reveal is audited, never collapsed, in the read's transaction, before bytes
return; a disclosure that returns an `internal` value is audited with a 300 s collapse (as Architecture decision 0028);
a `public`-only disclosure is counted by metric, not audited per request; a refused reveal is a
best-effort denial record; grants and revocations are audited with their change. **Rationale**: Architecture decision 0033
point 3 requires the `pii` audit; `internal` follows Architecture decision 0028/0031 practice for sensitive reads; `public`
reads by every viewer would dominate the trail. The unbounded growth of reveal records is bounded by the
namespace API bucket of Architecture decision 0027 and by the number of holders. **Alternative**: audit every disclosure
(trail growth); audit only `pii` (no trace of who read internal values).

### Decision 278 — What a caller learns about what they may not see

**Decision**: callers without `run:payload:inspect` get nodes omitted and a `childCount` of what they
received; holders get typed `withheld` nodes (type and level, no value) and the true count. A `secret` is
omitted for a caller without that permission, withheld (reason `SECRET`) for one who holds it, and its
value is shown to nobody (Decision 662). **Rationale**: Architecture decision 0028 treats structure as sensitive metadata
behind its own permission; the new operation must not hand it to a viewer by another route.

### Decision 279 — Names: a declared property name is schema text; an undeclared key is data

**Decision**: a child declared in `properties` carries its name whenever the child is returned (a value,
a container, or a withheld node shown to an inspector); an undeclared key carries its name only when its
value is disclosed. **Rationale**: declared names are in the published document that `definition:read`
holders (viewers included) already see; undeclared keys are data (an email address as a map key) and
follow their value's level.

### Decision 280 — Bounds of a disclosure

**Decision**: payload 256 KiB, schema 64 KiB, schema nesting 32, `$ref` expansions 1,000, response depth
16, 1,024 nodes, 128 children, strings cut at 4 KiB, 128 KiB of disclosed string bytes, response 256 KiB,
request 1 KiB. **Rationale**: the 256 KiB and 1 KiB limits are Architecture decision 0028's; the other values are design
choices larger than the structural projection's (256 nodes, 32 children) because values are what the
operator came for, still bounded so that the response is a fixed worst case. They are measured by
Task 016-053 and may be lowered; they are not promises.

### Decision 281 — Compiled carriers are cached per process, keyed by the immutable version

**Decision**: LRU of 256 entries or 16 MiB of schema bytes, key `(workflow_version_id, carrier)`.
**Rationale**: compiling a 64 KiB schema per request is the dominant cost; the version is immutable and
content-addressed (`document` digest), so a cached validator can never be stale and a restart only costs
a recompile. **Alternative**: compile every request (simple, predictable, expensive under a loop of
requests); a shared cache across processes (not needed, and a cross-process invalidation problem that the
immutability removes).

### Decision 282 — Telemetry shape

**Decision**: the metrics, span and logs of `contracts/README.md` section 4; labels from closed sets
(`outcome`, `level`, `op`); tenant, run, node, subject, key and value never in a label, a log field or an
audit record. **Rationale**: constitution VI and Architecture decision 0028.

### Decision 283 — No taint tracking

**Decision**: the classification of a value copied by an expression, into a child input or into a result
is whatever the receiving carrier says. **Rationale**: tracking flow through the bounded expression
evaluator, child inputs and results is a research problem; Architecture decision 0033 puts the decision with the author.
**Mitigation**: the `validate` report, the diff attention findings and review (Gap 276).

G21 integration clarification: a parent receives a child's retained result in `child.finished`.
That journal selector uses the exact parent `child` node's output schema and persisted scope;
the child's own input/result selectors use its own pinned workflow version. Event names do not
broaden the carrier set: `child.finished` on an activity, wait or database node is ineligible.

### Decision 284 — SDK scope: setters and one golden, no helper

**Decision**: add `outputSchema` to the TypeScript, Java and C# builders and a node-level
`outputSchema` option to all five; add one shared conformance scenario that builds a classified workflow
in each language and compares canonical bytes; add no `classify()` helper or level constant.
**Rationale**: the annotation is a key in a free-form map every builder already accepts; a helper would
be five implementations and five test sets (AGENTS.md rule 8) for a string constant. **Alternative**:
typed constants per language (sugar; can follow in a minor release without a contract change).

### Decision 285 — Studio scope

**Decision**: values in the run view, an explicit reveal action, the classification report on the
workflow settings panel; no grants screen. **Rationale**: the grants resource is an administrator task
that REST and the CLI cover; the Studio screen can follow as a separate delivery (Gap 280).

### Decision 286 — CLI scope

**Decision**: `sagat workflow inspect <RUN> --values [--reveal-pii] [--sequence N]`,
`sagat workflow validate` prints the report, `sagat namespace reveal-grants list|grant|revoke`.
Control and bidirectional characters in values are neutralised (as `one_line` does for existing output).

### Decision 287 — `secret` limits disclosure; it is not the secret store

**Decision**: a `secret`-classified field is stored like any payload value and never disclosed.
**Rationale**: the workflow needs the value to run. Credentials must still use platform secrets (feature
009), which never enter the journal; the `secret_in_output` check that fails a step whose output repeats
a secret it was given is unchanged. Encryption of payload content at rest is out of scope (Gap 279).

### Decision 288 — The run result selector waits for G21

**Decision**: `source: "result"` is implemented after the `bugfix/run-result` change merges; until
then the other selectors ship. **Rationale**: `runs.result_digest` does not exist on this branch.

### Decision 289 — Compatibility by construction

**Decision**: rules version `0` for every existing version; additive IR and OpenAPI; the old endpoint,
Studio and clients unchanged; the migration is additive and reversible (`down` drops the column and the
table). A document published with annotations to an engine that lacks this feature discloses nothing
(safe direction).

### Decision 290 — No Architecture decision 0034

**Decision**: Architecture decision 0033 is the decision and this set fills the points it assigns to the specification
(annotation name, grant mechanism, schema carriers). The owner's answers of 2026-10-17 are recorded as an
addendum to Architecture decision 0033's Consequences (the grant mechanism and the interim restriction of event values).
A new ADR would be needed only if the owner chose to change the audience table of Architecture decision 0033 or to bring
events under field classification by a mechanism other than a schema carrier.

### Decision 302 — Event values are restricted now, before event schemas exist (owner decision P2, 2026-10-17)

**Decision**: in this increment `getInboxEvent` `data` and connector dead-letter `body` and `headers` stop
being returned to plain `event:read` holders. They require the reveal grant (`payload:reveal-pii` in the
namespace, with `payload:read-internal` and `event:read`); everyone else receives size and structure.
Field-by-field classification of events stays for when event type schemas exist (Gap 282); until then the
data of an event is `pii` as a whole. **Rationale**: the inbox was the one surface that returned values to
every viewer, which is the situation Architecture decision 0033 set out to end; waiting for a schema registry would leave
that open for as long as the registry takes. **Alternatives** rejected by the owner: leave it and record
the exception; restrict it to a plain permission with no classification; classify through a consuming
`waitEvent` or trigger. **Consequence**: a breaking change for every reader of those fields (Requirement 016-028,
Gap 292).

### Decision 303 — Shape of the event answer: conditional `data`, structure for everyone else, explicit `reveal=pii`

**Decision**: `getInboxEvent` keeps its metadata and gains `dataDisclosure` (`revealed` or
`structure-only`), `dataSizeBytes` and, when structure-only, `dataStructure` (the Architecture decision 0028
`PayloadStructure`, same bounds, no key and no scalar). `data` is present only when revealed, so it leaves
`required`. The reveal is a deliberate act, as for runs (Decision 273): the query flag `reveal=pii` on the GET,
audited, `Cache-Control: private, no-store`. The structure goes to every `event:read` holder, because the
owner asked that everyone else gets structure only and because viewers saw the whole value before. This
differs from run payloads, where structure needs `run:payload:inspect` (Decision 278); the difference is recorded
as Gap 293. **Alternatives**: `data: null` with a flag (keeps the field in `required` but a client that
reads `data.amount` fails either way); a new sub-resource for the data (leaves the old GET with a smaller
shape and an extra call; kept as a later option); structure behind a new permission (a second break for
no gain).

### Decision 304 — Dead letters: the single resource reveals, the list never does (decided 2026-10-17)

**Decision**: `getConnectorDeadLetter` with `reveal=pii` (and the grant) returns `body` and `headers`; the
single resource without it, and every item of `listConnectorDeadLetters`, return `bodyDisclosure:
"structure-only"`, `bodySizeBytes`, `bodyStructure` (the structure of a bounded JSON body, otherwise
`{"kind": "opaque"}`) and `headerCount` (no header name, no value). The list ignores `reveal`.
**Rationale**: a page of 200 letters of up to 64 KiB would be a 12.8 MiB audited response, and one audit
record per page would not say which letters were read; the single resource gives one record per letter
(`dead-letter:<id>`). A dead letter exists because the message was not an event, so its body is often not
JSON, which is why `opaque` exists. **Alternative**: reveal on the list with a smaller page (more code,
less precise audit. The coordinator accepted this on 2026-10-17 as a technical security choice consistent
with the owner's intent (each reveal has its own audit record), so it is decided.

### Decision 305 — The event restriction reuses the grant, the permissions, the reason and the audit action

**Decision**: no new table, permission, `Error.code` or `details.reason`: the check is `event:read`
plus `payload:read-internal` plus the grant of the event's own namespace (the connector's for a dead
letter), a refusal is `403 PII_REVEAL_NOT_GRANTED`, the audit action is `payload.pii_revealed` with
`ResourceType::Event` (id `source/event id`) or `ResourceType::Connector`, never collapsed, written in the
transaction that reads the payload. The structure uses the existing `PayloadProjector` port and
`JsonPayloadProjector`. A `viewer` therefore cannot reveal event data even with a grant (the grant is
refused for that role, Decision 274). **Rationale**: one reveal concept across runs and events; the grants, the
CLI and the audit trail do not learn a second one.

### Decision 306 — An administrator may grant the reveal permission to themselves, audited (owner decision P4, 2026-10-17)

**Decision**: the grant operation does not exclude the caller as the subject; the record is the same
`payload.reveal_granted` with the actor and the subject visible. **Rationale**: a tenant with one
administrator would otherwise be unable to reveal anything (members other than the bootstrap
administrator cannot even be created, Gap 290), and G49 already treats a tenant administrator as trusted.
**Alternative** rejected: four-eyes (a second person must grant), with a lockout risk for small tenants.

## Gaps

| # | Gap | Treatment | Status |
|---|---|---|---|
| Gap 272 | **The event inbox and dead letters disclosed values before this feature.** `getInboxEvent` returned `data` and `listConnectorDeadLetters` returned `body` and `headers` to any `event:read` holder, viewers included, against Architecture decision 0033's premise. | Restricted in this increment by Decision 302 to Decision 305 (User story 016-08): values need the reveal grant, everyone else gets structure. Field classification of events remains open (Gap 282). | Resolved by restriction (owner decision P2, 2026-10-17); classification open
| Gap 273 | An inline run input is not validated against `inputSchema` at start (only a claim-check descriptor is). | Disclosure validates at read (Decision 269); non-conforming inputs show as structure only. Start-time validation is a separate behaviour change. | Open |
| Gap 274 | Until an author adds an `outputSchema` to a node, its output cannot be disclosed. | Adoption: `validate` reports activities without one as informational in the Studio panel; no default schema. | Accepted |
| Gap 275 | `JournalEvent.payloadRef` is a plain SHA-256 of the payload, readable by any `run:read` holder; a guessable payload (even a `secret` one) can be confirmed by hashing a guess. | Not changed: the digest is the payload's content identity (Architecture decision 0002, Architecture decision 0023). Options if the owner wants it closed: expose an HMAC under a per-tenant key (breaks equality across tenants, which is fine, and any client comparing digests), or hide the field for viewers. | Closed by bugfix Task 016-066 (Gap 665, Decision 016-001): the journal read returns the place of the payload, never a digest. |
| Gap 276 | No taint tracking across expressions, child inputs and results (Decision 283). | Documented; mitigated by report and review. | Accepted |
| Gap 277 | External (blob) payload values are not disclosed. | `external/EXTERNAL_CONTENT_NOT_INSPECTED`, as Architecture decision 0028. Reading a blob for disclosure needs a size policy and a streaming validator. | Open |
| Gap 278 | Script execution logs (`ExecutionBody.log`, readable with `script:read`) and script test-run input/result are author-controlled text and test data, outside classification. | Documented boundary; log quotas are Architecture decision 0027's. | Accepted |
| Gap 279 | A `secret` field is stored in `payloads` like any value; no encryption at rest of payload content. | Documented (Decision 287); disk and backup encryption are deployment concerns of feature 010. | Accepted |
| Gap 280 | No Studio screen for reveal grants. | REST and CLI only (Decision 285). | Open |
| Gap 281 | No SDK REST-client method for the disclosure or the grants. | Out of scope; the five builders get the schema setters only (Decision 284). | Open |
| Gap 282 | No event type schema registry, so no carrier for inbox data (the next step after Gap 272, which the restriction of Decision 302 stands in for). | Candidate design: a namespace-level `event-types` resource with a schema, pinned by digest on each event. Not designed here. | Open |
| Gap 283 | Retention and deletion per customer or regulator. | Out of scope (Architecture decision 0033 point 6); the default tier's retention applies. | Out of scope |
| Gap 284 | Erasure of personal data on request (a deletion path that keeps the journal's integrity). | Not designed; the append-only journal and content addressing make it a feature of its own. | Open |
| Gap 285 | A generic reader of declared state (feature 014) would need its carrier classified; the 014 state schema rejects annotations now (Decision 263). | Revisit if 014 adds a generic reader. | Open |
| Gap 286 | An unannotated declared child under an annotated `public` root is `public` (Decision 264). | `CLASSIFICATION_INHERITED_OPEN` warning and the report. | Accepted, mitigated |
| Gap 287 | The bounds of Decision 280 and the cache sizes are design values with no measurement. | Task 016-053 measures and may lower them. | Open |
| Gap 288 | `AuthContext.role` in OpenAPI lists four roles while the code has six (`worker`, `runner`); feature 009 research G39 says "five". Pre-existing drift. | Not corrected here beyond the permissions text; noted so a later documentation pass fixes it. | Open |
| Gap 289 | `Run.correlationId`, `startedBy` and `Cause.code` are metadata fields a caller or worker can fill; they are not payload values and are not classified. | Unchanged; callers are told not to put personal data there (runbook). | Accepted |
| Gap 290 | There is no supported way to add a member other than the bootstrap administrator: `provision-tenant` and `seed-dev` create one, the REST API has no membership resource and the control-plane CLI has no add-member command (feature 013 says "an administrator adds members" without a mechanism). | Not built here. Grants (P1 option A) and the role matrix presuppose members; tests insert them through `tests/support`. A membership management surface is a separate decision (013 or a 009 follow-up). | Open |
| Gap 291 | Event data has no classification carrier, so a reveal of an event returns all of it, including content that is `secret` in the sender's eyes; a dead-letter body is revealed as text. | Accepted until event type schemas exist (Gap 282); the runbook says so. | Accepted |
| Gap 292 | The restriction of event values breaks every client that read `data`, `body` or `headers` as a plain `event:read` holder (Studio does not: no screen reads them; SDKs have no event-read method; the e2e and contract suites that read them are updated in Task 016-064). There is no transitional switch. | Release notes, API reference, runbook and OpenAPI descriptions (Requirement 016-028); clients take the grant and send `reveal=pii`. | Accepted by the owner (P2) |
| Gap 293 | The structure of event data goes to every `event:read` holder, unlike run payloads, where structure needs `run:payload:inspect` (Decision 278). | Owner wording ("everyone else gets structure only"); a viewer saw the full value before, so the structure is a reduction. Revisit if events get a structure permission. | Accepted |

## Product decisions answered 2026-10-17

The owner answered the four questions on 2026-10-17 (recorded in `docs/project/owner-decisions.md`, section
2026-10-17). The options that were weighed are kept so that the reasons stay readable.

| # | Question | Answer | D-id |
|---|---|---|---|
| P1 | How is `payload:reveal-pii` granted while the built-in roles stay six? | A **per-namespace grant list** managed by administrators (worker-binding and secret-access-list precedent); grants and revocations are audited. Rejected: a tenant-wide flag on the membership (reach is the whole tenant, and it needs a membership management surface that does not exist), adding it to `admin` (not explicit), a seventh role (breaks one role per membership). | Decision 275 |
| P2 | What happens to the event inbox `data` and the connector dead-letter `body` that disclosed values to every `event:read` holder? | **Restrict them now**: they need the same reveal grant; everyone else gets structure only; field classification of events waits for event type schemas. Rejected: leave them and record the exception; restrict by a plain permission with no classification; classify through a consuming `waitEvent` or trigger. This changed the scope (User story 016-08, Requirement 016-026 to Requirement 016-029, Success criterion 016-010, Task 016-057 to Task 016-065). | Decision 302 to Decision 305 |
| P3 | Two readings of Architecture decision 0033: (a) an undeclared field under a `public` parent; (b) a schema with no annotation, and a payload with no schema. | The **restrictive** reading: (a) it is at least `pii`; (b) a schema with no annotation is `pii` throughout (a reveal holder sees it), a payload with no schema at all is structure only for everyone. | Decision 265, Decision 269 |
| P4 | May an administrator grant `payload:reveal-pii` to themselves? | **Yes**, audited. Rejected: four-eyes. | Decision 306 |

One detail was added by the specification and accepted by the coordinator on 2026-10-17 as a technical
security choice consistent with the owner's intent: a dead letter is revealed one at a time on the single
resource, never on the list, so that each reveal has its own audit record (Decision 304, decided).

## What is not decided

Not decided and not designed: field classification of events and the event type schema registry that
would carry it (Gap 282), erasure and retention per regulator (Gap 283, Gap 284), taint tracking (Gap 276), a Studio grants
screen (Gap 280), SDK client methods (Gap 281), whether `payloadRef` should stop being a plain digest (Gap 275), a
membership management surface (Gap 290) and the production values of the bounds (Gap 287). The design values of
Decision 280 are not capacity claims.

## Review fixes: engine and disclosure (2026-10-25)

Two independent reviews of the integrated feature (security and correctness, 2026-10-24) found defects in
the walker, the validator cache and the disclosure answer. This section records the decisions, gaps and
owner questions of the engine and disclosure half (Decision 640 to Decision 645, Gap 640 to Gap 647, Owner question 640 and Owner question 641). Another
branch fixes the authoring and surface half and records its own numbers from Decision 660. Findings are cited by
the reviews' own numbering (S for the security review, C for the correctness review); each decision names
the test that proves it.

### Decision 640 — A number is validated on the spelling that was sent, and "unsafe" is a precise rule (C1)

**Decision**: a payload number is unsafe to validate only when the validator would compare a different
value than the author sent. An integer spelling fits `i64`/`u64` (compared exactly) and, when the carrier
has a decimal bound, constant or divisor, stays within 2^53. Any other spelling is the shortest decimal
spelling of the `f64` it parses to (`9.99`, `12.5`, `1.5e2`; not a 30-digit fraction, not `1e400`) and
is below 2^53. A carrier with an integer type refuses only a fraction that rounds to a whole number.
Decimal schema bounds, constants and divisors are accepted below 2^53. A payload that fails the rule is
`UnsupportedPayload`: callers without `run:payload:inspect` get `NOT_DISCLOSABLE`; inspectors get
`UNSUPPORTED_FORMAT`. **Rationale**: the previous rule refused every fractional number as soon as the
carrier had any numeric keyword or any integer type, so `{"price":9.99}` under `minimum: 0` and
`{"amount":12.5,"qty":2}` under `type: integer` never disclosed, and the refusal told a viewer
something about the payload. **Alternatives**: keep refusing all fractions (the defect); arbitrary
precision arithmetic in the validator (a dependency feature we do not enable, and a different
validator); refusing only above 2^53 for integers (would regress the tested exact large-integer modulo).
**Proof**: `crates/infra-schema/tests/classification_numbers.rs` (6 tests: decimals under `minimum`,
`maximum`, `exclusiveMinimum`, `const`, `enum`, `multipleOf: 0.25` and `0.01`, `uniqueItems`; mismatch
stays a mismatch; unsafe spellings stay refused) and the integration test on real PostgreSQL.

### Decision 641 — One step budget bounds the whole walk (S1, C2, S7)

**Decision**: a projection spends at most 4,000,000 steps (`MAX_WALK_STEPS`) and five seconds
(`MAX_PROJECTION_DURATION`), whichever comes first, and ends as `SchemaUnusable` (an inspector sees
`structure-only` with `SCHEMA_UNUSABLE`, everyone else `NOT_DISCLOSABLE`). Every expanded subschema is
charged once for each instance node it applies to, which is also what the validator spends there, and
the charge is made in a precheck before `is_valid` runs. A keyword outside the walked set that descends
(`not`, `if`, `contains`, `propertyNames`, `dependentSchemas`, `unevaluated*`, a `$ref` inside them) is
charged per descendant. The schemas that govern every remaining array item, and every key no schema
names, are computed once per container. Number spellings live in a tree shaped like the payload, so the
bookkeeping is linear in the payload instead of one path string per number. The 1,000 `$ref` expansion
limit now applies to one schema location, as publication already counted it, so an array of more than
1,000 referenced items discloses; a cycle still ends as an unusable carrier. **Rationale**: the walk
runs inside the read transaction; its cost grew with payload times carrier. **Alternatives**: a payload
node limit alone (does not bound the carrier side); cancelling the validator by timeout (it cannot be
interrupted); memoising expansion per schema pointer (does not bound the product).
**Reproduced and fixed**: 120 nested keys of 1 KiB over 60,000 integers retained about 7 GB (scaled to
1/20 it peaked at 413 MB on the old code); it now runs in 0.02 s with 20 MB. 20,000 `allOf` branches
under `items` with 131,000 elements did not finish in 60 s on the old code; it now stops at the budget.
**Proof**: `crates/infra-schema/tests/classification_bounds.rs` (8 tests) and four walk unit tests.

### Decision 642 — The carrier compiles before the transaction, once per version (C5, S5)

**Decision**: the store reads the pinned version and the selector's carrier without a transaction and
asks the evaluator to `prepare` it, which compiles and caches the validator; only then does it open the
transaction, where it checks the version is the one prepared and repeats every authority check. The
compile is single-flight per key (other callers wait for its result), different keys compile together up
to four permits, a cached hit never waits, a panicking compiler releases its flight, and a carrier that
cannot be compiled is remembered in a separate table of 1,024 entries so it costs one attempt and does not
evict a usable entry. Preparation and projection run through `block_in_place` on a multi-thread runtime.
**Rationale**: the old cache compiled under a process-wide `std::sync::Mutex`, inside the transaction
that holds the run, namespace, membership and grant locks, on an async worker, and never remembered a
failure. The version is immutable (the `document` is covered by the immutability trigger), so what is
read before the transaction cannot differ from what the transaction reads. **Proof**:
`tests/fault/payload-classification/races.rs` (`a_cold_carrier_compiles_before_the_transaction_...`
asserts no `idle in transaction` backend while the compile runs and that `project` only hit the cache;
`a_projection_in_progress_does_not_occupy_the_only_runtime_worker` runs on one worker) and seven cache
unit tests.

### Decision 643 — The cache budget is estimated compiled bytes, with a pattern cap (C4)

**Decision**: an entry weighs 4 KiB plus 64 bytes per serialized schema byte plus 128 KiB per regular
expression; the budget is 64 MiB of that estimate (it was 16 MiB of serialized bytes) with the 256-entry
limit kept; a carrier may hold at most 32 `pattern` keywords and `patternProperties` keys; each regular
expression is limited to 64 KiB of program and 64 KiB of lazy DFA (it was 1 MiB each). **Rationale**: the
committed benchmark retained 414 MiB live at the old "16 MiB" limit, and a 64 KiB carrier of patterns
could compile to hundreds of megabytes (1,400 simple patterns measured 17.8 MB; one pattern at the old
limit could be 1 MiB). Measured ratios on this machine: 21 to 54 compiled bytes per serialized byte
(wide object, 3,000-branch `allOf`, large `enum`, minimal schema) and up to 79 KB per pattern at the new
limit. The weight rounds those up so it is an upper bound; the benchmark asserts it for five shapes.
**Supersedes** the weight of Decision 281 (the key, the LRU and the process scope stand). The numbers are design
values; Owner question 641 asks the owner to confirm them. **Proof**: `classification_cache.rs` (5 tests) and the
benchmark report `tests/performance/reports/payload-classification.md`.

### Decision 644 — A caller who may not inspect never learns why or how big (S2)

**Decision**: `sizeBytes` (the size of the whole stored payload, personal and secret fields included) and
`UNSUPPORTED_FORMAT` go only to a caller with `run:payload:inspect`. Every other caller gets
`NOT_DISCLOSABLE` for every failure except `NO_RETAINED_PAYLOAD`, and a `disclosed` answer carries no
`sizeBytes`. `sizeBytes` is therefore optional on the `disclosed` variant in the OpenAPI schema, the
contract README and the generated Studio types. **Rationale**: Decision 269 and Decision 278 promised no data-dependent
answer for these callers; the old code gave `UNSUPPORTED_FORMAT` for unsupported or too-large payloads
(a one-bit oracle, and data-dependent through any fraction in a secret field) and `sizeBytes` to all.
**Proof**: `the_stored_size_goes_only_to_a_caller_who_may_inspect` and the closed-failures tests.

### Decision 645 — A structure answer is audited as an inspection (C3)

**Decision**: a `structure-only` answer (legacy version, no carrier, mismatch, unusable carrier) writes
`payload.inspected` in the read transaction, reason `classified-v1:<selector>:structure`, with the 300 s
collapse of Architecture decision 0028. **Rationale**: Architecture decision 0028 audits the same structure read and has no exemption; every
run started before the feature is `LEGACY_VERSION`, so every such read was unaudited. No new ADR: this
follows Architecture decision 0028. **Proof**: the use-case test over every failure and role, and the PostgreSQL test of a
legacy run (one row for two reads, none for a developer or a viewer).

### Gaps and owner questions of this section

| # | Gap | Treatment | Status |
|---|---|---|---|
| Gap 640 | A key of a map governed only by `additionalProperties` is named at the level of its value (Decision 279), so an email used as a key is shown to a viewer when the values are public; authors cannot classify keys (S4). | Behaviour kept and pinned by `pending_decision_keys_of_an_additional_properties_map_...`. The disclosure-side fix (name the key only for `audience.pii`) contradicts Decision 279 and needs the owner (Owner question 640). The publication-side mitigation, `CLASSIFICATION_INHERITED_OPEN` for `items` and `additionalProperties` children, is in `publication.rs`, which the surface branch owns. | Open (Owner question 640) |
| Gap 641 | An inspector's `disclosed` answer shows the shape of withheld nodes and the real counts but is audited only when it returns an `internal` or `pii` value. | Same rule as Decision 269 (a public-only read is a metric); inspectors are few, so auditing every inspector read as `payload.inspected` is a small change if the owner wants it. | Open |
| Gap 642 | Publication does not warn that a carrier has more than 32 patterns or that a read would exceed the walk budget; the runtime refuses it as an unusable carrier. | `publication.rs` belongs to the surface branch; the counts are exported constants (`MAX_CARRIER_PATTERNS`, `MAX_WALK_STEPS`). | Open |
| Gap 643 | A payload whose numbers cannot be validated shows an inspector `UNSUPPORTED_FORMAT` and no structure, because the structure-only wire reasons do not name it. | A new reason (for example `UNSUPPORTED_NUMBER`) is a contract change in OpenAPI, the SDKs and Studio; not made here. | Open |
| Gap 644 | Numbers in the schema (bounds, constants, divisors) reach the validator as `f64` after parsing, so their source spelling is not checked; a constant with more digits than an `f64` keeps compares as its `f64`. | Documented in the runbook; the payload side is exact. | Accepted |
| Gap 645 | The per-descendant charge for descending keywords outside the walked set can refuse a legitimate schema that puts a large conditional (`if`/`then`) on every element of a very long array. | Fails closed as an unusable carrier, which an inspector sees as `SCHEMA_UNUSABLE`; raise `MAX_WALK_STEPS` after measurement if it bites. | Accepted |
| Gap 646 | The compiled-validator cache is shared by all tenants, so a tenant that publishes and reads many large versions can evict other tenants' entries (a cost, not a leak: keys are global version ids). | The weight budget bounds memory; a per-tenant partition or quota is not built. | Open |
| Gap 647 | The weight bounds allocator-requested heap of a compiled entry, not RSS: regular-expression matchers also keep per-thread caches while serving requests. | The benchmark states `heap` semantics; the pattern cap and the 64 KiB limits bound each matcher. | Accepted |

| # | Question for the owner | Options | Recommendation |
|---|---|---|---|
| Owner question 640 | Should the key of a map governed only by `additionalProperties` follow its value's level (Decision 279 today) or be at least `pii`, shown only to a caller revealing PII? | (a) keep Decision 279 and warn authors at publication; (b) name such keys only when the audience includes `pii`, so a viewer sees values without keys; (c) let authors classify keys (a new annotation under `propertyNames`). | (b): maps keyed by an identifier are common, and (b) needs no new schema syntax; it changes what a viewer sees for every such map, hence the question. |
| Owner question 641 | Confirm the cache budget (64 MiB of estimated compiled bytes, 256 entries, 32 patterns per carrier, 64 KiB per regular expression) or choose other numbers. | The estimate is an upper bound measured on one machine (Decision 643). | Keep; revisit with production telemetry (`classification_cache_total`). |

## Surface fixes after the two independent reviews (2026-10-25)

Two independent reviews of the integrated branch (a security review and a correctness review, both
read-only) found defects in the publication, diff, event, grant and evidence surface. This section
records what was decided while fixing them. The numbers Decision 660+, Gap 660+ and Owner question 660+ are this branch's;
Decision 640+, Gap 640+ and Owner question 640+ belong to the engine-side fixes made at the same time (walker, validator cache,
disclosure store, decimals, budgets). Findings are cited as S for the security review and C for the
correctness review.

### Decision 660 — An annotation under any key the walker does not read is refused (S6, C7)

**Decision**: publication refuses `x-sagat-classification` under every key of a schema except
`properties`, `items`, `prefixItems`, `additionalProperties`, `allOf`, `anyOf`, `oneOf`, `$defs` and a
local `$ref` target (`CLASSIFICATION_UNSUPPORTED_KEYWORD`, at the path of the key). Property names and
`$defs` names are not keywords. An array under `items` is refused too. `CLASSIFICATION_INHERITED_OPEN` is
raised for the children declared by `items` and `additionalProperties` as it was for `properties` and
`prefixItems`. A 422 lists errors only in `details.issues`. **Rationale**: the list of 11 refused
applicators let `contentSchema`, `additionalItems`, `dependencies` or a vendor key hold an annotation
that nothing reads, which left the field `pii` with no feedback (User story 016-01.4). **Alternative** rejected: grow the
list (every new keyword of a JSON Schema draft would reopen the hole).

### Decision 661 — Every version says which rules it was published under (C9)

**Decision**: `VersionSummary` (publish, version read and list, the active version of a workflow) returns
`classificationRules`. Publishing the document of an existing version still returns that version found by
workflow and digest (`created: false`), so a legacy document stays at rules `0`; the answer now says so.
**Alternative** rejected: re-pin the old version (versions are immutable) or publish a new version for an
identical document (it would break the digest identity that rollback and promotion rely on).

### Decision 662 — A `secret` node: omitted, withheld, never shown (spec alignment)

**Decision**: Requirement 016-009 and Decision 278 now say what the contract matrix and the code do: a `secret` node is
omitted for a caller without `run:payload:inspect`, withheld with the reason `SECRET` for one who holds it,
and its value is shown to nobody. The earlier text ("withheld for everyone") disagreed with the matrix.

### Decision 663 — A change of role removes the subject's reveal grants (S10)

**Decision**: a trigger on `memberships` deletes the subject's `payload_reveal_grants` in every namespace
when `role` changes (migration `20261220000000`). A grant belongs to the role held when it was granted; an
administrator grants again after the change. **Rationale**: Decision 274 made a demoted grant inert but kept the
row, so promoting the member again revived a right nobody renewed. Storing the role and comparing for
equality would still revive a developer who was demoted and promoted back. Any change of role (also a
promotion) removes the grants: simpler than ranking roles, and no role table is copied into SQL.
**Alternative** rejected: store the role at grant time and require it to be at least the same.

### Decision 664 — The version diff compares what is disclosed, walks each side once (C8)

**Decision**: a side with no schema for a location (a carrier added or dropped), or published under rules
`0`, counts as `undisclosed`, as strict as `secret`; adding an `outputSchema` that makes a field `public`
is `CLASSIFICATION_RELAXED`, dropping one is `CLASSIFICATION_TIGHTENED`, and a legacy version compared
with the same document under the current rules relaxes every location its annotations make readable. The
first draft of a workflow (nothing to compare with) is not compared. The application passes the rules of
each side (`IrCodec::diff_with_rules`). Each document is walked once into an index
(`ClassificationLocationIndex`) and each location is looked up in the other one's; before, every location
started three walks of the whole carrier (130 s in a debug build for a 52 KB carrier of 2,000 properties,
inside the async handler). The cost is asserted in walk steps (`ClassificationWalkStatus.steps`, five per
location and side), not in time. The attention codes `CLASSIFICATION_TOO_COMPLEX`, `_UNRESOLVED_REF`,
`_UNSUPPORTED_KEYWORD` and `MORE_FINDINGS` are described in the OpenAPI `DiffFinding`, the runbook and the
Studio (the settings panel shows a notice for carriers that were not compared).

### Decision 665 — Event data the projector cannot shape is `opaque`, not a 403 (C, lower)

**Decision**: `getInboxEvent` returns `dataStructure: {"kind": "opaque"}` when the stored data is not
bounded JSON the projector accepts, as a dead letter already did. The earlier code answered
`EventReadNotGranted` (a 403 for a server-side limit, which told the caller they lacked `event:read`).

### Decision 666 — Event and dead-letter reads audit cross-tenant probes; the unredacted readers are gone (S3, S8, S9, S11)

**Decision**: the prepare step of the three event reads calls the shared `require_namespace`, so a probe of
a namespace of another tenant is the opaque `404` and leaves a `CrossTenantAccessDenied` record against
the prober (the old `EventService::event` did; the value-safe service had lost it). Dead letters were not
audited before and are now. `EventService::event`, `ConnectorService::dead_letters` and `::dead_letter`
(unredacted readers no route calls since Decision 302) and the store read of a whole inbox event are deleted; the
store keeps what redrive needs. The response types that hold revealed values (`EventBody`,
`DeadLetterBody`) print state and sizes only in `Debug`. `Audience::new` keeps `pii` only when `internal`
is set, so an audience that reads `pii` and not `internal` cannot be built.

### Gaps

| # | Gap | Treatment | Status |
|---|---|---|---|
| Gap 660 | The removal of grants by a change of role (Decision 663) and by the cascade of a deleted membership leaves no `payload.reveal_revoked` record: there is no membership management surface to audit (Gap 290), and the trigger runs inside whatever statement changed the role. | The change of the membership itself is the audited act once that surface exists; until then the database owner who changes a role knows the effect. Revisit with Gap 290. | Open |
| Gap 661 | The first version of a legacy workflow under the current rules lists a `CLASSIFICATION_RELAXED` finding per readable location (100, then `MORE_FINDINGS`): accurate, and noisy for a large carrier. | Owner question 660. | Open |
| Gap 662 | `T016-053` (benchmark) and `T016-054` (workspace gates) are not closed: the benchmark report states that the registered target and the cache tests must pass first and that the cache does not bound compiled-validator memory (414 MiB at the 16 MiB limit); the workspace gates were never run as one set on the integrated tree. | Unticked in `tasks.md`; the cache weight is an engine-side fix (Decision 640+). Close both with the commands of the task on the merged tree. | Open |
| Gap 663 | `tasks/project-completion/` (about 1.7 million lines of command output) is not in git; 56 evidence lines and about 288 lines of specs and docs cite it. | The evidence lines say so; a tick stands only on a test that is in the repository and can be rerun. The output is kept outside git (local ref `handoff/016-project-completion-20261024`). | Accepted |
| Gap 664 | `npm audit --audit-level=moderate` in `frontend/` fails on this branch (2026-10-25): vitest and `@vitest/mocker` <= 4.1.11 (moderate), `dompurify` <= 3.4.16 (critical; the root `package.json` overrides it to 3.4.16) and `undici` 8.0.0 to 8.12.1 (high). No package or lockfile changed here. | Not fixed in this change (a dependency bump is its own change); it belongs to the advisory part of Task 016-054 and to whoever owns the Studio dependencies. | Open |
| Gap 665 | The journal read returns `run_events.payload_digest`, the unsalted SHA-256 of the event's payload bytes, as `payloadRef` to every `run:read` caller (`crates/infra-postgres/src/execution.rs`, the event list; `crates/api-http/src/dto_exec.rs`, `payload_ref`), step outputs included: a caller without a reveal grant can confirm a guessed value of a `pii` or `secret` output by hashing guesses offline. Found by the security review of design 054 (Major 1, its Gap 054-011); design 054 withholds it for `signal.buffered` only. | Bugfix Task 016-066, severity High (Owner decision 2026-11-26-566). Closed 2026-11-26 by bugfix Task 016-066 (Requirement 016-030, Decision 016-001..003), on the branch `bugfix/payload-digest-disclosure`; the task stays unticked until the merge. Seen failing first, on the unfixed server: `integration_payload_classification journal_reference::no_run_read_surface_returns_the_digest_of_a_classified_output` (the viewer read `"payloadRef":"20ec2f38…"`, the SHA-256 of `{"approved":true}`, which the test computes from the guess) and `integration_schedules_bulk_operations disclosure_rest::no_schedule_answer_returns_the_digest_of_its_classified_input` (`"inputDigest":"2a819993…"`, the SHA-256 of `{"flag":true}`). After the fix both pass, as the database owner and with `SAGAT_TEST_AS_RUNTIME_ROLE=1`: the whole `integration_payload_classification` target passed 44, ignored 2, in both roles; `disclosure` 10 of `integration_schedules_bulk_operations` and `starting::` 10 of `integration_durable_execution` passed in both roles. Six-language conformance `schedules-crud`, `schedules-operate` and `schedules-overlap` passed against the goldens, where `hasInput` replaces the digest. The Studio, the six SDK suites and their linters pass. Design 054 still says the journal read returns `payload_digest` for events other than `signal.buffered`; under Requirement 016-030 it returns the place, and design 054 still answers `null` for `signal.buffered` when it is built. | Closed |

### Owner questions

| # | Question | Default taken |
|---|---|---|
| Owner question 660 | Should the first version of a legacy workflow under the current rules list a relaxation per location (Decision 664), or one finding per carrier that says how many locations became readable? | Per location, bounded at 100 with the exact remainder; it follows User story 016-01.7 ("an attention finding for each"). |
| Owner question 661 | Should a promotion (for example `operator` to `admin`) keep the member's reveal grants, and only a demotion remove them (Decision 663)? | Any change of role removes them; the administrator grants again. Simpler, and it needs no ranking of roles. |

## Bugfix Task 016-066: no read returns a payload digest (2026-11-26)

Gap 665 (and the older Gap 275, which said the same and was left open) is a High disclosure (Owner decision 2026-11-26-566). The
journal read returned `run_events.payload_digest` as `payloadRef` to every `run:read` caller. That value is the unsalted
SHA-256 of the payload bytes, and the bytes are a deterministic serialization of the value. A viewer could hash `true`
and `false`, or every date of a year, and compare: an offline, silent confirmation of a `pii` or `secret` output. The
search for every surface that returns such a digest found two:

| Surface | Field | Who reads it |
|---|---|---|
| `GET /runs/{runId}/events` (`listRunJournalEvents`): Studio timeline and node panel, the Rust SDK's typed `JournalEvent.payload_ref`, the raw event of the five other SDKs | `payloadRef`, the digest of a step output, of a wait's result and of a reconciliation's result | `run:read`: every role but worker and runner |
| `GET`/`POST`/`PATCH /namespaces/{namespaceId}/schedules…` (every answer that carries a `Schedule`): Studio schedule page, the six SDKs' typed schedule action, the six conformance runners | `action.inputDigest`, the digest of the schedule's input, which is the input of the runs it starts and is classified by the same `inputSchema` | `schedule:read`: viewer included |

These surfaces do not carry a payload digest, and were checked: the graph, its changes and the stream (`seq`,
`eventType`, `occurredAt`, `stepId` and `attempt` only), the run, telemetry and attempts. The batch job answers
`hasPayload` (feature 018 already withheld its digest). Payload inspection and disclosure return sizes to callers
allowed to inspect, never a digest. The audit records, the outbox and the NATS hints carry none. The CLI prints none: it
reads the journal through the REST read and prints only the sequence, type, step, attempt and cause. The worker
protocol is out of scope: a worker receives the input of its own lease and sends `output_sha256` itself. Feature 020's
draft run-history export contract (`docs/specs/020-visibility-analytics-archival/contracts/run-history.schema.json`,
`$defs.payloadRef`) still describes a `sha256`. Nothing builds it yet (Gap 016-001).

### Decision 016-001 — `payloadRef` names where the payload is, never what it is (delegate (Owner decision 2026-11-24-4))

**Decision**: `payloadRef` keeps its name and its type (`string` or `null`). Its value is `journal:<runId>:<seq>`, the
run and the journal sequence of the event. Payload inspection (Architecture decision 0028) and disclosure (Decision 271) accept exactly that place
as the selector `{"source": "journal", "sequence": <seq>}`. Disclosure gives values only for the events Requirement 016-014
lists (a step output, a wait's or a reconciliation's result, a child's finish). The other events that keep a payload
are `state.updated`, `run.continued` and `continuation.selected`. They have no carrier, so disclosure answers their
structure to a caller who may inspect and nothing to the others, as before. It is `null` when the event carries no
payload, as before. A reset run re-emits its source's events with their payloads, so its references resolve too.
No caller gets the digest, whatever their grants. The application type cannot carry it: `JournalEntry.payload` is a
`JournalPayloadRef { run, seq }`, not a string. A store that selected the digest into it would not compile.

**Why this and not the alternatives**:

- *A keyed HMAC under a per-namespace key held by the key authority.* It stops a guess made offline, but it keeps
  equality: two equal payloads in a namespace have equal references. A reader who knows one value can then confirm the
  same value elsewhere. Examples: a public output or a run input they wrote, compared with a `pii` output; or a guess
  planted in a run they may start. Feature 016 promises that a reader learns nothing of a value they may not see, and an
  equality oracle breaks that promise. The HMAC would also put the key authority (feature 015) on the read path of every
  journal page, with rotation that silently changes every reference. It would cost more and protect less.
- *A random opaque id per event.* It reveals as little as the place does, but it needs a new column, a migration and a
  lookup, and it is not a selector anything accepts. It has no advantage.
- *Remove the field, or replace it with a boolean.* It is as safe, and a larger break: the Studio, the end-to-end
  tests and clients test `payloadRef !== null` to find the events whose payload they may inspect. The reference keeps
  that working and gives them the selector directly.
- *Keep the digest for a caller who may reveal every classified place of that payload.* That caller can disclose the
  value and hash it if they need to. A second code path whose authorization must follow grants, `reveal` and the
  pinned rules of each payload would be a new place to get the check wrong, for no use the platform has.
- *Only `runId` and `seq`, or `journal:<seq>` alone.* A reference without the run would be the same string in every
  run. A client that caches or deduplicates by `payloadRef`, which was safe with a digest, would then merge payloads of
  different runs. With the run inside, two places never share a reference.

**What the reference reveals**: that the event at `seq` of that run carries a payload. The event type already says
so for a `step.completed`, `wait.satisfied` or `reconciliation.concluded`, and the old field said it too (it was
non-null). It does not depend on the bytes, so it says nothing of the value, its size or its equality with any other
payload.

**Inside the server** the digest stays what it was. It is the content address of `payloads`
(`payloads.digest`, deduplicated per tenant), and inspection, disclosure, retention and the reducers join on it. Only
the API boundary changed. Integrity needs no client-visible digest: the payload is read from the authority over the
authenticated channel, and a caller who reads the value can hash it.

### Decision 016-002 — A schedule says that it has an input, not the input's digest (delegate (Owner decision 2026-11-24-4))

**Decision**: the schedule read's `action.inputDigest` is replaced by `action.hasInput` (boolean, always present). This
follows the batch job's `hasPayload`. Requirement 018-042 said "digests and sizes only" and now says "whether there is one, never
a digest". The input's values still come out only through `input-disclosures`, which applies the audiences of this
feature. The six SDKs replace the typed `inputDigest` with `hasInput`. They do not keep `inputDigest` returning `null`:
code that compared two digests to learn whether an input changed would then see `null == null` and conclude "unchanged",
which is wrong and gives no warning. Against an older server that still sends `inputDigest`, each SDK and the Studio
answer `hasInput: true` when it is present. The value is never kept.

**Why not a reference here**: no selector names a schedule's input by place (disclosure takes the schedule id and
reads its current revision). Equality across revisions would be the same oracle: someone who may write the schedule
could set a guess and compare it with the previous revision. A boolean is all the read may say.

### Decision 016-003 — A documented break, no compatibility switch (delegate (Owner decision 2026-11-24-4))

**Decision**: there is no setting that brings the digest back. A switch would keep the High disclosure one
configuration away, and the platform has no use for the digest outside the server. The break is recorded in
`docs/releases/unreleased.md` with the migration path. The guarded byte-identical check of the Requirement 016-016 surfaces
(`tests/integration/payload-classification/compat.rs`) now compares the journal with every `payloadRef` removed on both
sides and checks the new form apart.

### Gaps of this section

| # | Gap | Treatment | Status |
|---|---|---|---|
| Gap 016-001 | Draft contracts still carry digests of payloads. Feature 020's run-history export defines `$defs.payloadRef` as `{sha256, size, level}` and `outputSha256` on steps and attempts (`docs/specs/020-visibility-analytics-archival/contracts/run-history.schema.json`), and says "Digests are present in both modes"; feature 028's output-divergence check is written to compare those digests. Feature 030's operation messages carry `resultDigest` (`docs/specs/030-cross-namespace-services/contracts/operation-messages.md`). Under Requirement 016-030 a reader who cannot read the content must not get any of them, and an equality check across runs is the same oracle (Decision 016-001). | Nothing builds these yet. Their owners apply Requirement 016-030 when the contracts are next revised, as design 044's history export does (its Task 044-24): the export carries the place of a payload, and 028's comparison runs inside the server and answers only "same" or "different" to a caller who may read both values. The rule is written in Requirement 016-030, so the drafts cannot be built against an unstated rule. | Open (features 020, 028, 030) |
| Gap 016-002 | **Idempotency keys answer whether a guess equals a stored payload (security review of Task 016-066, Major 1).** A start's idempotency scope is `run.start:<namespace>`, and its fingerprint holds the input but not the caller (`crates/application/src/runs.rs`, the start). A signal's scope is the run or chain, and its fingerprint holds the name and payload (`runs.rs`, signal and signal-with-start; `runs/reset.rs`; `crates/infra-postgres/src/chain_progress.rs`). An Update receipt is found by `update_key` and refused on a different `request_hash`, which holds the arguments (`crates/infra-postgres/src/declared_operations.rs`, `crates/application/src/declared_operations.rs`). Another caller who knows or guesses the key, such as a business key `order-123`, sends a guess. A right guess replays (a start answers the original run id); a wrong guess is `409`. That is an online confirmation of a `pii` or `secret` value. The test `write_oracles::another_caller_reusing_a_start_key_learns_nothing_of_the_input` records it (ignored, red). | Bugfix Task 016-067: the caller joins the scope of start, signal and Update keys, as the blob start and batch already do in their fingerprint. A retry in flight across the upgrade needs a migration rule (an old record keyed without the caller must still replay for its own caller), so the change is its own decision and test set, not part of this read fix. Severity High (the same confirmation as Gap 665, online, needs a write permission and the key). | Open |
| Gap 016-003 | **An API event id answers whether a guess equals the stored data (security review of Task 016-066, Major 2).** Every API publisher of a namespace shares the source `api` (`crates/application/src/events.rs`). A repeated event id is compared by payload digest: a match is `Duplicate` (`202`, `duplicate: true`), a mismatch `Reused` (`409`) (`crates/infra-postgres/src/events.rs`). The rate-bucket debit is rolled back on every collision, so a probe costs nothing. A caller with `event:publish` and no reveal grant can confirm a classified inbox value (Requirement 016-026). The test `write_oracles::another_publisher_reusing_an_event_id_learns_nothing_of_the_data` records it (ignored, red). | Bugfix Task 016-068: deduplicate an API event per publisher (`source`, subject, `event_id`), or give a collision from another subject one answer that does not depend on the content. Severity High. | Open |

### Independent review of the bugfix (2026-11-26)

The security review read the branch. It found no read surface left and no new leak in the reference. It did find these
problems; each was fixed or registered, and none was accepted:

| Finding | Disposition |
|---|---|
| Major 1: idempotency keys of start, signal and Update are an oracle | Shown by a red test, registered as Gap 016-002, fixed by Task 016-067 |
| Major 2: an API event id is an oracle | Shown by a red test, registered as Gap 016-003, fixed by Task 016-068 |
| Minor 3: the six SDKs kept an older server's `inputDigest` in `raw`, and Java and TypeScript printed it | Fixed: each SDK drops it from `raw`; each legacy test checks `raw` and the printed text |
| Minor 4: the Studio showed and copied an older server's digest | Fixed: a reference that is not a place is replaced by the place built from the run and the sequence |
| Minor 5: feature 018's contract still described `BatchJob.payloadDigest` | Fixed: `hasPayload`, as the code and the main contract already had |
| Minor 6: Gap 016-001 named only one draft contract | Fixed: it names 020's `outputSha256`, 028's comparison and 030's `resultDigest` |
| Nits: stale comments in `dto_batch.rs` and design 054; `docs/reference/api.md` did not record the break | Fixed in `dto_batch.rs`. `docs/reference/api.md` is generated from the text of the operations, and two pinned guards hold every operation byte for byte (feature 016's `operations_outside_the_approved_additions…` and feature 035's `existing_operations_keep_their_exact_definition`, whose baseline is not re-blessed). So the break is recorded where the response is described: the `JournalEvent.payloadRef` schema, Requirement 016-030 and `docs/releases/unreleased.md`. `listRunJournalEvents` itself is unchanged, and both guards keep it (delegate, Owner decision 2026-11-24-4; an earlier commit of this branch had changed it, and CI's 035 guard refused it). Design 054's body cannot change after its approval (`scripts/check-design-docs.py`, Rule 3); its Requirement 054-014 parenthesis about other events is superseded by Requirement 016-030, and its own rule (a null `payloadRef` for `signal.buffered`) stands, for its owner to build |
| Test gaps: the schedule test read only create, read and list; the Rust SDK's typed journal field was not parsed with the new form; the compatibility check compared re-serialized JSON | Fixed: replace, pause and resume are checked; `journal_events_have_typed_fields…` parses `journal:<runId>:<seq>`; the frozen-binary comparison is byte for byte outside the `payloadRef` values, with a unit test of the comparison |
| The canary of Task 016-049 looks for values, not digests | Not changed. The canary run has no step output, so there is no payload digest for it to find. The guard for this gap is `journal_reference`, which refuses any SHA-256-shaped value on the run reads, for every role that holds `run:read` |
| The CLI's events are not tested | Not changed. The CLI reads the REST journal and prints sequence, type, step, attempt and cause, never `payloadRef` (`apps/cli/src/workflow.rs`, `inspect_run`), so it carries whatever the read carries |

The correctness review read the branch after those fixes. It found the server change sound: references resolve for reset
runs, children, scoped events and external payloads, and every schedule answer carries `hasInput`. Its findings and their
dispositions:

| Finding | Disposition |
|---|---|
| Major: `rest::a_schedule_goes_through_its_whole_life_over_http` still expected `inputDigest` | Fixed: it checks `hasInput` and the absence of the digest. The whole schedules target is run |
| Major: the ignored red tests could not turn green under the fix their tasks prescribe | Fixed: two callers who are not the author each send one guess once, so the tests hold under either way of scoping the key |
| Minor: the frozen-binary check compared only a journal with no payload | Fixed: it also compares the journal of the run with declared state, whose `state.updated` carries one |
| Minor: the docs said only step, wait and reconciliation outputs get a reference, and that disclosure accepts every one | Fixed in Requirement 016-030, Decision 016-001, the contract and the `JournalEntry` documentation: `state.updated`, `run.continued` and `continuation.selected` get one too, and disclosure gives their structure only |
| Minor: the release note did not warn that an older SDK's empty `inputDigest` compares equal | Fixed |
| Minor: the SDKs drop an older server's schedule digest but keep an older server's journal digest in raw events | Kept, on purpose (delegate, Owner decision 2026-11-24-4). An older server has already sent that digest to that caller, so what the client does with it protects nothing; the fix is the server. The SDKs drop `inputDigest` only because their typed field is gone and to give one answer for `hasInput`. A raw journal event is the server's answer as sent, and its typed `payloadRef` keeps the server's string by design |
| Minor: no golden has `hasInput: false` | Covered elsewhere: the server's `false` (a trigger-owned schedule has no input) is checked by `trigger_followup::the_schedules_over_http_say_whether…`, and each SDK's unit test parses `false`. No conformance scenario was blessed for it |
| Minor: Task 016-066 names the CLI and the canary, which this change declines | The task stays unticked; its evidence line will say that the CLI prints no `payloadRef` and that `journal_reference` is the guard the canary could not be (see the table above) |
| Nit: `listRunJournalEvents` leaves the byte-stability guard | Fixed: the operation's text is unchanged again, so it stays inside both guards (see the row on `docs/reference/api.md` above) |
| Nit: the Go SDK kept the answer when it could not rewrite the action | Fixed: it keeps no action instead |

### Decision 2500 — Concurrent role changes and disclosure grants (Gap 2500)

Adapted from the 016 reveal-race worktree. A role change using an older snapshot can miss a
new grant even after locking the membership. The grant transaction must write the grantee row.
Migration 20270221000000 locks the two memberships in subject order and writes created_at back
unchanged for the grantee. A stale concurrent update must then abort with SQLSTATE 40001.
A retry sees the committed grant and the existing role-change trigger removes it. Revocation
and reads keep their existing read locks. The runtime role receives only EXECUTE on this
restricted function. Deploy the migration before switching the grant writers. Keep older
writers drained, as they cannot establish this guarantee. Test both isolation levels and the
opposite order in Task 016-080.
