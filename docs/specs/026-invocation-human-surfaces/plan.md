---
title: "Plan: Invocation and human-interaction surfaces"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 026, invocation and human-interaction surfaces, with the proof that closes each."
---

# Plan: Invocation and human-interaction surfaces

[data-model.md](data-model.md), [contracts/](contracts/), proposed
[Architecture decision 0061](../../adr/ADR-0061-link-bearers-hold-one-narrow-capability-and-never-decide.md).

Status: Proposed — not started; revised 2026-10-26 after the architecture and security reviews and the
coordinator decisions C1–C22. No task is ticked; a task is ticked only with the evidence it names
(a test and its real result, or a command and its output), recorded in a future `verification.md`.

Re-baselined on 2026-11-24 against `develop` (research.md, "Re-baseline against `develop`", Decisions
Decision 026-001 to Decision 026-017): tasks whose content changed say "revised 2026-11-24"; Tasks 026-069 to 026-078 are
new (Phase 12). Who builds what, in which order and in which crates: `plan.md`, "Build slices
(2026-11-24)". Wherever a task below says "five SDKs" or names five languages, read six: Rust joined
(feature 034).

**Format**: `T026-NNN [P?] [Story] Description — Files — Evidence — Traces`. `[P]`: can run in
parallel with the other `[P]` tasks of its phase (different files, no dependency). Tests are written
first and seen failing for the right reason (AGENTS.md rule 18). Suites: `tests/{contract,integration,
fault,e2e}/invocation-human-surfaces/`, targets `*_invocation_human_surfaces` in `tests/Cargo.toml`.

## Phase 1: Setup

- [ ] Task 026-001 Owner review of Architecture decision 0061 and Architecture decision 0068 and answers to Owner question 1320–Owner question 1322; record them in
  `docs/project/owner-decisions.md` and the ADR status — Files: `docs/adr/ADR-0061-*.md`, `docs/adr/ADR-0068-*.md`,
  `docs/project/owner-decisions.md` — Evidence: owner's recorded answer — Traces: Requirement 026-013..027, 031, 037, 042.
  (Revised 2026-11-24: decided under the delegation of Owner decision 2026-11-24-4. The ADR status blocks and
  the research register carry the decisions; the task is ticked when the coordinator's rows are in
  `docs/project/owner-decisions.md`, which is the evidence it names.)
- [ ] Task 026-002 [P] Add test targets `integration_`, `fault_`, `contract_rest_`, `contract_grpc_`,
  `e2e_`, `perf_invocation_human_surfaces` and their `main.rs` — Files: `tests/Cargo.toml`,
  `tests/{integration,fault,contract,e2e}/invocation-human-surfaces/main.rs` — Evidence: `cargo test -p
  sagat-tests --test integration_invocation_human_surfaces --no-run` builds — Traces: all.
- [ ] Task 026-003 [P] Slack/Teams stand-in receivers and an SMTP sink container pinned by digest,
  loopback-only, self-starting (AGENTS.md rule 16) — Files: `tests/support/receiver.rs`,
  `tests/support/smtp.rs` — Evidence: fixture self-test passes — Traces: Requirement 026-035..038.
- [ ] Task 026-004 [P] Select and pin the SMTP client crate (TLS-only, no default features) in
  `crates/infra-connectors`; dependency advisory audit — Files: `crates/infra-connectors/Cargo.toml`,
  `Cargo.lock` — Evidence: `cargo deny`/audit output clean — Traces: Requirement 026-038.

## Phase 2: Foundational (blocks every story)

- [ ] Task 026-005 Merge [openapi-fragment.yaml](contracts/openapi-fragment.yaml) and
  [errors.md](contracts/errors.md) into the canonical OpenAPI (marked `x-implemented: '026'` only when
  built) and the remediation table; add `STREAM_BUFFER_FULL` to the SDK catalog — Files:
  `contracts/openapi.yaml`, `sdks/error-catalog.json` — Evidence: contract
  lint in CI `contracts`; `contract_rest_invocation_human_surfaces` compatibility test (no removed or
  narrowed element); `(cd frontend/apps/studio && npm run api && npm run check:api)` — Traces: Requirement 026-046, 050.
- [ ] Task 026-006 Merge [workflow-ir-fragment.schema.json](contracts/workflow-ir-fragment.schema.json)
  into the canonical IR schema; extend the fixture corpus with old documents unchanged and new shapes;
  refuse the new fields while their capability is disabled — Files:
  `contracts/workflow.schema.json`, `crates/infra-ir/src/schema.rs`,
  `crates/infra-ir/tests/` — Evidence: schema corpus test, disabled-capability refusal test — Traces:
  Requirement 026-003, 013, 029, 033, 050.
- [ ] Task 026-007 Merge [worker-protocol.md](contracts/worker-protocol.md) into `worker.proto` and the
  protocol document; negotiate the new minor without changing older minors — Files:
  `contracts/worker.proto`, `docs/architecture/worker-runtime-protocol.md`,
  `crates/api-grpc/src/service.rs` — Evidence: `contract_grpc_invocation_human_surfaces` (older-minor
  worker served unchanged, new rpc refused below the minor) — Traces: Requirement 026-014, 050.
