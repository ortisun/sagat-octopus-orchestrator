---
title: "Tasks — 030 cross-namespace service operations"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 030, tasks — 030 cross-namespace service operations, with the proof that closes each."
---

# Tasks — 030 cross-namespace service operations

Status: Proposed — no task started. Every task stays unchecked until the evidence it names exists
(a named test and its real result, a command and its output); a partly done task gets a dated note.

[research.md](research.md), [contracts/](contracts/README.md).

Format: `- [ ] T030-NNN [P?] [USnn?] Description. Requirements. Files. Evidence.` `[P]` marks a task that
touches different files from the other open tasks of its phase and has no unfinished dependency.
New test targets (Task 030-003): `contract_service_operations`, `integration_service_operations`,
`fault_service_operations`, `e2e_service_operations`, `security_service_operations`,
`perf_service_operations`, all under `tests/<kind>/service-operations/`.

## Phase 1 — Setup and governance

- [x] Task 030-001 Obtain the owner's acceptance of Architecture decision 0065 and answers (or confirmed defaults) to
  Owner question 1480–Owner question 1482; the coordinator records them in `docs/project/owner-decisions.md` and the ADR index. All FR.
  Files: `docs/adr/ADR-0065-*.md`, `docs/specs/030-cross-namespace-services/research.md`. Evidence: dated
  owner decision; ADR status changed from Proposed.
  Evidence (2026-11-24): under the owner's delegation (Owner decision 2026-11-24-4), Architecture decision 0065 is
  `Accepted (2026-11-24)` with its two refinements (research.md, Decision 030-007); Owner question 1480 (a), Owner question 1481 (a)
  and Owner question 1482 (b) are decided in research.md with their reasoning; the ADR index row reads Accepted.
- [ ] Task 030-002 Record the approved dependencies in the dependent specs: 002 (`runs.service_call_depth`,
  child inheritance), 014 (capability gate, quiescence), 016 (carrier extension, Gap 1493), 009 (catalog
  and quotas), 011 (pins on promotion). Requirement 030-007, 021, 024, 026, 027. Files: the `spec.md` of those
  features (dependency notes only). Evidence: reviewed notes; 016 owner acceptance of the carrier.
- [ ] Task 030-003 [P] Create the six test targets and empty suites with one failing placeholder each.
  Files: `tests/Cargo.toml`, `tests/{contract,integration,fault,e2e,security,performance}/service-operations/main.rs`.
  Evidence: `cargo test -p sagat-tests --test contract_service_operations --locked` compiles and runs.
- [ ] Task 030-004 Add the module skeletons (`crates/domain/src/services.rs`,
  `crates/application/src/services.rs`, `crates/application/src/service_operations.rs`) with no
  adapter imports. Requirement 030-001..036. Evidence: `python3 scripts/check-architecture.py` passes.
- [ ] Task 030-005 [P] Merge `contracts/service.schema.json` as
  `contracts/service.schema.json`; compile it and validate its examples
  in a contract test. Requirement 030-001, 002. Evidence: `contract_service_operations` schema tests.
- [ ] Task 030-006 [P] Merge `$defs.serviceCall` and its `node` branch into `workflow.schema.json`
  (not into `bodyNode`). Requirement 030-007, 035. Evidence: the existing IR fixture corpus still validates;
  new shape and refusal tests.
- [ ] Task 030-007 [P] Merge the OpenAPI paths/schemas (`x-proposed: '030'`) and the AsyncAPI channels;
  regenerate `events.baseline.json` deliberately. Requirement 030-028, 032, 035. Evidence: OpenAPI lint,
  `contract_asyncapi_events_webhooks_messaging`, reviewed baseline diff.
- [ ] Task 030-008 Merge `contracts/errors.md` into the `Error.details` description and `sdks/SPEC.md` §2;
  prove `sdks/error-catalog.json` unchanged. Requirement 030-015, 035. Evidence: contract test comparing the
  catalog; reviewer sign-off on all four merges.

