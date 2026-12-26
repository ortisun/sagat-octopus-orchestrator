---
title: "Tasks — 027 internal apps"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 027, tasks — 027 internal apps, with the proof that closes each."
---

# Tasks — 027 internal apps

Status: Proposed — not started. No task is done; a task is checked only with the evidence it names,
recorded with the real command and result. Format: `- [ ] T027-NNN [P?] [USn?] description —
requirements — files — evidence`. `[P]` = can run in parallel with the other `[P]` tasks of its phase.

## Phase 1 — Setup

- [ ] Task 027-001 Record the owner's answers to Owner question 1360–Owner question 1362 and the acceptance (or change) of Architecture decision 0062; hand the coordinator the overview scope line (Gap 1360). — all FR — `docs/adr/ADR-0062-internal-apps-narrow-the-viewers-authority-and-confine-custom-code.md`, `docs/specs/027-internal-apps/research.md` — evidence: dated owner decision. *Note (2026-11-24):* Owner question 1360 and Gap 1360 are done (Owner decision 2026-11-24-2, constitution 5.0.0); Owner question 1361, Owner question 1362 and Architecture decision 0062 remain, so this task stays unticked.
- [ ] Task 027-002 [P] Add Cargo targets `integration_internal_apps`, `contract_rest_internal_apps`, `fault_internal_apps`, `e2e_internal_apps`, `perf_internal_apps` with empty `main.rs`. — Requirement 027-034 — `tests/Cargo.toml`, `tests/{integration,contract,fault,e2e,performance}/internal-apps/main.rs` — evidence: `cargo test -p sagat-tests --test integration_internal_apps --locked` compiles.
- [ ] Task 027-003 [P] Add the second Vite entry (`apps.html`, `src/apps-main.tsx`) and a build test that the entry contains no Studio shell. — Requirement 027-023, 027 — `frontend/apps/studio/vite.config.ts`, `frontend/apps/studio/apps.html` — evidence: `npm --prefix frontend run build`, Vitest.
- [ ] Task 027-004 Merge [contracts/apps.openapi.yaml](contracts/apps.openapi.yaml) (as `x-planned: '027'`), [app.schema.json](contracts/app.schema.json) and the `details.reason` values of [errors.md](contracts/errors.md) into the canonical contracts; regenerate `schema.d.ts`; list the new operations in the cross-tenant battery. — Requirement 027-002, 033, 037 — `contracts/{openapi.yaml,app.schema.json}`, `frontend/apps/studio/src/api/schema.d.ts`, `tests/contract/security-multitenancy/rest/battery.rs` — evidence: CI `contracts`, `npm run check:api`.
- [ ] Task 027-005 [P] Fixtures: `refund` and `refund-reconciliation` workflows (declared Query/Update, one output field per classification level, one encrypted field when 031 exists), the example app, an invalid-app corpus and malicious component bundles. — Requirement 027-002, 011, 018, 026 — `tests/contract/internal-apps/fixtures/` — evidence: fixtures validate against the canonical schemas.

## Phase 2 — Foundational (blocks every story)