- [ ] Task 026-008 Merge [asyncapi-fragment.yaml](contracts/asyncapi-fragment.yaml); regenerate
  `events.baseline.json` only after reading the diff — Files:
  `contracts/events.asyncapi.yaml`, `events.baseline.json` — Evidence:
  `contract_asyncapi_events_webhooks_messaging` passes without the bless switch — Traces: Requirement 026-034, 036.
- [ ] Task 026-009 [P] Domain identity and quotas: `Permission::LinkRead`, `LinkManage` and role grants,
  `Subject::public_link`, the five quota resources — Files: `crates/domain/src/identity.rs`,
  `crates/domain/src/quota.rs` — Evidence: role-matrix unit tests; reserved actor refused by
  `Subject::parse` — Traces: Requirement 026-024, 043, 047.
- [ ] Task 026-010 [P] Domain types: form model, stream declarations, budgets and verdicts, link state
  machine and `LinkBearer` (no `authorize`), chat/e-mail destinations and kinds, Slack app binding,
  approval notify/summary/form/input — Files: `crates/domain/src/{forms,streams,public_links}.rs`,
  `crates/domain/src/outbound.rs`, `crates/domain/src/execution/approval.rs` — Evidence: unit and
  property tests (budget arithmetic per channel, pool and run); a compile-fail test that `LinkBearer`
  cannot become a `Principal` — Traces: Requirement 026-001, 013..016, 019, 022, 024, 029, 033, 035, 042.
- [ ] Task 026-011 IR codec and publication checks for `streams`, `emits`, `notify`, `summary`, `form`,
  `inputFormHints` and `form.hints` (revised 2026-11-24: hints left the schema), the design-043 subset of
  channel and approval form schemas (`STREAM_SCHEMA_OUTSIDE_SUBSET`, `FORM_SCHEMA_OUTSIDE_SUBSET`), the
  capability refusals of Task 026-070, summary expressions on the existing evaluator, reserved `sagat.` channel names, and
  the feature-031 encoded-location check (`ENCODING_READ_BY_FORM`) when 031 is present — Files:
  `crates/infra-ir/src/{convert,evaluator}.rs`, `crates/infra-schema/src/classification/publication.rs` —
  Evidence: codec round trip,
  every refusal reason of errors.md, carrier classification for stream, summary and form schemas —
  Traces: Requirement 026-003, 013, 029, 033.
- [ ] Task 026-012 Migrations, storage classification, grants and refusing down migrations for links
  (embed id, live-run cap, inline presets), streams (inline `data`, channel usage), approval channels,
  notification channels (`classification_set_by`, Slack columns, the global interactive index), Slack
  app bindings and chat identities (consumed codes through a `SECURITY DEFINER` function; registry
  entries of data-model.md; revised 2026-11-24: `runs.public_link_id` and its counters, `run_stream_attempts`,
  no foreign key from stream tables to `runs`, every CHECK `NOT VALID` then validated by a later migration,
  timestamps after the newest on `develop` at merge) — Files: `crates/infra-postgres/migrations/<next>_*.{up,down}.sql`,
  `crates/infra-postgres/storage-classification.json` — Evidence: migration up/down tests, manifest test
  in `integration_security_multitenancy` (`run_stream_events.data` classified `content`),
  `tests/integration/platform-foundation/runtime_privileges` (no direct `UPDATE` on codes) — Traces:
  Requirement 026-015, 021, 022, 030, 035, 042, 044, 047.
- [ ] Task 026-013 [P] Telemetry vocabulary: span names, metric names and closed label enums of the plan —
  Files: `crates/telemetry/src/`, `crates/application/src/telemetry.rs` — Evidence: label-set unit tests
  — Traces: Requirement 026-045.

**Checkpoint**: contracts merged, schema and domain ready.

## Phase 3: User story 026-01 — Start a run from a generated form (P1) 🎯 MVP

- [ ] Task 026-014 [P] [User story 026-01] Form-model walker and form hint validation per
  [form-model.md](contracts/form-model.md), over the schema positions of the design-043 pre-check
  (revised 2026-11-24, Task 026-075) — Files: `crates/infra-schema/src/forms.rs` — Evidence:
  unit and property tests (determinism, each keyword, unsupported optional/required, bounds,
  encrypted marker, `secret` never prefilled) — Traces: Requirement 026-001..004, 006.
- [ ] Task 026-015 [User story 026-01] Form service and `getStartForm` route — Files: `crates/application/src/forms.rs`,
  `crates/api-http/src/routes/forms.rs` — Evidence: `integration_invocation_human_surfaces forms::*`
  (authorization, foreign version 404, reasons, cache bound) — Traces: Requirement 026-001, 002, 043, 044.
- [ ] Task 026-016 [User story 026-01] Studio form renderer and *Start run* defaulting to the form with the JSON fallback
  — Files: `frontend/apps/studio/src/features/forms/`, `frontend/apps/studio/src/features/runs/StartRun.tsx`
  — Evidence: Vitest (levels as text, write-only secret, no value in any storage or URL, one key per
  form, pointer errors) — Traces: Requirement 026-004, 005, 049.
- [ ] Task 026-017 [User story 026-01] Browser journey and accessibility — Files: `frontend/e2e/tests/start-form.spec.ts`
  — Evidence: real-browser run with axe WCAG AA checks, keyboard only — Traces: Success criterion 026-001, Success criterion 026-014.