## Phase 2 — Foundational: domain, IR, schemas

- [ ] Task 030-009 Domain names, modes, policies, bindings, allow-list, limits, reserved codes and outcome
  mapping. Requirement 030-001..006, 015, 019, 026. Files: `crates/domain/src/services.rs`,
  `crates/domain/tests/services.rs`. Evidence: unit and property tests.
- [ ] Task 030-010 [P] `OperationId::derive` and handler run id derivation, domain-separated and
  length-delimited. Requirement 030-010. Evidence: stability vectors shared with the six SDK test suites;
  collision property test.
- [ ] Task 030-011 `NodeKind::ServiceCall` and definition validation (root only, required fields, sync
  and saga rules, 64-node ceiling). Requirement 030-007, 019, 036. Files: `crates/domain/src/workflow.rs`.
  Evidence: domain validation tests.
- [ ] Task 030-012 Journal events `service_call.*`, `service_operation.*`, wait kind `SERVICE_CALL`,
  reducer transitions and replay. Requirement 030-009, 013..017. Files:
  `crates/domain/src/execution/{event,state,command}.rs`. Evidence: `crates/domain/tests/execution.rs`
  replay equals projection; event-code round trips in `crates/infra-postgres/src/event_codec.rs`.
- [ ] Task 030-013 [P] IR codec for `serviceCall` and the `Service` document with canonical digest.
  Requirement 030-001, 003, 007. Files: `crates/infra-ir/src/`. Evidence: round-trip and digest tests.
- [ ] Task 030-014 [P] `ContractSchemas` port and `infra-schema` implementation: closed/bounded output,
  no `secret`, classification walk (reuse feature 016), canonical equality, flat-handler check.
  Requirement 030-002, 005, 021. Files: `crates/application/src/services.rs`, `crates/infra-schema/src/`.
  Evidence: one test per defect class of `contracts/errors.md`.

## Phase 3 — User story 030-01 Publish a contract and register an endpoint (P1)

- [ ] Task 030-015 [User story 030-01] Migration for `services`, `service_revisions`, `service_endpoints`,
  `service_endpoint_revisions`, `service_endpoint_callers`: composite FKs, immutability triggers,
  grants, storage-classification entries, refusing down. Requirement 030-003, 004, 006, 025, 029. Files:
  `crates/infra-postgres/migrations/`, `crates/infra-postgres/storage-classification.json`.
  Evidence: migration integration tests incl. manifest-vs-catalog check and runtime-role privileges.
- [ ] Task 030-016 [User story 030-01] Contract publication (T1): create-on-first-use, idempotent by digest, receipts,
  quotas, audit. Requirement 030-001..003, 026, 031. Files: `crates/application/src/services.rs`,
  `crates/infra-postgres/src/services.rs`. Evidence: `integration_service_operations::contracts`.
- [ ] Task 030-017 [User story 030-01] Endpoint create/update/pause/resume/delete and allow-list (T2): CAS on revision,
  binding validation and health, tombstones, audit. Requirement 030-004..006, 031. Evidence:
  `integration_service_operations::endpoints` (every binding defect, name conflict, foreign namespace;
  with Task 030-014 and Task 030-016, Success criterion 030-001).
- [ ] Task 030-018 [User story 030-01] HTTP routes and DTOs with `Idempotency-Key`, pagination and typed errors; CLI
  wiring is Task 030-054. Requirement 030-032. Files: `crates/api-http/src/routes/services.rs`,
  `crates/api-http/src/dto_services.rs`. Evidence: `contract_service_operations::rest` against the
  merged OpenAPI.
- [ ] Task 030-019 [P] [User story 030-01] Four permissions, role grants, audit actions and resource types.
  Requirement 030-024, 031. Files: `crates/domain/src/{identity,audit}.rs`. Evidence: full role-matrix test;
  catalog count 52.