- [ ] Task 027-006 Domain model of the app document: pages, grid layout, closed component kinds, bindings, references, predicates (depth ≤ 4), declared parameters (`public`/`internal` only), limits of the plan; unit and property tests on bounds. — Requirement 027-002, 003, 032 — `crates/domain/src/apps.rs`, `crates/domain/src/apps/` — evidence: `cargo test -p sagat-domain apps`, `python3 scripts/check-architecture.py`.
- [ ] Task 027-007 [P] Permissions `app:read|write|publish|manage` with role grants of Decision 1386; audit actions and resource types; quota resources `apps`, `app_components`, `app_sessions`; extend the permission matrix test. — Requirement 027-021, 031, 032 — `crates/domain/src/{identity.rs,audit.rs,quota.rs}` — evidence: identity matrix test.
- [ ] Task 027-008 Codec: parse JSON/YAML, refuse unknown fields, canonical form, `sha256:` digest, closed problem list with JSON pointers. — Requirement 027-002..004 — `crates/infra-ir/src/apps/{codec,canonical}.rs` — evidence: fixture corpus tests; the same crate used by `apps/cli`.
- [ ] Task 027-009 [P] Codec diff and review items (`NEW_WRITE_BINDING`, `NEW_CUSTOM_COMPONENT`, `NEW_ALLOW_PII`, `UPDATE_WITHOUT_EXPECTED_REVISION`). — Requirement 027-009 — `crates/infra-ir/src/apps/diff.rs` — evidence: unit tests.
- [ ] Task 027-010 Migration `<ts>_internal_apps` with every table of [data-model.md](data-model.md): tenant-composite FKs, "version ≤ 1,000 per app", append-only and immutability ALWAYS triggers, partial unique request index, grants to `sagat_app`, down that refuses while rows exist; storage classification entries. — Requirement 027-006, 032, 034, 035 — `crates/infra-postgres/migrations/`, `crates/infra-postgres/storage-classification.json` — evidence: migration up/down test, `runtime_privileges`, classification manifest test in `integration_security_multitenancy`.
- [ ] Task 027-011 Application ports `AppStore`, `AppSessionStore`, `AppComponentStore`, `AppDocumentCodec` and the PostgreSQL adapters using `begin_safely`. — Requirement 027-001, 034 — `crates/application/src/apps.rs`, `crates/infra-postgres/src/{apps.rs,app_sessions.rs}` — evidence: integration tests with real PostgreSQL, cross-tenant FK refusal.
- [ ] Task 027-012 Add optional `InvocationOrigin` to the declared Query/Update, start and payload-disclosure use cases; their stores insert `app.binding_invoked` in their own transaction; existing callers pass `None`. — Requirement 027-031 — `crates/application/src/{declared_operations.rs,runs.rs,payload_disclosure.rs}`, matching `crates/infra-postgres/src/` stores — evidence: existing `integration_workflow_primitives`, `integration_payload_classification` and durable-execution suites pass unchanged; new atomicity test.
- [ ] Task 027-013 [P] HTTP skeleton: `routes/apps.rs`, `routes/app_runtime.rs`, `dto_apps.rs`, error mapping to the reasons of errors.md. — Requirement 027-033 — `crates/api-http/src/` — evidence: `contract_rest_internal_apps` validates responses against OpenAPI.
- [ ] Task 027-014 [P] Spans and metrics with closed labels; a test that no label carries an identifier. — Requirement 027-030 — `crates/telemetry/src/metrics.rs`, `crates/application/src/apps/` — evidence: telemetry unit test.

## Phase 3 — User story 027-01 Build and publish (P1) — MVP

- [ ] Task 027-015 [User story 027-01] Catalog and drafts: create (quota), list filtered by audience/authoring, detail, tombstone, draft CAS, supersede on save. — Requirement 027-001, 005, 035 — `crates/application/src/apps/catalog.rs` — evidence: integration tests (conflict, quota zero refuses, tombstone refusals).
- [ ] Task 027-016 [User story 027-01] Validation with target resolution: workflow and operation exist, mapping vs `argsSchema`/`inputSchema`, accessibility rules, classification passing, encoded-field checks per 031's registry (`ENCODING_READ_BY_FORM`, `ENCODING_NOT_PRODUCIBLE`, `ENCODING_READ_BY_EXPRESSION`), `operation` kind refused. — Requirement 027-004, 011, 020, 028 — `crates/application/src/apps/publishing.rs` — evidence: negative corpus, each problem code once.
- [ ] Task 027-017 [User story 027-01] Publication transaction: version, targets, components, activation row, pointer, idempotency, audit. — Requirement 027-006 — `crates/infra-postgres/src/apps.rs` — evidence: integration (replay returns the same version; one audit), fault per statement in Task 027-054.
- [ ] Task 027-018 [P] [User story 027-01] Shared renderer for `text` (Markdown subset, no HTML), `table` (virtualized, truncation notice), `chart` (title + data table), `button`, `tabs`, `form` (026 form model), using tokens only; no-sample-data states. — Requirement 027-003, 016, 028, 029 — `frontend/apps/studio/src/features/apps/runtime/`, `src/styles/apps.css` — evidence: Vitest, `tokens.test.ts` extended to `apps.css`.
- [ ] Task 027-019 [User story 027-01] Studio Apps list and editor: palette, grid canvas operable by keyboard, outline alternative, inspector, bindings panel, server validation panel, publish dialog, leave guard, conflict dialog reuse. — Requirement 027-027, 028 — `frontend/apps/studio/src/features/apps/{list,editor}/`, `src/app/{routes.tsx,Shell.tsx}` — evidence: Vitest, axe in component tests.
- [ ] Task 027-020 [User story 027-01] Browser journey author → validate → publish → open, timed for Success criterion 027-001. — Requirement 027-001..006, 027 — `frontend/e2e/tests/internal-apps-author.spec.ts` — evidence: Playwright run with duration recorded.