## Phase 4: User story 026-02 — Call a workflow and wait (P1) 🎯 MVP

- [ ] Task 026-018 [User story 026-02] Invocation use cases, `RunWaiters` port, in-process registry woken by the
  `run.finished` and feature-022 `run.result_returned` hints (every replica subscribes without a queue
  group) and one batched status poll — Files: `crates/application/src/invocation.rs`,
  `crates/api-http/src/streams.rs`, `crates/infra-postgres/src/execution.rs`, `apps/control-plane/src/` —
  Evidence: unit tests of the registry bounds; integration test asserting no pool connection is held
  while waiting; two-replica test that the replica holding the waiter is woken — Traces: Requirement 026-007..009.
- [ ] Task 026-019 [User story 026-02] `executeRun` and `getRunOutcome` routes — Files:
  `crates/api-http/src/routes/invocation.rs` — Evidence: `integration_invocation_human_surfaces
  invocation::*` (200, 202 + Location, replay, 409, `WAITER_LIMIT` before admission, wait clamp) —
  Traces: Requirement 026-007, 008, 043.
- [ ] Task 026-020 [User story 026-02] Outcome content through the feature-016 result projection; `reveal` audit; closed
  failure codes; reserved `EARLY_RETURN` — Files: `crates/application/src/invocation.rs`,
  `crates/application/src/payload_disclosure.rs` — Evidence: audience × level matrix with canaries;
  `payload.pii_revealed` in the read transaction — Traces: Requirement 026-010, 011, Success criterion 026-006.

## Phase 5: User story 026-03 — Workflow Streams (P1) 🎯 MVP

- [ ] Task 026-021 [User story 026-03] `AppendStreamEvents` (revised 2026-11-24: the fence of Task 026-073, validation by the
  design-043 validator before the transaction, the storage class of Task 026-071): lease check, `emits`, reserved `sagat.` names, schema,
  secret scan, head allocation, deduplication, channel budget, author and reserved pools, per-run hard
  ceiling and rate; refusal never fails the step; data inline — Files: `crates/api-grpc/src/service.rs`,
  `crates/api-grpc/src/limits.rs`, `crates/application/src/streams.rs`,
  `crates/infra-postgres/src/streams.rs` — Evidence: `contract_grpc_invocation_human_surfaces streams::*`,
  integration tests for every refusal and scope of worker-protocol.md, and a test that an append changes
  no run version, journal, outbox, `telemetry_pending` or expression input (Architecture decision 0068) — Traces:
  Requirement 026-014, 015, 019.
- [ ] Task 026-022 [User story 026-03] `streamRunEvents` SSE and page: `<epoch>.<offset>` cursors, `Last-Event-ID`,
  channel filter, `attempts` snapshot, `superseded`/`settled` control events, `reset` on an epoch
  mismatch, `end`, `reconnect`, ping, subscription counters and membership recheck — Files:
  `crates/api-http/src/routes/streams.rs`, `crates/api-http/src/streams.rs` — Evidence: integration tests
  for resume after 50 random disconnects, a second attempt while connected, a cursor of another epoch,
  `end` after the last event, 429 at the ceiling — Traces: Requirement 026-016, 017, Success criterion 026-005.
- [ ] Task 026-023 [User story 026-03] Stream disclosure per subscriber audience and reveal audit at open and recheck —
  Files: `crates/application/src/streams.rs` — Evidence: canary matrix (viewer, operator, grant holder;
  `secret` never sent) — Traces: Requirement 026-018, Success criterion 026-006.
- [ ] Task 026-024 [P] [User story 026-03] Retention purge, one run per transaction, data deleted with the rows, byte
  release; registry entry in feature 020's content-store registry — Files: `crates/scheduler/src/passes.rs`,
  `crates/infra-postgres/src/streams.rs` — Evidence: integration test: the tenant's content bytes before
  the first append equal those after the purge; erasure deletes at once — Traces: Requirement 026-021.
- [ ] Task 026-025 [P] [User story 026-03] Script publishing through feature 023's reserved, capability-gated
  `stream.append` host call: the supervisor appends under the attempt's lease — Files:
  `apps/sandbox-runner/src/`, `runners/` — Evidence: `integration_inline_code_sandbox_containers` scenario
  publishing under the lease; refusal after lease end; refusal when the capability is not granted —
  Traces: Requirement 026-020, Gap 1332.
- [ ] Task 026-026 [User story 026-03] Studio *Streams* tab: list per channel, progress display, latest attempt by default,
  resume, unavailable states — Files: `frontend/apps/studio/src/features/runs/StreamsTab.tsx`,
  `frontend/e2e/tests/streams.spec.ts` — Evidence: Vitest + real-browser journey with WCAG checks —
  Traces: Requirement 026-049, Success criterion 026-014.

**Checkpoint**: MVP (User story 026-01–User story 026-03) independently demonstrable.

## Phase 6: User story 026-04 — Public form links (P2)

- [ ] Task 026-027 [User story 026-04] Link management use cases, store and routes: create (quota `public_links` default
  0, owner holds `run:start`, public-forms origin configured, required live-run cap, embed id), edit with
  revisions, pause/resume/rotate/revoke, list without tokens — Files:
  `crates/application/src/public_links.rs`, `crates/infra-postgres/src/public_links.rs`,
  `crates/api-http/src/routes/public_links.rs` — Evidence: integration tests incl. idempotent management
  replay and every validation reason, including 031's `ENCODING_READ_BY_FORM` — Traces: Requirement 026-022, 043,
  047.