## Phase 4 — User story 030-02 Call an async operation (P1)

- [ ] Task 030-020 [User story 030-02] Caller publication (T3): resolve, check, pin; `workflow_version_service_pins`
  migration; promotion re-resolution. Requirement 030-008, 011 (pins). Evidence:
  `integration_service_operations::publication` (pin immutability, deleted endpoint, promotion).
- [ ] Task 030-021 [User story 030-02] Migration for `service_operations`, `service_operation_executions`,
  `service_operation_messages`, `runs.service_call_depth`, wait kind, partial indexes, grants.
  Requirement 030-009..014, 027, 029. Evidence: migration tests, runtime-role privileges, refusing down.
- [ ] Task 030-070 [User story 030-02] Registrations: messages and call records in 020's content-store registry
  (`crates/infra-postgres/run-content-references.json`, erasure hook), every new time column in 028's
  `crates/infra-postgres/time-classification.json`, the four permissions in 029's list of additive
  grants. Requirement 030-016, 024, 029. Evidence: the registries' migration tests pass with the new columns.
- [ ] Task 030-022 [User story 030-02] Scheduling CP1 in the caller transaction. Requirement 030-009, 010, 016. Files:
  `crates/application/src/service_operations.rs`, `crates/infra-postgres/src/service_operations.rs`.
  Evidence: `integration_service_operations::schedule` (atomic rows, refusals write nothing).
- [ ] Task 030-023 [User story 030-02] Admission pass CP2/CP3/deferral under the handler-run shard fence. Requirement 030-011,
  012. Files: `crates/scheduler/src/passes.rs`. Evidence: `integration_service_operations::admission`.
- [ ] Task 030-024 [User story 030-02] Handler terminal hook CP5: result validation, declared-code mapping, disclosure
  recheck, `COMPLETED` message. Requirement 030-013, 015, 020. Evidence:
  `integration_service_operations::completion` (valid, invalid, undeclared code, revoked).
- [ ] Task 030-025 [User story 030-02] Notification pass CP4/CP6, discard path, routing and output charge. Requirement 030-014,
  015. Evidence: `e2e_service_operations::us02` (acceptance scenarios 1–5).

## Phase 5 — User story 030-04 Crashes, duplicates, lost hints, races (P1)

- [ ] Task 030-026 [User story 030-04] Outbox hints and polling recovery with bounded batches. Requirement 030-028. Evidence:
  lost-hint suite in `fault_service_operations::hints`.
- [ ] Task 030-027 [User story 030-04] Dead messages (T11), redrive route, audit. Requirement 030-028, 031, 032. Evidence:
  `integration_service_operations::dead_letters`.
- [ ] Task 030-028 [P] [User story 030-04] Retention purge of settled messages and record retention with runs.
  Requirement 030-029. Evidence: `integration_service_operations::retention`.
- [ ] Task 030-029 [User story 030-04] Crash matrix: before and after each of CP1–CP8, plus `COMPLETED` applied before
  `STARTED`, a `STARTED` that goes `DEAD` and is later redriven, and a start deadline racing a dead
  `STARTED`. Requirement 030-009..014. Evidence: `fault_service_operations::crashes`, `::ordering` (Success criterion 030-003).
- [ ] Task 030-030 [User story 030-04] Duplicate delivery of every message kind in every order, concurrent claims by two
  engines, and a `CANCEL` for a purged handler run. Requirement 030-010, 014, 017. Evidence:
  `fault_service_operations::duplicates` (Success criterion 030-004).
- [ ] Task 030-068 [User story 030-04] Declare the reset rules of every new event type in 018's reset-rule registry and
  test a reset over a finished call (`COPY`, no rows re-created) and over an open call (`REFUSE`), and a
  reset of a handler run (backs no operation). Requirement 030-038. Files:
  `docs/specs/018-schedules-bulk-operations/contracts/journal-and-events.md` (registry entry, with 018's
  owner), `crates/domain/src/execution/event.rs`. Evidence: `integration_service_operations::reset`
  (Success criterion 030-017).