## Phase 4 — User story 027-02 Operate with one's own authority (P1)

- [ ] Task 027-021 [User story 027-02] Sessions: open (`studio`, `preview`), 32-byte token, SHA-256 at rest, expiry = min(TTL, token expiry), end, quota, audit. — Requirement 027-014, 017 — `crates/application/src/apps/sessions.rs` — evidence: integration tests including database-clock expiry.
- [ ] Task 027-022 [User story 027-02] Session extractor: app session tokens accepted only on `/app-runtime/*`, refused elsewhere; JWTs refused on runtime routes; embedded session creation accepts an authorization code instead of a bearer token. — Requirement 027-014 — `crates/api-http/src/routes/app_runtime.rs`, `crates/api-http/src/extract.rs` — evidence: contract tests both directions.
- [ ] Task 027-023 [User story 027-02] Invocation dispatch for `query`, `update`, `start`, `listRuns`: pinned binding, argument validation, declared-workflow constraint, viewer authorization, derived keys `app:<app-id>:<binding-id>:<action-key>` (Decision 1365), per-session rate, namespace bucket once, session row read `FOR SHARE` in slot 1 of Architecture decision 0050's merged lock order (Decision 1646); reserve the `app:` prefix on every route that takes a caller-chosen key (`RESERVED_KEY_PREFIX`) and count pre-existing prefixed records in the migration (Gap 1373). — Requirement 027-011..013, 015 — `crates/application/src/apps/invocation.rs`, `crates/api-http/src/extract.rs`, `crates/api-http/src/routes/{execution.rs,declared_operations.rs}` — evidence: integration tests per kind; REST contract test that `startRun`, `updateRunState`, `updateExecutionChain` and every other key-taking route refuse an `app:` key.
- [ ] Task 027-024 [User story 027-02] Authorization matrix (4 roles × 5 kinds × own/other namespace/other tenant × 3 modes) and battery entries. — Requirement 027-013, 021, 034 — `tests/integration/internal-apps/authorization.rs` — evidence: Success criterion 027-002 table generated by the test.
- [ ] Task 027-025 [User story 027-02] Faults: duplicate and lost write response, same key different arguments, timeout vs Update race, revocation between read and write (`FOR SHARE`, held lock), control-plane restart mid-session, lost broker hint for an app-started run, app-started saga with failed compensation. — Requirement 027-015, 031 — `tests/fault/internal-apps/` — evidence: `fault_internal_apps` with `verify_run`/`assert_consistent`.
- [ ] Task 027-026 [P] [User story 027-02] Runtime UI: platform-written confirmation with target run id and the argument values to be sent (≤ 32 fields, 200 characters each, `secret` form fields masked), unavailable states with reasons, in-memory action keys, no automatic re-key, bounded polling without overlap, `Retry-After`. — Requirement 027-015, 019, 027 — `frontend/apps/studio/src/features/apps/runtime/` — evidence: Vitest with fake timers; snapshot of the confirmation content.
- [ ] Task 027-027 [User story 027-02] Draft preview sessions: labelled everywhere, writes confirmed. — Requirement 027-017 — application + `features/apps/editor/` — evidence: integration + Vitest.
- [ ] Task 027-028 [User story 027-02] Browser journey operate/deny (quickstart B1–B4). — Requirement 027-013, 015 — `frontend/e2e/tests/internal-apps-operate.spec.ts` — evidence: Playwright run.

## Phase 5 — User story 027-03 See only what one may see (P1)