- [ ] Task 026-028 [P] [User story 026-04] Token generation, hashing, fragment URL, rotation; redaction of the token in
  every log path — Files: `crates/application/src/public_links.rs`, `crates/telemetry/src/` — Evidence:
  unit tests; log canary test with the token — Traces: Requirement 026-023.
- [ ] Task 026-029 [User story 026-04] Public-forms origin: Host-based mounting of the anonymous router (no bearer
  extractor) and the public build only on that origin, `404` on the Studio origin, start-up refusal of
  equal origins; per-process guard keyed on the peer address (forwarded headers only from configured
  trusted proxies); durable per-link and per-namespace buckets; `getPublicForm` — Files:
  `crates/api-http/src/routes/public.rs`, `crates/api-http/src/public_site.rs`,
  `crates/api-http/src/limits.rs`, `apps/control-plane/src/` — Evidence: contract tests: the same 404 for
  each unusable state; refusal before the database for malformed tokens (counted queries); spoofed
  `X-Forwarded-For` ignored without trusted proxies; Studio-origin 404; the bucket debit commits
  before the admission transaction and is not refunded by a later refusal — Traces: Requirement 026-025, 027.
- [ ] Task 026-030 [User story 026-04] `LinkBearer` submission admission (T2) in the merged lock order of Architecture decision 0050
  (decision 7: link row in slot 1, receipt in 2, owner membership and namespace in 4a, pool count
  with slot 6's active-run admission, usage rows last; buckets debited in their own decision before):
  presets merge,
  exposed-field check (`FORM_INPUT_INVALID`), owner and 029 recheck, live-run cap and namespace pool
  counts, derived receipt token, `system:public-link:<id>` actor, `runs.public_link_id` (revised 2026-11-24:
  not `runs.origin`, Task 026-074), the run input gate as the creator `public_link` (Task 026-069) — Files:
  `crates/application/src/public_links.rs`, `crates/infra-postgres/src/public_links.rs` — Evidence:
  integration tests (one run per key, replay returns the same receipt token, conflict, foreign fields
  refused); unit test that the bearer authorizes no `Permission` — Traces: Requirement 026-024, 025, 026, Architecture decision 0061.
- [ ] Task 026-031 [User story 026-04] Races and abuse: owner demotion and link revocation versus submission (both commit
  orders, barriers not sleeps), cap and pool races (live-run cap of 2 under 10 concurrent submissions;
  members still start runs when the public pool is full), alert `PUBLIC_LINK_OWNER_UNAUTHORIZED`,
  refusal audit collapsing, no address in audit/logs/spans — Files:
  `tests/fault/invocation-human-surfaces/links.rs`, `crates/scheduler/src/monitor.rs` — Evidence: fault
  suite results — Traces: Requirement 026-025, 028, Success criterion 026-007.
- [ ] Task 026-032 [P] [User story 026-04] Receipt endpoint and `public-fields-v1` disclosure, including feature 025's
  model-output floor for model-written fields — Files: `crates/api-http/src/routes/public.rs`,
  `crates/application/src/public_links.rs` — Evidence: canary tests: only `public` result fields, a
  model-written field annotated `public` withheld when its transcript was `pii`, no run id, no failure
  code — Traces: Requirement 026-026, Success criterion 026-006.
- [ ] Task 026-033 [User story 026-04] Public page entry under `/f/{embedId}` on the public-forms origin with per-link
  `frame-ancestors` (`'none'` for unknown or unusable links; origins and CSP per Architecture decision 0062), and Studio
  link management — Files: `frontend/apps/studio/src/public/`,
  `frontend/apps/studio/src/features/public-links/`, `crates/api-http/src/public_site.rs`,
  `frontend/e2e/tests/public-link.spec.ts` — Evidence: real-browser journey without an account; framing
  refused from another origin and from an origin approved only for another tenant's link; header test on
  every status code; WCAG checks — Traces: Requirement 026-027, 049.

## Phase 7: User story 026-06 — Notification channels (P2)

- [ ] Task 026-034 [User story 026-06] Channel management as outbound subscription variants: settings, secret bindings,
  Slack app binding reference, `maxClassification` (default `public`; `internal` needs
  `payload:read-internal`; `pii` the reveal grant and `classification_set_by`), `runFilter`, quota,
  health, `NOTIFICATION_DESTINATION_DENIED` — Files: `crates/application/src/notifications.rs`,
  `crates/infra-postgres/src/outbound.rs`, `crates/api-http/src/routes/notifications.rs` — Evidence:
  integration tests incl. recipients hidden from `event:read`-only callers — Traces: Requirement 026-035, 036, 039.
- [ ] Task 026-035 [P] [User story 026-06] Slack, Teams and SMTP adapters through the egress guard with escaping, bounds
  and closed outcome mapping — Files: `crates/infra-connectors/src/{chat,email}.rs`,
  `crates/infra-connectors/src/publish.rs` — Evidence: adapter tests against the stand-ins (header
  injection, mrkdwn/HTML escaping, provider text never logged, TLS required) — Traces: Requirement 026-037, 038.
- [ ] Task 026-036 [User story 026-06] Delivery rendering at send time, `provider_ref`, fan-out of `run.finished` and alerts
  with SQL filters in the fact transaction, *Send test message*; Studio channel page — Files:
  `crates/scheduler/src/deliveries.rs`, `crates/infra-postgres/src/{execution,operations}.rs`,
  `frontend/apps/studio/src/features/integrations/` — Evidence: integration tests (one delivery per
  channel and event, test message via pipeline); Vitest — Traces: Requirement 026-036, 037, 039, 049.

## Phase 8: User story 026-05 — Approval through channels (P2)

- [ ] Task 026-037 [User story 026-05] Approval declarations end to end: builders' document, publication checks, summary
  expression bounds, summary level ≥ source level (`SUMMARY_LEVEL_BELOW_SOURCE`, 025's floor for
  model-written sources), form carrier — Files: `crates/infra-ir/src/convert.rs`,
  `crates/domain/src/execution/approval.rs`, `crates/infra-schema/src/classification/publication.rs` —
  Evidence: publication tests for each reason — Traces: Requirement 026-029, 033.
- [ ] Task 026-038 [User story 026-05] Opening transaction (T5): summary evaluation and storage, one delivery and one
  decision link per active target, skipped targets audited and alerted, evaluation failure recorded —
  Files: `crates/application/src/approval_progress.rs`, `crates/infra-postgres/src/approval_progress.rs`
  — Evidence: integration tests incl. missing/paused channel and failing summary — Traces: Requirement 026-030.
- [ ] Task 026-039 [User story 026-05] Decision links: token and MAC, `SAGAT_LINK_KEYS` with rotation, validity in
  infrastructure time plus `PENDING`, `resolveApprovalLink` (cheap refusal, tenant check, 029 visibility
  when enabled, audience projection) — Files: `crates/application/src/approval_links.rs`,
  `crates/api-http/src/routes/operations.rs`, `apps/control-plane/src/` — Evidence: unit tests (forgery,
  truncation, rotated key, removed key, validity never compared with the approval deadline);
  integration tests (foreign tenant 404) — Traces: Requirement 026-031, 032.
- [ ] Task 026-040 [User story 026-05] Decision with input (T6) and settlement deliveries (T6/T7): validation
  (`DECISION_INPUT_INVALID`), fingerprint with input, server-derived `via`, links closed,
  `approval.settled` edit or follow-up, every owner kind including 025 `AGENT_TOOL_CALL`, no rows for
  draft test runs — Files: `crates/application/src/approval_progress.rs`,
  `crates/infra-postgres/src/approval_progress.rs`, `crates/api-http/src/routes/primitives.rs` —
  Evidence: integration tests (replay, changed input 409, missing required input, later step reads
  `steps.<node>.output.input`); compatibility test that a request without input hashes byte-identically
  to the pre-feature fingerprint and an in-flight retry across the upgrade replays — Traces: Requirement 026-030,
  033, 034.
- [ ] Task 026-041 [User story 026-05] Studio decision page: sign-in with the token kept in `sessionStorage` only across
  the redirect, fragment cleared, audience summary, form, per-page decision key, link token sent (never a
  client `via`), forwarded-link notice — Files: `frontend/apps/studio/src/features/approvals/DecidePage.tsx`,
  `frontend/e2e/tests/approval-decide.spec.ts` — Evidence: real-browser journey: ineligible, initiator,
  cross-tenant, eligible with form; storage inspection after return; WCAG checks — Traces: Requirement 026-032,
  049, Success criterion 026-009.

## Phase 9: User story 026-07 — Per-workflow OpenAPI (P2)

- [ ] Task 026-042 [P] [User story 026-07] Deterministic generator specializing the generic operations — Files:
  `crates/infra-schema/src/openapi.rs` — Evidence: byte-identical output test; OpenAPI 3.1 lint in a
  contract test — Traces: Requirement 026-040.
- [ ] Task 026-043 [User story 026-07] `getWorkflowOpenApi` route with `ETag`/`304`, and the agreement corpus (generated
  valid and invalid requests against the server) — Files: `crates/api-http/src/routes/versioning.rs`,
  `tests/contract/invocation-human-surfaces/openapi.rs` — Evidence: 100 % agreement on the corpus —
  Traces: Requirement 026-041, Success criterion 026-011.

## Phase 10: User story 026-08 — Decide inside Slack (P3)

- [ ] Task 026-044 [User story 026-08] Slack app bindings and identity linking: `auth.test` registration and
  re-verification, global interactive `(team, channel)` index, single-use ≥ 128-bit codes consumed
  through the `SECURITY DEFINER` function, team check, per-team rate limit, pending link confirmed only
  by the subject in the Studio, revocation on membership removal — Files:
  `crates/application/src/chat_identity.rs`, `crates/infra-postgres/src/chat_identity.rs`,
  `crates/infra-connectors/src/chat.rs`, `frontend/apps/studio/src/features/integrations/` — Evidence:
  integration tests (second tenant binding the same interactive channel refused, code reuse, code from
  another workspace, stolen code without confirmation, expiry, membership removal) — Traces: Requirement 026-042.
- [ ] Task 026-045 [User story 026-08] Slack requests at `/v1/chat/slack/apps/{bindingId}/requests`: signature with the
  binding's secret before the database, inbox admission, tenant only from the decision-link row and
  matched to the binding's tenant, team and channel, identity lookup inside that tenant, dispatcher
  decision, ephemeral replies via the pipeline — Files: `crates/api-http/src/routes/chat.rs`,
  `crates/scheduler/src/events.rs` — Evidence: tests for bad and stale signatures and unknown bindings
  (uniform 401), replay (one decision), unlinked/pending and ineligible (no decision), a button value
  naming another tenant's link (refused, audited in the binding's tenant only) — Traces: Requirement 026-042,
  Success criterion 026-015.