- [ ] Task 030-031 [User story 030-04] Races (completion vs deadline, cancellation vs admission, 100 rounds each);
  restart and shard takeover with 1,000 calls in flight. Requirement 030-014, 016, 017. Evidence:
  `fault_service_operations::races`, `::restart` (Success criterion 030-005, Success criterion 030-015).

## Phase 6 — User story 030-03 Authorization, tenant boundary, disclosure (P1)

- [ ] Task 030-032 [User story 030-03] Publication and scheduling authority (`service:call`, allow-list advisory,
  publisher downgrade). Requirement 030-008, 009, 024. Evidence: `integration_service_operations::authority`.
- [ ] Task 030-033 [User story 030-03] Admission allow-list and completion revocation (`OPERATION_ACCESS_REVOKED`, no
  value retained). Requirement 030-011, 013. Evidence: `integration_service_operations::revocation`.
- [ ] Task 030-034 [P] [User story 030-03] Cross-tenant battery over every new route, name and id, driven by the
  merged OpenAPI, with audit of probes. Requirement 030-025. Evidence: `security_service_operations::tenants`
  (Success criterion 030-006).
- [ ] Task 030-035 [P] [User story 030-03] Disclosure canaries (secret, unmarked, undeclared field, undeclared code) in
  journals, graph, stream, telemetry, logs, metrics, audit and listings of both namespaces.
  Requirement 030-020..023, 030. Evidence: `security_service_operations::canaries` (Success criterion 030-007).
- [ ] Task 030-036 [P] [User story 030-03] Runtime-role privilege sweep: no `UPDATE` on immutable tables, no direct
  quota writes. Requirement 030-025. Evidence: `security_service_operations::privileges`.
- [ ] Task 030-037 [User story 030-03] Classified disclosure of call results through feature 016 (after its
  acceptance), `structure-only` before. Requirement 030-021. Evidence:
  `integration_service_operations::classification` and the 016 surface script.
- [ ] Task 030-066 [User story 030-03] `inputDisclosure` and the input classification check for direct source paths
  (`INPUT_CLASSIFICATION_LOOSENED`; sources outside a carrier count as `pii`). Requirement 030-007, 008, 021.
  Files: `crates/infra-ir/src/`, `crates/infra-schema/src/`. Evidence: publication tests per source kind;
  a computed expression is accepted and recorded as Gap 1496.
- [ ] Task 030-067 [User story 030-03] Feature 031 interplay (refused, not carried; Decision 1661): `ENCODING_NOT_APPLICABLE` for
  `x-sagat-encoding` in a `Service` document and for binding a handler version that declares encoding;
  `EncodingCheck` at caller publication refusing `serviceCall.input`/`compensateWith.input` from an
  encoded source; 031's runtime envelope check at admission (refuse the start) and at result return
  (withhold the value, effect `applied`). Requirement 030-011, 013, 039. Files: `crates/infra-ir/src/encoding_check.rs`
  (031), `crates/application/src/service_operations.rs`. Evidence: `integration_service_operations::encoding`,
  conformance `service-call-encoding` (Success criterion 030-018).
- [ ] Task 030-069 [User story 030-03] Open or join the consolidated Requirement 016-002 amendment (the `serviceCall` carrier and
  the `Service` document schemas) and the classification rules version 2 entry in
  `SPECIFICATION-INDEX.md`, with 016's owner. Requirement 030-021. Evidence: accepted amendment text; 016
  publication tests over the new carrier.

## Phase 7 — User story 030-05 Cancellation and deadlines (P2); User story 030-06 Quotas and depth (P2)

- [ ] Task 030-038 [User story 030-05] Effective deadlines, start timeout, CP7 deadline path, void start deadline after
  admission. Requirement 030-016. Evidence: `integration_service_operations::deadlines`.