- [ ] Task 027-029 [User story 027-03] `runResult` through the classified disclosure with explicit `reveal: [pii]`; withheld/omitted rendering; `secret` never; "Encrypted" placeholder for envelopes (031 registry read position, never decoded or sent to a frame); `private, no-store`. — Requirement 027-018, 020 — `crates/application/src/apps/invocation.rs`, `features/apps/runtime/` — evidence: integration with reveal grant on/off.
- [ ] Task 027-030 [User story 027-03] Canary suite: values at four levels, arguments, session tokens and frame capabilities searched in DOM snapshots, all browser storages, URLs, logs, spans and audit. — Requirement 027-018, 019, 030, 031 — `tests/e2e/internal-apps/canaries.rs`, `frontend/e2e/tests/internal-apps-disclosure.spec.ts` — evidence: Success criterion 027-003, zero hits.
- [ ] Task 027-031 [P] [User story 027-03] Lint rule forbidding storage APIs, cookies and service workers in `features/apps`; clearing on session/namespace change and sign-out. — Requirement 027-019 — `frontend/apps/studio/eslint.config.js` — evidence: lint fails on a seeded violation.

## Phase 6 — User story 027-04 Version, approve, roll back, promote, GitOps (P2)

- [ ] Task 027-032 [User story 027-04] App publication requests and decisions with the Architecture decision 0018 §4 rules. — Requirement 027-007 — `crates/application/src/apps/publishing.rs`, `crates/infra-postgres/src/apps.rs` — evidence: integration (author cannot decide, supersede, recount).
- [ ] Task 027-033 [User story 027-04] Activation and rollback with `expectedVersion` and `revokeSessions` in one transaction. — Requirement 027-008 — same files — evidence: integration + fault.
- [ ] Task 027-034 [User story 027-04] Promotion of the same canonical document with `MISSING_DEPENDENCY`. — Requirement 027-010 — same files — evidence: integration across two namespaces/environments; with Task 027-032, Task 027-033 and Task 027-036, Success criterion 027-005.
- [ ] Task 027-035 [P] [User story 027-04] Diff route and Studio versions/diff/request/rollback screens. — Requirement 027-009, 027 — `features/apps/editor/` — evidence: Vitest + browser journey.
- [ ] Task 027-036 [User story 027-04] Merge [manifest-apps.schema.json](contracts/manifest-apps.schema.json); `sagat` validate/diff/publish/promote for `apps` and `appComponents`; older-CLI refusal documented; Studio ↔ Git sync of app manifests is not part of this task (a later dependency on 028, C20). — Requirement 027-010, 037 — `docs/specs/011-gitops-versioning/contracts/manifest.schema.json`, `apps/cli/src/{manifest.rs,apps.rs}` — evidence: `apps/cli/tests/manifest.rs`, idempotent re-apply.

## Phase 7 — User story 027-05 Audience and permissions (P2)

- [ ] Task 027-037 [User story 027-05] Audience API, effect on the next invocation, list filtering, Studio screen. — Requirement 027-021, 022 — `crates/application/src/apps/policy.rs`, `features/apps/admin/` — evidence: Success criterion 027-006 tests.
- [ ] Task 027-038 [User story 027-05] Folder adoption (Requirement 027-036) behind the 029 capability: app visibility by the 029 evaluator; pending until 029 exists. — Requirement 027-036 — `crates/application/src/apps/` — evidence: contract test marked pending with reason until 029 lands.

## Phase 8 — User story 027-06 Embedding (P2)