## Phase 11: Polish and gates (rule 9 and Definition of Done)

- [ ] Task 026-046 Fault: stream appends — lost response replay, lease expiry mid-batch, append versus
  completion with a held lock, duplicate batches — Files: `tests/fault/invocation-human-surfaces/streams.rs`
  — Evidence: suite results; offsets gap-free — Traces: Success criterion 026-004, Non-functional requirement 026-003.
- [ ] Task 026-047 Fault: crash at each commit point of T1–T11 (injected failure per statement), the
  wait-deadline/terminal race and the decision/expiry race — Files:
  `tests/fault/invocation-human-surfaces/crashes.rs`, `races.rs` — Evidence: suite results with
  `verify_run`/`assert_consistent` — Traces: Success criterion 026-008, Success criterion 026-009.
- [ ] Task 026-048 Fault: restart of control plane and engine during waits, streams and decision pages; lost
  `run.finished` hint; NATS unavailable — Files: `tests/fault/invocation-human-surfaces/restart.rs` —
  Evidence: suite results; zero duplicate runs — Traces: Success criterion 026-002, Non-functional requirement 026-003.
- [ ] Task 026-049 Fault: new destinations — acknowledgement lost, credential unavailable, `DEAD` at the
  limit, redrive, auto-disable, egress denial, reveal grant revoked behind a `pii` channel (paused before
  the next `pii` delivery) — Files: `tests/fault/invocation-human-surfaces/deliveries.rs` — Evidence: suite
  results — Traces: Requirement 026-039, Success criterion 026-010.