- [ ] Task 030-039 [User story 030-05] Cancellation policies, `START` withdrawal, CP8, handler-side cancel mapping,
  paused caller. Requirement 030-017, 018. Evidence: `e2e_service_operations::us05`.
- [ ] Task 030-040 [User story 030-05] Saga/scope drain and `continueAsNew` quiescence with a call in flight.
  Requirement 030-017. Evidence: `integration_service_operations::quiescence`.
- [ ] Task 030-065 [User story 030-05] Effect classes: record the class on every settlement, the `LOOKING_UP` state and
  outcome lookup window, the late outcome on a discarded `COMPLETED`, routing of effect-possible failures
  to saga compensation or `step.needs_review`, and `RETRY_STEP` as a new call attempt. Requirement 030-010,
  015..017, 037. Files: `crates/domain/src/services.rs`, `crates/domain/src/execution/{state,command}.rs`.
  Evidence: `integration_service_operations::effects` and `fault_service_operations::lookup`
  (Success criterion 030-016).
- [ ] Task 030-041 [User story 030-06] Quota resources, effective limits, rate bucket source kind, migrations of the
  quota checks. Requirement 030-026. Files: `crates/domain/src/quota.rs`, `crates/infra-postgres/src/quotas.rs`.
  Evidence: quota unit and migration tests.
- [ ] Task 030-042 [User story 030-06] Caller-side refusals and handler-side deferrals with closed reasons, no attempt
  consumed. Requirement 030-012, 026. Evidence: `integration_service_operations::quotas` (Success criterion 030-008).
- [ ] Task 030-043 [User story 030-06] Call depth across namespaces and child runs. Requirement 030-027. Evidence:
  `integration_service_operations::depth`.

## Phase 8 — User story 030-07 Sync operations (P2); User story 030-08 Observability and Studio (P2)

- [ ] Task 030-044 [User story 030-07] Sync binding and caller rules (pinned, flat, `request_cancel`, ≤ 60 s).
  Requirement 030-005, 019. Evidence: `integration_service_operations::sync_rules`.
- [ ] Task 030-045 [User story 030-07] Sync runtime and deadline expiry stopping the handler run. Requirement 030-019.
  Evidence: `e2e_service_operations::us07` (Success criterion 030-010).
- [ ] Task 030-046 [User story 030-08] Journal-derived spans, computed ids, reciprocal links, live spans. Requirement 030-030.
  Files: `crates/application/src/telemetry.rs`, `crates/telemetry/src/span.rs`. Evidence: collector
  test with one trace across both namespaces.
- [ ] Task 030-047 [P] [User story 030-08] Metrics with closed labels and the two namespace alerts with runbook links.
  Requirement 030-028, 030. Files: `crates/telemetry/src/metrics.rs`, `crates/scheduler/src/monitor.rs`.
  Evidence: label-set test; alert fire/resolve test.
- [ ] Task 030-048 [User story 030-08] Operation listing and reading routes; runtime graph fields for the node.
  Requirement 030-022, 032. Evidence: `contract_service_operations::operations`.
- [ ] Task 030-049 [P] [User story 030-08] Studio registry, contract, endpoint and operations screens (tokens, WCAG AA,
  table alternatives, no sample values). Requirement 030-033. Files:
  `frontend/apps/studio/src/features/services/`. Evidence: Vitest and accessibility checks.
- [ ] Task 030-050 [User story 030-08] Studio `serviceCall` inspector, runtime node, cross-namespace links, unsupported
  fallback. Requirement 030-033. Files: `frontend/apps/studio/src/features/{workflows,runs}/`. Evidence:
  real-browser journey in `tests/e2e/workflow-studio/` (Success criterion 030-011).

## Phase 9 — SDKs, CLI, conformance; User story 030-09 Compensation (P3)