- [ ] Task 027-039 [User story 027-06] Apps and sandbox host surfaces: exact `Host` selection, apps-host allowlist (runtime page, callback, `openAppSession`, `endAppSession`, `invokeAppBinding`, `mintAppComponentFrame`; `ROUTE_NOT_FOUND` otherwise), sandbox host serving only `getAppComponentFrame`, start-up refusal of every origin equality forbidden by Architecture decision 0062 decision 8 (Studio, apps, sandbox, `SAGAT_PUBLIC_FORMS_ORIGIN`), codec origins (`SAGAT_STUDIO_CODEC_ORIGINS`) only in the Studio policy, CSP builder with effective `frame-ancestors`; Studio CSP gains only `frame-src <sandbox origin>/v1/app-runtime/frames/`. — Requirement 027-023, 025 — `crates/api-http/src/{apps_surface.rs,studio.rs}` — evidence: header contract tests for every surface at every status code (200, 4xx, 404, 429, 5xx, 503), including routing misses.
- [ ] Task 027-040 [User story 027-06] Embedding settings, namespace app policy, deployment configuration (`SAGAT_APPS_ORIGIN`, `SAGAT_APPS_EMBED_ALLOWLIST`, `SAGAT_APPS_SANDBOX_ORIGIN`), `EMBED_ORIGIN_NOT_ALLOWED`, `EMBEDDING_UNAVAILABLE`, `COMPONENT_SANDBOX_UNAVAILABLE`. — Requirement 027-023, 024 — `crates/application/src/apps/policy.rs`, `apps/control-plane` config — evidence: integration.
- [ ] Task 027-041 [User story 027-06] Embedded sign-in: user-initiated popup, authorization code + PKCE; the callback page posts only `{code, state}` to the exact apps origin; the runtime accepts it only from the opened popup with its single-use `state`; session creation redeems the code server-side (configured issuer only, bounded like the existing JWKS fetch) and discards the token; callback COOP. — Requirement 027-014, 023 — `frontend/apps/studio/src/apps-main.tsx`, `src/auth/`, `crates/application/src/apps/sessions.rs` — evidence: Vitest (wrong origin, wrong source, replayed `state` ignored); journey with `dev-idp` asserting no issuer token in page memory, storage or network responses to the page.
- [ ] Task 027-042 [P] [User story 027-06] Compose overlay and Helm values for the apps host, the component sandbox host and ingress routing (Gap 1372). — Requirement 027-023, 025 — `infra/docker/`, `infra/helm/` — evidence: rendered chart test; compose smoke.
- [ ] Task 027-043 [User story 027-06] Browser embedding journey: allowed host works, refused host and Studio unframeable, host cannot read the session. — Requirement 027-023 — `frontend/e2e/tests/internal-apps-embedding.spec.ts` — evidence: Success criterion 027-007.

## Phase 9 — User story 027-07 Sandboxed custom components (P3)

- [ ] Task 027-044 [User story 027-07] Component upload: policy gate (needs a sandbox origin), size, UTF-8, forbidden sequences matched ASCII case-insensitively (`</SCRIPT`, `</Style`, `<!--`), digest dedupe, `uploaded_by` recorded, restrict deletion, quota. — Requirement 027-024 — `crates/application/src/apps/components.rs` — evidence: integration with the malicious corpus, including mixed-case sequences.
- [ ] Task 027-045 [User story 027-07] Frame capabilities and route: `mintAppComponentFrame` per mount (60 s, single use, ≤ 256 per session, never past the session), consumption in one conditional `UPDATE`, generated document, CSP hashes over exact bytes, sandbox headers on every response, route-template logging. — Requirement 027-025 — `crates/api-http/src/routes/app_runtime.rs`, `crates/infra-postgres/src/app_sessions.rs` — evidence: contract test recomputing hashes; second load `404`; expired and ended-session capabilities `404`; log canary.
- [ ] Task 027-046 [User story 027-07] Host frame manager implementing [component-frame.md](contracts/component-frame.md): source check, schema validation, size/rate, `ready` timeout, teardown on reload, write events through host confirmation. — Requirement 027-026 — `frontend/apps/studio/src/features/apps/frames/` — evidence: Vitest.
- [ ] Task 027-047 [User story 027-07] Frame data rules: classification passing (`allowPii`, `secret` never, Query/Update results as `pii`); data-flow computation of each component's `frame_level`; publisher and uploader rights checked at publication (`COMPONENT_AUTHOR_LEVEL`) and uploaders re-checked at session open; frame-taint analysis refusing tainted targets/arguments of bindings whose results reach a frame and of write bindings (`FRAME_TAINTED_FLOW`). — Requirement 027-026 — `crates/domain/src/apps/component.rs`, `crates/application/src/apps/publishing.rs`, `features/apps/frames/` — evidence: unit fixtures for each flow (state → `runResult` target → frame; state → update argument; event payload → start input), integration with a developer lacking `payload:read-internal` and with a revoked uploader.
- [ ] Task 027-048 [User story 027-07] Browser security suite with malicious bundles (fetch, storage, parent DOM, top/self navigation, flood, oversize, reuse of a spent frame URL) and the B5 scenario (a component steering a `runResult` read while an administrator views the app is refused at publication). — Requirement 027-024..026 — `frontend/e2e/tests/internal-apps-components.spec.ts` — evidence: Success criterion 027-008.
- [ ] Task 027-049 [User story 027-07] Merge the frame contract and Gap 1361 into the security architecture. — Requirement 027-025, 026 — `docs/architecture/security-and-sandbox.md` — evidence: review.