- [ ] Task 026-050 Quota and ceiling exhaustion at and one past every limit of the plan — Files:
  `tests/integration/invocation-human-surfaces/ceilings.rs` — Evidence: typed refusal per row — Traces:
  Requirement 026-047, Success criterion 026-012.
- [ ] Task 026-051 Security battery over every new operation (anonymous included), cross-tenant opacity,
  token/secret/value canaries in responses, logs, spans and audit; independent `security-reviewer` pass
  — Files: `tests/contract/security-multitenancy/rest/battery.rs`, `tests/support/canary.rs` — Evidence:
  battery result; review notes — Traces: Non-functional requirement 026-001, 002, Success criterion 026-013.
- [ ] Task 026-052 Update the threat model for the anonymous and chat trust boundaries — Files:
  `docs/architecture/security-and-sandbox.md` — Evidence: reviewed diff — Traces: Requirement 026-024, 042.
- [ ] Task 026-053 Runtime-role sweep over the new suites — Evidence: `SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo
  test -p sagat-tests --test integration_invocation_human_surfaces` result — Traces: Requirement 026-044.
- [ ] Task 026-054 Telemetry tests: every span, metric and audit action present with closed labels, no
  values — Files: `tests/integration/invocation-human-surfaces/telemetry.rs` — Evidence: suite result —
  Traces: Requirement 026-045, Success criterion 026-018.
- [ ] Task 026-055 [P] `sdks/SPEC.md` additions and TypeScript and Go clients, worker publishing and builders
  — Files: `sdks/SPEC.md`, `sdks/typescript/`, `sdks/go/` — Evidence: per-SDK unit tests and lints of
  `sdks/AGENTS.md` — Traces: Requirement 026-048.
- [ ] Task 026-056 [P] Python, C#, Java and Rust clients, worker publishing and builders (revised 2026-11-24: Rust
  added; the four lock files of the Rust SDK move together) — Files: `sdks/python/`,
  `sdks/dotnet/`, `sdks/java/`, `sdks/rust/` — Evidence: per-SDK unit tests and lints — Traces: Requirement 026-048.
- [ ] Task 026-057 Conformance scenarios of [sdk-conformance.md](contracts/sdk-conformance.md) with
  reviewed goldens — Files: `tests/contract/sdk-conformance/scenarios/`, `expected/` — Evidence:
  `SAGAT_SDK_SCENARIO=<name> cargo test -p sagat-tests --test sdk_conformance -- --ignored` for each,
  five languages, rerun without bless — Traces: Success criterion 026-003.
- [ ] Task 026-058 Compatibility: previous-release SDK clients and workers, the previous Studio build and the
  old fixture corpus against the new server; down-migration refusals — Evidence: `SAGAT_SDK_SOURCE_ROOT`
  run and migration tests — Traces: Requirement 026-050, Success criterion 026-019.
- [ ] Task 026-059 [P] CLI commands of the plan — Files: `apps/cli/src/` — Evidence: CLI tests in
  `tests/e2e/invocation-human-surfaces/cli.rs` — Traces: Requirement 026-007, 008, 017, 022, 040.