- [ ] Task 030-051 [P] TypeScript and Go builders (`callService`, `service(...)` contract builder) and
  clients. Requirement 030-034. Files: `sdks/typescript/src/workflow.ts`, `sdks/typescript/src/services.ts`,
  `sdks/go/workflow/service.go`, `sdks/go/client/`. Evidence: SDK unit tests; shared id vectors.
- [ ] Task 030-052 [P] Python, C# and Java builders and clients. Requirement 030-034. Files:
  `sdks/python/sagat_octopus_orchestrator/{workflow,services}.py`,
  `sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/Workflows/FlowServiceCall.cs`,
  `sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/workflow/ServiceCallOptions.java`.
  Evidence: SDK unit tests.
- [ ] Task 030-053 Conformance scenarios of `contracts/conformance.md` with reviewed goldens in all six
  SDKs. Requirement 030-034. Evidence: `cargo test -p sagat-tests --test sdk_conformance -- --ignored` output
  for all six languages (Success criterion 030-002, Success criterion 030-009).
- [ ] Task 030-054 [P] CLI `sagat service`, `sagat service-endpoint`, `sagat service-operation`; `sdks/SPEC.md`
  §7.2. Requirement 030-034. Files: `apps/cli/src/services.rs`, `apps/cli/src/args.rs`. Evidence: CLI tests.
- [ ] Task 030-055 [User story 030-09] `compensateWith`/`irreversible` rules and the derived compensation instance
  (Architecture decision 0010). Requirement 030-036. Evidence: domain tests.
- [ ] Task 030-056 [User story 030-09] Runtime compensation call through the same machinery. Requirement 030-036. Evidence:
  `integration_service_operations::compensation`.
- [ ] Task 030-057 [User story 030-09] Failing compensation reaches manual review or `COMPENSATION_FAILED`.
  Requirement 030-036. Evidence: `fault_service_operations::compensation` (Success criterion 030-013).

## Phase 10 — Documentation, benchmark and release gates

- [ ] Task 030-058 [P] Architecture and guide: `docs/architecture/execution-semantics.md` (service calls),
  `docs/architecture/security-and-sandbox.md` (crossing rules), `docs/guides/service-operations.md`.
  Requirement 030-001..036. Evidence: reviewed docs.
- [ ] Task 030-059 [P] Runbook `docs/runbooks/service-operations.md`: dead messages, deferrals,
  revocation, redrive, pinned versus active bindings; alert entries in `docs/runbooks/alerts.md`.
  Requirement 030-028. Evidence: runbook drill recorded.
- [ ] Task 030-060 Turn [quickstart.md](quickstart.md) into a checked script and record its real output
  (happy path and the four failure scenarios). Evidence: script output in the verification record.
- [ ] Task 030-061 Benchmark harness and report `tests/performance/reports/service-operations.md` stating
  environment, configuration, p50/p95/p99, failures. Non-functional requirement 030-005. Evidence: the report (Success criterion 030-014).
- [ ] Task 030-062 Compatibility suite: existing workflows, runs, SDK clients and an older Studio; capability
  disabled. Requirement 030-035. Evidence: `contract_service_operations::compatibility` (Success criterion 030-012).
- [ ] Task 030-063 Release gates: fmt, clippy `-D warnings`, workspace tests, architecture, contracts,
  compose smoke, advisory audit; independent security, correctness and architecture reviews of the
  diff. All FR. Evidence: recorded commands and results, including failures and skips.
- [ ] Task 030-064 Enable the capability by deployment setting after Task 030-063; the coordinator updates
  `docs/project/traceability.md`, `docs/project/roadmap.md` and `SPECIFICATION-INDEX.md`. Requirement 030-035. Evidence:
  owner approval of enablement.

## Tasks added by the readiness review (2026-11-24)

- [ ] Task 030-071 [P] Rust builder and client (`callService`, the `service(...)` contract builder), as the
  other five. Requirement 030-034. Files: `sdks/rust/src/` (workflow builder and client modules). Evidence: SDK
  unit tests; shared id vectors; the conformance scenarios of Task 030-053 in Rust.