## Phase 10 — Polish and gates

- [ ] Task 027-050 Leased purge loop for sessions (`engine_leases`, `app-session-purge`), bounded batches. — Requirement 027-035 — `crates/scheduler/src/app_sessions.rs` — evidence: integration with two engines.
- [ ] Task 027-051 Quotas and ceilings suite: every row of the plan's table at its limit, zero refused. — Requirement 027-032 — `tests/integration/internal-apps/limits.rs` — evidence: Success criterion 027-011.
- [ ] Task 027-052 Accessibility: axe in light/dark/forced colours on editor and runtime, reflow at 320 px, keyboard-only authoring of the reference app. — Requirement 027-028, 029 — `frontend/e2e/tests/internal-apps-a11y.spec.ts` — evidence: Success criterion 027-009, Success criterion 027-010.
- [ ] Task 027-053 [P] Observability: spans and audit for every accepted/refused invocation, closed metric labels, redacted logs. — Requirement 027-030, 031 — `tests/integration/internal-apps/telemetry.rs` — evidence: Non-functional requirement 027-004.
- [ ] Task 027-054 Crash at each publication, activation, revocation and write commit point. — Requirement 027-006, 008, 031 — `tests/fault/internal-apps/commit_points.rs` — evidence: Success criterion 027-004.
- [ ] Task 027-055 [P] Benchmark of invocation overhead, session creation and render time on a declared environment. — Non-functional requirement 027-005 — `tests/performance/internal-apps/`, `tests/performance/reports/internal-apps.md` — evidence: report with environment and failures; no target claimed.
- [ ] Task 027-056 Runbook: apps and component sandbox origins and ingress, embedding allowlist, issuer registration of the apps callback, session revocation, purge, ingress access logs (frame paths are spent capabilities; keep them out of long retention), incident response for a malicious component (disable policy, revoke sessions). — Requirement 027-023, 025, 035 — `docs/runbooks/internal-apps.md` — evidence: review.
- [ ] Task 027-057 Documentation: Studio design addendum of the apps screens for owner review (Gap 1369), `docs/architecture/studio-ux.md`; hand traceability and index rows to the coordinator. — Requirement 027-027 — `docs/specs/007-workflow-studio/design/README.md`, `docs/architecture/studio-ux.md` — evidence: owner review recorded.
- [ ] Task 027-058 Regression: six-SDK conformance, contract baselines (`events.baseline.json`, `worker.baseline.json`) unchanged, Studio suites. — Requirement 027-037 — `tests/contract/sdk-conformance/` — evidence: `cargo test -p sagat-tests --test sdk_conformance --locked -- --ignored`, Success criterion 027-012.
- [ ] Task 027-059 Independent security and correctness reviews of the diff against this spec; findings fixed or recorded. — Non-functional requirement 027-001, 002 — review records — evidence: reviewer reports.
- [ ] Task 027-060 Gates: `cargo fmt --all -- --check`, clippy `-D warnings`, `python3 scripts/check-architecture.py`, `python3 scripts/check-agent-config.py`, contract checks, `npm` gates of `frontend/AGENTS.md`. — all — evidence: commands and outputs recorded.
- [ ] Task 027-061 Automate the [quickstart](quickstart.md) A–D and record each step's real result, including skips. — Requirement 027-010, 035 — `tests/e2e/internal-apps/quickstart.rs` — evidence: Success criterion 027-013.

## Dependencies and order