- [ ] Task 026-060 [P] Runbooks and architecture documents — Files: `docs/runbooks/invocation.md` (new:
  waits, streams, public links, channels, decision-link keys, erasure boundary Gap 1330),
  `docs/runbooks/{events,workflow-primitives,payload-classification,studio}.md`,
  `docs/architecture/{studio-ux,observability-slo,storage-and-events}.md` — Evidence: reviewed diff;
  `contract_developer_experience` passes — Traces: Non-functional requirement 026-002.
- [ ] Task 026-061 Benchmark harness and report (wake-up latency by path, batched poll cost at 2,000
  waiters, append throughput, publish-to-SSE latency, refusal cost) — Files:
  `tests/performance/invocation-human-surfaces/`, `tests/performance/reports/invocation-human-surfaces.md`
  — Evidence: report with environment and failures — Traces: Non-functional requirement 026-006, Success criterion 026-016.
- [ ] Task 026-062 Architecture and workspace gates — Evidence: `cargo fmt --check`, `cargo clippy
  --workspace --all-targets --locked -- -D warnings`, `python3 scripts/check-architecture.py`,
  `python3 scripts/check-agent-config.py` outputs — Traces: constitution II.
- [ ] Task 026-063 [P] Studio gates: design tokens only, generated client parity, a11y suite — Evidence:
  `npm --prefix frontend run test`, `npm run check:api`, `frontend/e2e/tests/a11y.spec.ts` — Traces:
  Requirement 026-049, Success criterion 026-014.
- [ ] Task 026-064 Reproduce [quickstart.md](quickstart.md) happy and failure scenarios on a clean stack
  and record the output — Evidence: recorded transcript — Traces: Definition of Done.
- [ ] Task 026-065 Dependency hooks: contract tests that `EARLY_RETURN` and route waits are never produced
  without features 022/021, that a waiter wakes on 022's `run.result_returned` hint and, with the hint
  dropped, at the next poll, and that a route returns a result only with `public-fields-v1`; update
  those drafts' dependency sections when they are integrated (revised 2026-11-24, Decision 026-010: the
  route wait waits on the inbox event through `event_deliveries`, then on the run; a refused dispatch answers
  `422` with `field` `/`; feature 021 refuses `mode: wait` until `synchronous-routes-v1` is active) —
  Files: `tests/contract/invocation-human-surfaces/hooks.rs` — Evidence: test result — Traces:
  Requirement 026-011, 012, Success criterion 026-017.
- [ ] Task 026-066 Final verification record and traceability rows — Files:
  `docs/specs/026-invocation-human-surfaces/verification.md`, `docs/project/traceability.md` — Evidence: every
  command and result, failures and skips stated — Traces: all.
- [ ] Task 026-067 Amendment to feature 016 (coordinator decision C6): add the three carriers of the spec's
  "Amendment to feature 016" (stream channel schemas, approval summary schema, approval form schema) to
  the single consolidated amendment of Requirement 016-002 and classification rules version 2 kept in
  `SPECIFICATION-INDEX.md`, opened by the first parity feature implemented — Files:
  `docs/specs/016-payload-classification/spec.md` (through that amendment),
  `crates/infra-schema/src/classification/`
  — Evidence: reviewed amendment; classification walker tests for the three carriers — Traces:
  Requirement 026-013, 029, 033.
- [ ] Task 026-068 Cross-feature registries (coordinator decisions C1, C7, C8): declare this feature's rules
  in feature 018's reset-rule registry (stream events not copied; decision input `COPY`; notification
  side rows rematerialized through a new opening), feature 031's encoded-field registry and feature 020's
  content-store registry — Files: `docs/specs/018-schedules-bulk-operations/contracts/journal-and-events.md`,
  the 031 and 020 registries (through their owners) — Evidence: a reset fixture showing an empty stream
  log and a fresh notification for a reopened approval — Traces: Requirement 026-006, 021, 030.

## Phase 12: Re-baseline of 2026-11-24 (new tasks)

- [ ] Task 026-069 Design 043 and feature 022 creator rows: the coordinator writes this feature's rows into
  design 043's Technical Plan 1 and feature 022's "Run creators" (research.md, Decision 026-017) before
  their code; `Creator::PublicLink` (label `public_link`); the public-link refusal filter (field and rule
  only inside an exposed pointer); `executeRun` checked before any waiter — Files:
  `docs/specs/043-run-input-validation/design.md` (coordinator), `crates/application/src/run_input.rs`,
  `crates/application/src/invocation.rs`, `crates/application/src/public_links.rs` — Evidence: one test per
  row that fails when the creator bypasses the gate (design 043 Requirement 043-016), seen failing first; an
  anonymous refusal that names no field outside the exposed pointers — Traces: Requirement 026-005, 007, 025, 052.
- [ ] Task 026-070 Fleet capabilities: `form-hints-v1`, `workflow-streams-v1`, `notification-channels-v1`,
  `approval-channels-v1`, `public-links-v1`, `synchronous-routes-v1` in the instance registry, and the
  refusals of publication and creation while a requirement is not active (the `*_DISABLED` reasons of
  `contracts/errors.md`) — Files: `crates/application/src/instances.rs`, `crates/infra-ir/src/`, the creation
  use cases — Evidence: a registry test per capability; publication refused before activation and accepted
  after — Traces: Requirement 026-050.