- [ ] Task 030-072 [User story 030-01] Contract revisions and endpoint revisions through feature 011's publication-request
  flow in a namespace whose policy asks for approvals (Owner question 1482 (b)); pause and resume stay immediate.
  Requirement 030-040. Files: `crates/application/src/services.rs`, `crates/application/src/versioning.rs` (a
  request kind per document), `crates/infra-postgres/` (request kinds). Evidence: integration tests in
  `integration_service_operations` (author cannot approve, an approved request applies once, a rejected
  one applies nothing) and in `integration_gitops_versioning`.
- [ ] Task 030-073 [User story 030-02] The handler run's start through design 043's run-input gate (creator label
  `service`), its refusals mapped to `START_REFUSED` (`OPERATION_INPUT_INVALID`,
  `RUN_INPUT_SCHEMA_UNUSABLE`) and its transient refusals to a deferral without attempts; the caller's
  scheduling check with the same validator. Requirement 030-002, 009, 011. Files:
  `crates/application/src/service_operations.rs`. Evidence: the architecture check that every creator is
  given the gate (`scripts/check-architecture.py`) passes with the new creator; an integration test per
  refusal.

## Build slices (2026-11-24)

Two builders, lane A (the server: `crates/domain`, `crates/infra-ir`, `crates/infra-schema`,
`crates/infra-postgres`, `crates/application`, `crates/scheduler`, `crates/api-http`, `crates/telemetry`,
`apps/control-plane`, `apps/execution-engine`, and the suites `tests/{integration,fault,security,performance,e2e}/service-operations/`)
and lane B (the edges: the six `sdks/<language>`, `frontend/apps/studio`, `apps/cli`, `docs/`, and
`tests/contract/sdk-conformance/`). The lanes never touch the same crate at once. Slice 0 is done first by
either builder, because it is the contracts the others read (documentation first).

| Slice | Lane | Tasks | Crates and files | Depends on | Gate test |
|---|---|---|---|---|---|
| 0 | either | Task 030-002, 003, 005, 006, 007, 008 | `contracts/`, `sdks/SPEC.md`, other features' `spec.md` notes, `tests/Cargo.toml` | Task 030-001 (done) | `contract_service_operations` schema tests; OpenAPI lint; the AsyncAPI baseline diff read |
| A1 | A | Task 030-004, 009, 010, 011, 012 | `crates/domain` | slice 0 | domain unit tests; `scripts/check-architecture.py` |
| A2 | A | Task 030-013, 014, 015, 021, 041 | `crates/infra-ir`, `crates/infra-schema`, `crates/infra-postgres` | A1 | `integration_platform_foundation` (migrations as the runtime role, privilege audit) |
| A3 | A | Task 030-016, 017, 018, 019, 072 | `crates/application`, `crates/api-http`, `crates/domain` (permissions) | A2; feature 011's request flow | `integration_service_operations` (User story 030-01) |
| A4 | A | Task 030-020, 070, 022, 023, 024, 025, 073 | `crates/application`, `crates/scheduler`, `crates/infra-postgres` | A3; design 043 (built) | `integration_service_operations` (User story 030-02); the creator rule of `scripts/check-architecture.py` |
| A5 | A | Task 030-026, 027, 028, 029, 030, 031, 068 | `crates/scheduler`, `crates/application`, fault suites | A4; 018's reset-rule registry (built) | `fault_service_operations` |
| A6 | A | Task 030-032 to 037, 066, 067, 069 | `crates/application`, security suites | A5; 031's registry for Task 030-067 | `security_service_operations` |
| A7 | A | Task 030-038, 039, 040, 065, 041's limits, 042, 043, 044, 045 | `crates/application`, `crates/scheduler` | A6 | `integration_service_operations` (User story 030-05 to User story 030-07) |
| A8 | A | Task 030-046, 047, 048, 055, 056, 057 | `crates/telemetry`, `crates/api-http`, `crates/application` | A7 | `integration_observability_operations`, User story 030-09 tests |
| B1 | B | Task 030-051, 052, 071 | `sdks/typescript`, `sdks/go`, `sdks/python`, `sdks/dotnet`, `sdks/java`, `sdks/rust` | slice 0 | each SDK's checks of `sdks/AGENTS.md` |
| B2 | B | Task 030-049, 050 | `frontend/apps/studio` | slice 0 (types from `openapi.yaml`); its journeys need A4 | `npm run check:api && npm test` |
| B3 | B | Task 030-054 | `apps/cli`, `sdks/SPEC.md` | A3 (routes exist) | CLI tests |
| B4 | B | Task 030-053 | `tests/contract/sdk-conformance/` | A4 and B1 | `sdk_conformance` for the `service-*` scenarios in six languages |
| B5 | B | Task 030-058, 059, 060 | `docs/` | A7 | `contract_developer_experience`, `scripts/check-docs-index.py` |
| last | either | Task 030-061, 062, 063, 064 | `tests/performance/`, compatibility suites | every slice | the release gates of Task 030-063 |