- Phase 1 → Phase 2 → User story 027-01 → User story 027-02 → User story 027-03 (the P1 MVP: an app over declared operations, authorized
  as the viewer, classification-aware). User story 027-04 and User story 027-05 follow User story 027-01; User story 027-06 needs User story 027-02; User story 027-07 needs User story 027-02
  and the namespace policy of Task 027-040.
- External: forms need feature 026's form model (Task 027-018); the `operation` kind stays refused until
  021/022; Task 027-038 waits for 029.
- `[P]` examples: Task 027-007/T027-009/T027-013/T027-014 in Phase 2; Task 027-018 beside Task 027-015..017;
  Task 027-026 beside Task 027-023.

## Implementation strategy

Deliver the MVP (User story 027-01–User story 027-03) behind the `apps` capability, then User story 027-04/US05, then embedding, then
components. Each increment merges its contracts, tests and documentation together; nothing is
advertised before its evidence exists.

## Follow-up tasks (2026-11-24)

- [ ] Task 027-062 Enable the `operation` binding kind once feature 022's standalone step admission (Requirement 022-023) is built: the kind resolves to that admission as the viewer, behind the capability `apps.operation-bindings`; `BINDING_CAPABILITY_UNAVAILABLE` until then. — Requirement 027-011, 013 — `crates/application/src/apps/invocation.rs` — evidence: integration test per role; the capability test. Depends on 022.

## Build slices (2026-11-24)

Two builders run the feature in parallel without touching the same crates or Studio folders. Slice 0 is serial and
comes first; the lanes then work against the merged contracts; the join tasks need both lanes.

| Slice | Tasks | Paths it may change | Starts after |
|---|---|---|---|
| 0, one builder | Task 027-002, Task 027-004, Task 027-005, Task 027-007 | `tests/Cargo.toml`, `contracts/`, `docs/specs/011-gitops-versioning/contracts/`, `frontend/apps/studio/src/api/schema.d.ts`, `tests/contract/security-multitenancy/rest/battery.rs`, `crates/domain/src/{identity,audit,quota}.rs`, `tests/contract/internal-apps/fixtures/` | pull request #275 (constitution 5.0.0) merged, so Task 027-001 can be ticked |
| Lane A, the server builder | A1: Task 027-006, 008, 009, 010, 011, 012, 013, 014. A2: Task 027-015, 016, 017, 021, 022, 023, the server parts of 027 and 029. A3: Task 027-032, 033, 034, 037, 038. A4: Task 027-039, 040, the server part of 041, 042, 044, 045, the publication part of 047, 050, 051, 053, 054, 055, 062 | `crates/domain/src/apps*`, `crates/infra-ir/src/apps/`, `crates/application/src/apps*` and the `InvocationOrigin` parameter in `crates/application/src/{declared_operations,runs,payload_disclosure}.rs`, `crates/infra-postgres` (the apps migration and stores), `crates/api-http` (apps, runtime and surface routes, `studio.rs`, `extract.rs`, `error.rs`), `crates/scheduler/src/app_sessions.rs`, `crates/telemetry`, `apps/control-plane`, `infra/` | slice 0 |
| Lane B, the clients builder | B1: Task 027-003, 018, 019, 026, 031. B2: the Studio parts of 027, 029 and 035, then Task 027-036 once A1's codec has merged. B3: the browser part of 041, 046, the frame-host part of 047 | `frontend/apps/studio/src/features/apps/`, `frontend/apps/studio/{apps.html,vite.config.ts,eslint.config.js}`, `src/apps-main.tsx`, new files in `src/ui/`, `frontend/e2e/tests/internal-apps*`, `apps/cli/src/{apps.rs,manifest.rs}` | slice 0 (B2's CLI part after A1) |
| Join | Task 027-020, 024, 025, 028, 030, 043, 048, 049, 052, 056 to 061 | tests, runbooks, documents | both lanes |

Across features: slice 0 of 027 and the foundational slice of 029 both change `crates/domain/src/{identity,audit,quota}.rs`
and the OpenAPI document, so they run one after the other, never at once. Lane B adds only new files to `src/ui/`, as
design 050's builders do, so the Studio branches do not edit the same primitives.