- [ ] Task 026-071 Storage class `workflow_stream` and tenant quota `tenant_stream_bytes` (Decision 026-007), with
  the Architecture decision 0027 amendment written first, as feature 041 did for `step_log` — Files: `docs/adr/ADR-0027-*.md`
  (amendment, coordinator), `crates/infra-postgres/migrations/`, `crates/domain/src/quota.rs` — Evidence:
  accounting test (bytes before the first append equal bytes after the purge, in the new class); a stream
  that exhausts `tenant_stream_bytes` leaves a run completion with output unaffected; no append takes the
  tenant usage row before commit (lock observation test) — Traces: Requirement 026-019, 021.
- [ ] Task 026-072 NATS subscriber for waiter hints: the `RunOutcomeHints` port and its `crates/infra-nats`
  adapter (core subscription, no queue group, every replica) — Files: `crates/application/src/invocation.rs`,
  `crates/infra-nats/src/` — Evidence: two-replica test that the replica holding the waiter is woken; a test
  with NATS absent served by the poll alone — Traces: Requirement 026-009.
- [ ] Task 026-073 Stream attempt fence without locks on `steps` or `runs` (Decision 026-006): `run_stream_attempts`,
  the `final` batch, the close by a feed read and by the maintenance pass, `settled` and `superseded` only
  after the close — Files: `crates/infra-postgres/src/streams.rs`, `crates/application/src/streams.rs`,
  `crates/scheduler/src/` (maintenance close) — Evidence: barrier test (an append holding its attempt row
  while the step completes: its events precede `settled`; an append after the close is `STALE_ATTEMPT`); the
  design-038 work budget unchanged; a lock observation test that an append never waits on `steps` or `runs`
  — Traces: Requirement 026-014, 016, Success criterion 026-004, Success criterion 026-005.
- [ ] Task 026-074 `runs.public_link_id` and `public_link_active_counts` kept by triggers with `WHEN` clauses
  (Decision 026-004) — Files: `crates/infra-postgres/migrations/`, `crates/infra-postgres/src/public_links.rs`,
  `crates/infra-postgres/src/quotas.rs` — Evidence: counts equal a recount after 10 concurrent submissions and
  run ends; a run without a link fires no counting trigger (statement count); the private-run guard still
  refuses a stray `origin` — Traces: Requirement 026-022, 025.
- [ ] Task 026-075 Form hints beside the schema (`inputFormHints`, `form.hints`) and the form walker over design
  043's subset: nullable fields, `multipleOf`, `minProperties` and `maxProperties`, `pattern` shown but not
  evaluated, `SCHEMA_UNUSABLE` (Decisions 026-001 and 026-002) — Files: `crates/infra-schema/src/forms.rs`,
  `crates/infra-ir/src/` — Evidence: property test that every model the walker renders is of a schema the
  043 pre-check accepts; a schema carrying `x-sagat-form` is refused as 043 refuses it; a hint edit leaves
  the schema digest unchanged — Traces: Requirement 026-002, 003.
- [ ] Task 026-076 Pinned OpenAPI tests learn `x-extended: '026'` (Decision 026-014) — Files:
  `tests/contract/payload-classification/openapi.rs`, `tests/contract/iceberg-writes/openapi.rs` — Evidence:
  both tests pass without a bless switch; the reviewed one-operation diff of `decideWorkflowApproval` quoted
  in their comments — Traces: Requirement 026-050, Non-functional requirement 026-004.
- [ ] Task 026-077 The `pii` channel ceiling (the `pii` part of Requirement 026-039) — Owner-gate: Owner question 1081 — Files:
  `crates/application/src/notifications.rs`, `crates/scheduler/src/deliveries.rs` — Evidence: as Task
  026-049's reveal-grant case — Traces: Requirement 026-039, Success criterion 026-010. Until Owner question 1081 is answered,
  channels stop at `internal` (research.md, Owner question 1322).
- [ ] Task 026-078 Workflows written as code through every surface (Requirement 026-051): the
  `procedural-surfaces` conformance scenario, after design 044 publishes versions with their schemas and
  declarations — Files: `tests/contract/sdk-conformance/scenarios/procedural-surfaces.json` — Evidence:
  six-language run with the same normalized results as the graph twin — Traces: Requirement 026-051.

## Dependencies and order

Phase 1 → Phase 2 → {User story 026-01, User story 026-02, User story 026-03} (independent; MVP) → User story 026-06 → User story 026-05 (needs channels) → User story 026-04 (needs
User story 026-01's form model) → User story 026-07 (needs User story 026-02 operations) → User story 026-08 (needs User story 026-05). Phase 11 tasks follow the stories
they test; Task 026-067 and Task 026-068 run with the first story that needs them (streams and approvals);
Task 026-062 and Task 026-066 are last. Parallel within a phase only where marked `[P]`.

Revised 2026-11-24: the order and the parallel lanes are `plan.md`, "Build slices (2026-11-24)", which
supersedes the line above for scheduling (the story order is unchanged). The new tasks run in the slices
that table names. Already done outside this feature: feature 018's reset-rule registry lists this
feature's two entries (`docs/specs/018-schedules-bulk-operations/contracts/journal-and-events.md`, the rows for
026), so Task 026-068 has only the 020 and 031 registries and its reset fixture left.