Cross-feature order: design 043's gate is built; 018's registries are built; 031's encoded-field registry
must exist before Task 030-067; feature 016's consolidated Requirement 016-002 amendment before Task 030-037 and Task 030-069;
design 045 only shares names, so neither waits for the other.

## Dependencies and parallelism

- Phase 1 blocks everything; Task 030-001 blocks Task 030-004 and every implementation task.
- Phase 2 blocks Phases 3–9. User story 030-01 blocks User story 030-02; User story 030-02 blocks User story 030-03–User story 030-09.
- User story 030-04 fault suites (Task 030-029..031) run after Task 030-022..025 and again before Task 030-063.
- Task 030-037 waits for feature 016's acceptance (Task 030-002, Task 030-069). Task 030-053 needs Task 030-051/052.
- Task 030-065..070 were added after the 2026-10-27 review; they sit in the phase of the story they serve.
  Task 030-067 and Task 030-068 depend on 031's and 018's registries existing; Task 030-070 on 020's and 028's.
- `[P]` tasks inside a phase touch disjoint files; SDK Task 030-051/052 and Studio Task 030-049 can run in
  parallel with Phase 7.

## Requirement coverage

| Requirements | Tasks |
|---|---|
| Requirement 030-001..003 | Task 030-005, 009, 013, 014, 016 |
| Requirement 030-004..006 | Task 030-015, 017, 019 |
| Requirement 030-007, 008 | Task 030-006, 011, 013, 020, 032 |
| Requirement 030-009..015 | Task 030-010, 012, 021..025, 029, 030, 065, 067 |
| Requirement 030-016..018 | Task 030-038..040, 065, 070 |
| Requirement 030-019 | Task 030-044, 045 |
| Requirement 030-020..023 | Task 030-024, 033, 035, 037, 066, 069 |
| Requirement 030-024, 025 | Task 030-019, 032..036, 070 |
| Requirement 030-026, 027 | Task 030-041..043 |
| Requirement 030-028, 029 | Task 030-026..028, 070 |
| Requirement 030-030, 031 | Task 030-046, 047, 019 |
| Requirement 030-032..034 | Task 030-018, 048..054 |
| Requirement 030-035 | Task 030-006..008, 062, 064 |
| Requirement 030-036 | Task 030-055..057 |
| Requirement 030-037 | Task 030-065 |
| Requirement 030-038 | Task 030-068 |
| Requirement 030-039 | Task 030-067 |
| Requirement 030-040 | Task 030-072 |
| Requirement 030-002, 009, 011 (043 gate) | Task 030-073 |
| Requirement 030-034 (Rust) | Task 030-071 |
| Non-functional requirement 030-001..006 | Task 030-029..031, 034..036, 061, 062, 041 |
