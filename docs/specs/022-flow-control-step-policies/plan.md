---
title: "Plan: Flow control and step policies"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 022, flow control and step policies, with the proof that closes each."
---

# Plan: Flow control and step policies

Status: Proposed — not started. A task is checked only when its named evidence has been run and recorded
(constitution VIII).

**Format**: `- [ ] T022-NNN [P?] [USn?] Description — requirements. Evidence.` `[P]` = parallelizable.
Stories: User story 022-01 cache, User story 022-02 concurrency, User story 022-03 failure handlers, User story 022-04 early return, User story 022-05 standalone, User story 022-06 draft test.
User story 022-07 rate limits and the release 0.3.0 slice (Owner decision 2026-11-13-11) are in [Release 0.3.0 slice](#release-030-slice-user-story-022-02-and-user-story-022-07).

## Phase 1: Setup

- [ ] Task 022-001 Owner review of spec, Architecture decision 0056 and Owner question 1160–Owner question 1162; the coordinator integrates shared indexes. All FR. Evidence: recorded owner answers; ADR status set by a person.
- [ ] Task 022-002 [P] IR fixtures in `tests/contract/flow-control-step-policies/fixtures/` (`order-intake.workflow.json` and one invalid document per `DefinitionProblem` rule of `contracts/errors.md`). Requirement 022-001,008,012,017,034. Evidence: used by Task 022-006 and Task 022-048..052.
- [ ] Task 022-003 [P] Test targets `integration_`, `fault_`, `contract_`, `e2e_`, `perf_flow_control_step_policies` in `tests/Cargo.toml` with `tests/{integration,fault,contract,e2e,performance}/flow-control-step-policies/main.rs`. Evidence: `cargo test -p sagat-tests --no-run --locked`.

## Phase 2: Foundational (blocks every story)

- [ ] Task 022-004 Domain policies and pure validation in new `crates/domain/src/workflow/flow_control.rs` and `crates/domain/src/workflow.rs` (cache, concurrency, handler, `EarlyReturn`, placement/region/effect/combination and `startAt` rules). Requirement 022-001,008,012,017,028. Evidence: unit and property tests; old definitions unchanged.
- [ ] Task 022-005 Capability gates `stepCache`, `earlyReturn`, `failureHandler`, `concurrencyKeys` in `crates/infra-ir/src/convert.rs`; configuration in `apps/control-plane` and `apps/execution-engine`. Requirement 022-031,036; Success criterion 022-013. Evidence: previous corpus unchanged with gates on/off; disabled gate refuses before a version exists.
- [ ] Task 022-006 IR codec in new `crates/infra-ir/src/flow_control.rs` (closed shapes, problem codes, canonical key-expression text; with 031, its shared `EncodingCheck` for cache keys, concurrency keys and `earlyReturn.result` carriage, using 031's `ENCODING_*` codes). Requirement 022-001,002,008,012,017,034,036. Evidence: contract test over the Task 022-002 corpus; digest stability.
- [ ] Task 022-007 Keyed digests in new `crates/application/src/keyed_digest.rs` (`ring::hmac`, namespace separation, labels, key version) and key configuration; activation of a new key version refused while semaphore rows exist under the old one. Requirement 022-002,020,022; Non-functional requirement 022-006. Evidence: unit tests; redacted Debug; log canary; rotation-refusal test.
- [ ] Task 022-008 Journal events and reducer rules in `crates/domain/src/execution/{event.rs,state.rs,command.rs}` and new `execution/flow_control.rs`; mocked completions excluded in `execution/{sagas.rs,plan.rs}`; closed snake_case `detail` keys. Requirement 022-003,009,013,018,027,038. Evidence: replay test per event of `contracts/journal-events.md`; codec test that every detail key is snake_case.
- [ ] Task 022-009 Additive migration in `crates/infra-postgres/migrations/` after `20261220000000` (tables and `runs` columns of `data-model.md`, origin CHECK, triggers, `sagat_app` grants, refusing down). Requirement 022-005,007,016,020,026. Evidence: up/down test; `tests/integration/platform-foundation/runtime_privileges` sweep.
- [ ] Task 022-010 [P] Entries in `crates/infra-postgres/storage-classification.json`. Requirement 022-007. Evidence: manifest test in `integration_security_multitenancy`.
- [ ] Task 022-011 [P] Permissions and grants in `crates/domain/src/identity.rs` and `crates/application/src/authz.rs`. Requirement 022-032. Evidence: catalog of 51 entries; machine roles hold none.
- [ ] Task 022-012 [P] Error refinements in `crates/api-http/src/error.rs` and application errors per `contracts/errors.md`. Requirement 022-034. Evidence: one contract test per row; `sdks/error-catalog.json` codes unchanged.
- [ ] Task 022-013 Quota resources and ceilings in `crates/domain/src/quota.rs`, `crates/application/src/quotas.rs`, `crates/infra-postgres/src/quotas.rs`. Requirement 022-034. Evidence: at-bound and over-bound test per ceiling; zero refuses (Success criterion 022-011).
- [ ] Task 022-014 [P] Metrics and spans in `crates/telemetry/src/{metrics.rs,span.rs}` with closed labels. Requirement 022-033. Evidence: telemetry tests reject unknown labels.

**Checkpoint**: stories may proceed in parallel; Architecture decision 0056 recommends User story 022-02 first.

## Phase 3: User story 022-01 — Reuse a step's recent result (P1)

- [ ] Task 022-015 [User story 022-01] Pure cache decision (fingerprint, scope, outcome) in `crates/domain/src/execution/flow_control.rs`. Requirement 022-002..004. Evidence: property tests; different key expressions never share entries.
- [ ] Task 022-016 [User story 022-01] Hit in the readiness transaction (T1) under the run lock, taking no shard fence (worker completions hold none), with the hit provenance row: new `crates/application/src/step_cache.rs`, new `crates/infra-postgres/src/step_cache.rs`, `crates/infra-postgres/src/execution.rs`. Requirement 022-003,004,037. Evidence: no lease on hit when readiness comes from a worker completion and from a scheduler pass; barrier against invalidation both orders; `verify_run`.
- [ ] Task 022-017 [User story 022-01] Store obligation (T2) and leased writer (T3) in new `crates/scheduler/src/flow_control.rs`. Requirement 022-005. Evidence: stored, duplicate, quota-full, blob and backlog cases leave step and run unchanged.
- [ ] Task 022-018 [User story 022-01] Secret-usability recheck on hit via `crates/application/src/worker/secrets.rs`. Requirement 022-004. Evidence: revoked publisher turns a hit into a miss; no secret resolved.
- [ ] Task 022-019 [User story 022-01] Invalidation and listing routes in new `crates/api-http/src/routes/step_cache.rs`; purge in `crates/scheduler/src/passes.rs`. Requirement 022-006,007. Evidence: REST tests; audit without key values; byte release.
- [ ] Task 022-020 [P] [User story 022-01] Fault suite `tests/fault/flow-control-step-policies/cache.rs` (crash around T1, T2→T3, duplicate obligation, concurrent misses, lost hint). Success criterion 022-001,002. Evidence: passes with `assert_consistent`.

## Phase 4: User story 022-02 — Limit concurrent work per business key (P1)

- [ ] Task 022-021 [User story 022-02] Permit model in `crates/domain/src/execution/{flow_control.rs,state.rs}` (queued wait, acquire, release, timeout, dequeue). Requirement 022-018,019,021. Evidence: domain replay tests.
- [ ] Task 022-022 [User story 022-02] Acquire or enqueue at admission (T10) through one permit port used by every run creator of the plan's table (start delay acquires at release; a reset acquires a fresh permit or is refused, never queues; restored events ignored): ports in new `crates/application/src/concurrency.rs`, use in `crates/application/src/runs.rs`, semaphores at slot 7 of Architecture decision 0050's merged admission order, SQL in `crates/infra-postgres/src/execution.rs`; key error ends the run (Decision 1180). Requirement 022-018,021. Evidence: API, event, cron and child starts; queue-full codes.
  - *Amended 2026-11-13 after review* (Decision 022-031, Decision 022-033): the gate runs inside `PgRunStore::create`; invariants 1–2 of `data-model.md` land in this task's change, not in Task 022-027; the schedule-firing creator (`crates/application/src/schedule_firing.rs`) is one of its cases. Needs Task 022-091 first.
- [ ] Task 022-023 [User story 022-02] Release, shard-fenced grant (T11) and queue timeout (T12) in `crates/scheduler/src/flow_control.rs` and new `crates/infra-postgres/src/concurrency.rs` (Architecture decision 0056), with skip-ahead for waiters their own limit cannot admit and, with 019, (019 priority 1 first, enqueue time asc) order among them (Decision 1602). Requirement 022-018,020. Evidence: admission-order grants; older `limit: 1` waiter does not block a younger `limit: 5` waiter; fence rejects a stale replica.
  - *Amended 2026-11-13 after review* (Decision 022-021, Decision 022-022, Architecture decision 0089 proposed): the grant and timeout of this task are built once, for both gates, by Task 022-097 and Task 022-098; this task keeps release (T8, T14) and the next-eligible hint.
- [ ] Task 022-024 [User story 022-02] Step permits at claim (T13) in `crates/infra-postgres/src/workers.rs` and release at attempt end (T14) in `crates/application/src/worker.rs`; step queue timeout. Requirement 022-019. Evidence: no attempt spent while waiting; timeout uses the failure route.
  - *Amended 2026-11-13 after review* (Decision 022-019, Architecture decision 0089 proposed): no permit at claim. A step with node-level `concurrency` waits outside `READY` (T28 of the plan) and is granted by Task 022-097; release at attempt end and at T29. Evidence: Success criterion 022-024 (Task 022-099) and no attempt spent while waiting. If the owner picks Owner question 1169 (b), this task becomes the refusal of node-level `concurrency`.
- [ ] Task 022-025 [User story 022-02] Cancellation and run-deadline dequeue, pause keeps permit, paused waiters skipped, lowered limits, same-key child and limit-mismatch warnings, active-run accounting and the namespace `queued_runs` ceiling. Requirement 022-021. Evidence: one integration test per item.
- [ ] Task 022-026 [User story 022-02] `Run.concurrency` in new `crates/api-http/src/dto_flow_control.rs`; `GET .../concurrency-keys` in new `crates/api-http/src/routes/concurrency.rs`. Requirement 022-022. Evidence: REST tests; raw-key canary absent.
- [ ] Task 022-027 [User story 022-02] Invariants 1–2 of `data-model.md` in `verify_run` (`crates/infra-postgres/src/execution.rs`) and `assert_consistent` (`tests/support/engine.rs`). Requirement 022-020. Evidence: fails on seeded inconsistency, passes after every fault case.
  - *Amended 2026-11-13 after review* (Decision 022-033): reduced to the consistency assertion in `tests/support/engine.rs` and the seeded-failure tests; the `verify_run` checks land with Task 022-022.
- [ ] Task 022-028 [P] [User story 022-02] Race and fault suite `tests/fault/flow-control-step-policies/concurrency.rs` (grant vs timeout ×20, crash at T10/T11/T12/T14, takeover duplicate grant, lost hint, restart). Success criterion 022-003,004. Evidence: results recorded as Architecture decision 0056 evidence.
- [ ] Task 022-029 [P] [User story 022-02] Lock-order barriers `tests/integration/flow-control-step-policies/concurrency_locks.rs` for each per-path order of Architecture decision 0056 decision 2 (admission, grant, timeout, terminal, claim against attempt end, cancellation, policy edits). Requirement 022-019,020. Evidence: no deadlock; reversed-order control waits as expected.
  - *Amended 2026-11-13 after review* (Decision 022-026): also the slot-8b counter rows of `flow_control_counts` after the semaphores, and the merged routine of Task 022-097 against attempt end and cancellation.

## Phase 5: User story 022-03 — Handle a failed workflow (P1)

- [ ] Task 022-030 [User story 022-03] Handler phase in `crates/domain/src/execution/{flow_control.rs,sagas.rs,state.rs}` (after compensation, region or `onFailure~h` child, pending status, cancellation, `MANUAL_REVIEW` wait; no handler for a run that never acquired its run permit). Requirement 022-012..014. Evidence: domain tests per `on` status and for a timed-out waiter.
- [ ] Task 022-031 [User story 022-03] T7/T8 persistence, handler columns and failure-context builder in `crates/infra-postgres/src/execution.rs`. Requirement 022-013,014. Evidence: integration tests; invariant 4.
- [ ] Task 022-032 [User story 022-03] Namespace handler configuration (T17) in new `crates/application/src/failure_handlers.rs`, `crates/infra-postgres/src/failure_handlers.rs`, `crates/api-http/src/routes/failure_handlers.rs`. Requirement 022-015. Evidence: REST tests incl. revision conflict and audit.
- [ ] Task 022-033 [User story 022-03] Dispatch obligation and dispatcher (T9) in `crates/scheduler/src/flow_control.rs`; `DEAD`, redrive, alert in `crates/scheduler/src/monitor.rs` and `crates/application/src/operations.rs`. Requirement 022-016. Evidence: exactly one handler run per failure; loop prevention.
- [ ] Task 022-034 [P] [User story 022-03] Fault suite `tests/fault/flow-control-step-policies/handlers.rs` (crash at T7/T8/T9, duplicate dispatcher, failed compensation first, handler failure and timeout, cancelled runs). Success criterion 022-005,006. Evidence: passes with consistency checks.

## Phase 6: User story 022-04 — Return a result early (P2)

- [ ] Task 022-035 [User story 022-04] T6 in the reducer and `crates/infra-postgres/src/execution.rs` (result once, `result_source`, `end.reached` after). Requirement 022-008,009,011. Evidence: replay; invariant 3.
- [ ] Task 022-036 [User story 022-04] Early disclosure in `crates/application/src/payload_disclosure.rs`; run fields in `crates/api-http/src/dto_flow_control.rs`; SSE in `crates/api-http/src/streams.rs`. Requirement 022-010. Evidence: REST tests; permissions unchanged.
- [ ] Task 022-037 [User story 022-04] `run.result_returned` deliveries and hint in `crates/application/src/outbound.rs` and `crates/infra-postgres/src/outbound.rs`. Requirement 022-010. Evidence: delivery written in T6; payload-free; none for test trees.
- [ ] Task 022-038 [P] [User story 022-04] Tests in `tests/{integration,fault}/flow-control-step-policies/early_return.rs` (before terminal, later failure/cancel, crash at T6, placement refusals). Success criterion 022-007. Evidence: suites pass.

## Phase 7: User story 022-05 — Execute one step without a workflow (P2)

- [ ] Task 022-039 [User story 022-05] Shared private-definition retention from `crates/application/src/runs/ad_hoc.rs`; new `crates/application/src/runs/standalone.rs`. Requirement 022-023,024. Evidence: unit tests; `tests/integration/database-connections` unchanged.
- [ ] Task 022-040 [User story 022-05] `POST .../step-executions` in new `crates/api-http/src/routes/step_executions.rs`; `database-executions` on the shared path. Requirement 022-023..025. Evidence: REST tests; `GET /runs?origin=STANDALONE_STEP`.
- [ ] Task 022-041 [P] [User story 022-05] Tests in `tests/{integration,fault}/flow-control-step-policies/standalone.rs` (lost response, duplicate, changed body, cancel, worker crash, script and database kinds, `compensateWith`). Success criterion 022-008. Evidence: suites pass.

## Phase 8: User story 022-06 — Test a draft with pins and mocks (P2)

- [ ] Task 022-042 [User story 022-06] Test admission (T16) in new `crates/application/src/runs/test_runs.rs` (revision, `prod` refusal, `startAt`, `MISSING_PIN`, `TEST_RUN_UNMOCKED_EFFECT` for unpinned 021/024/025/030 effect nodes when those features exist). Requirement 022-026..028. Evidence: one test per refusal.
- [ ] Task 022-043 [User story 022-06] Pins: payloads, `test_run_pins`, `step.mocked`, no lease, compensation exclusion, in `crates/infra-postgres/src/execution.rs`. Requirement 022-027. Evidence: zero leases; compensation skips mocked steps.
- [ ] Task 022-044 [User story 022-06] `fromRun` pins via `crates/application/src/payload_disclosure.rs` (secret refusal, pii grant and audit, floor). Requirement 022-029. Evidence: each case tested.
- [ ] Task 022-045 [User story 022-06] Test-tree isolation (children, deliveries, triggers, dispatch, cache bypass, `DRAFT_TEST` semaphore pool, quotas, secrets per Owner question 1162); contract test with 018 that test-tree runs are refused as reset, rerun and batch sources (`RESET_SOURCE_TEST_RUN`). Requirement 022-030. Evidence: one test per rule; invariant 7 of `data-model.md`.
- [ ] Task 022-046 [User story 022-06] `POST /workflows/{workflowId}/test-runs` in new `crates/api-http/src/routes/test_runs.rs`. Requirement 022-026. Evidence: REST tests incl. replay.
- [ ] Task 022-047 [P] [User story 022-06] Tests in `tests/{fault,integration}/flow-control-step-policies/test_runs.rs` (crash at T16, draft edit race, `fromRun` tenant isolation). Success criterion 022-009. Evidence: suites pass.

## Phase 9: SDKs, Studio, CLI, documentation and gates

- [ ] Task 022-048 [P] TypeScript in `sdks/typescript/src/{workflow.ts,client.ts}`. Requirement 022-035. Evidence: unit tests; canonical fixture byte-identical.
- [ ] Task 022-049 [P] Go in `sdks/go/workflow/workflow.go`, `sdks/go/client/runs.go`. Requirement 022-035. Evidence: as Task 022-048.
- [ ] Task 022-050 [P] Python in `sdks/python/sagat_octopus_orchestrator/{workflow.py,client.py}`. Requirement 022-035. Evidence: as Task 022-048.
- [ ] Task 022-051 [P] C# in `sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/{Workflows/Flow.cs,SagatClient.cs}`. Requirement 022-035. Evidence: as Task 022-048.
- [ ] Task 022-052 [P] Java in `sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/{workflow/WorkflowBuilder.java,SagatClient.java}`. Requirement 022-035. Evidence: as Task 022-048.
- [ ] Task 022-053 Six scenarios of `contracts/conformance.md` in `tests/contract/sdk-conformance/scenarios/` with reviewed goldens. Success criterion 022-012. Evidence: `sdk_conformance -- --ignored` passes in five languages.
- [ ] Task 022-054 Studio authoring in `frontend/apps/studio/src/features/workflows/` (`NodeInspector.tsx`, new `FlowControlFields.tsx`, `canvasModel.ts`, `WorkflowSettings.tsx`) and the draft test panel. Requirement 022-035. Evidence: Vitest; same IR as the SDKs.
- [ ] Task 022-055 Studio run views in `frontend/apps/studio/src/features/runs/` (hit/mock badges, early result, handler phase, waits; unknown as unsupported, Requirement 007-010). Requirement 022-035. Evidence: Vitest and browser journeys.
- [ ] Task 022-056 Studio operations in `frontend/apps/studio/src/features/operations/` (keys, cache entries, invalidation, handler, dispatches) and standalone form; WCAG AA, table alternatives. Requirement 022-022,025,035. Evidence: browser journeys incl. keyboard.
- [ ] Task 022-057 [P] CLI in `apps/cli/src/` (`sagat step run`, `sagat workflow test`, `sagat cache invalidate`, `sagat namespace failure-handler`, `--await-result`, `--origin`). Requirement 022-025,026. Evidence: CLI tests; `contract_developer_experience`.
- [ ] Task 022-058 New routes in `tests/contract/security-multitenancy/rest/battery.rs`; raw-key, value, pin and failure-text canaries. Success criterion 022-010; Non-functional requirement 022-002. Evidence: battery and canaries pass.
- [ ] Task 022-059 Restart e2e `tests/e2e/flow-control-step-policies/restart.rs` (queued runs, pending obligations and dispatches, handler in progress). Non-functional requirement 022-001. Evidence: passes with consistency checks.
- [ ] Task 022-060 Merge fragments into `contracts/{openapi.yaml,workflow.schema.json,events.asyncapi.yaml}`; regenerate `events.baseline.json` and the Studio client. Requirement 022-010,031. Evidence: contract lint and compatibility; `npm run check:api`.
- [ ] Task 022-061 [P] Runbook `docs/runbooks/flow-control.md` (alerts, digest key and Gap 1163 rotation, redrive, stuck queues); updates to `docs/runbooks/alerts.md` and `docs/architecture/{execution-semantics.md,workflow-ir-and-sdk-modes.md,observability-slo.md}`. Requirement 022-033; Non-functional requirement 022-005. Evidence: reviewed docs.
- [ ] Task 022-062 [P] Benchmark `tests/performance/flow-control-step-policies/` and report `tests/performance/reports/flow-control-step-policies.md`. Success criterion 022-014; Non-functional requirement 022-004; Gap 1167. Evidence: report with environment, raw data and failures.
  - *Amended 2026-11-13 after review* (Decision 022-021): grant lag measured per key with three engines (as Task 022-089).
- [ ] Task 022-063 Erasure interplay with 020 (T18): delete entries by `source_run_id` and the run's obligations, keep hit provenance and pins discoverable by source, register `step_cache_entries`, `step_cache_hit_provenance` and pin provenance in 020's content-store registry `crates/infra-postgres/run-content-references.json` (hook: invalidate by `source_run_id`) and classify every column in `storage-classification.json`. Requirement 022-037; Decision 1199. Evidence: Success criterion 022-016 test against 020's manifest-driven reference check; next lookup misses after erasure.
- [ ] Task 022-064 Run-creator conformance `tests/integration/flow-control-step-policies/run_creators.rs`: one case per creator of the plan's Run creators table (with 018 for schedule, batch, reset, Signal/Update-with-Start, start delay), failing when a creator bypasses the permit port; plus the 018 reset corpus for every rule of the reset-rule table (refused handler-phase points, fresh permit or `CONCURRENCY_PERMIT_UNAVAILABLE`, provenance and result re-materialized, no inherited `handler_for`). Requirement 022-018,020,038; Decision 1198, Decision 1600. Evidence: Success criterion 022-015.
  - *Amended 2026-11-13 after review* (Decision 022-031): schedule firing is on `develop` and is a case now, not pending; reset, batch rerun and with-start stay pending until 018's branches merge.
- [ ] Task 022-065 Final gates (format, clippy, workspace tests, `scripts/check-architecture.py`, contracts, runtime-role sweep, SDK lints, compose smoke, quickstart demos); record results, skips and gaps; update statuses. All FR and SC. Evidence: verification record with commands and exits.

## Dependencies and execution order

- Phase 1 → Phase 2 → stories. Task 022-009 precedes persistence tasks, Task 022-008 reducer tasks, Task 022-005/006
  publication tests.
- Stories are independent after Phase 2; recommended order User story 022-02, User story 022-01, User story 022-03, User story 022-04, User story 022-05, User story 022-06. Task 022-044 uses the
  disclosure path extended by Task 022-036.
- SDK tasks start after Task 022-006; Task 022-053 needs the stories it exercises; Studio follows each story's API;
  Task 022-060 precedes Task 022-065. Task 022-063 needs 020's erasure port and Task 022-064 needs 018's creators; each
  case is enabled when its owner feature lands, and the missing ones are reported as pending, not passed.

## Parallel examples

- After Task 022-009: Task 022-010, Task 022-011, Task 022-012, Task 022-014.
- User story 022-02: Task 022-028 and Task 022-029 once Task 022-023 and Task 022-024 exist.
- Phase 9: Task 022-048..052; Task 022-057, Task 022-061, Task 022-062.

## Release 0.3.0 slice: User story 022-02 and User story 022-07

Added on 2026-11-13 for Owner decision 2026-11-13-11 (Decision 022-001). The task texts above are not edited (the feature was
approved by Owner decision 2026-11-11-1; after approval only a checkbox, an evidence block and follow-up tasks
change). This section says which of them form the slice, how each is narrowed for it, and adds the
follow-up Task 022-066..090. A narrowed task is ticked for the slice only with the evidence of its
narrowed scope, written under it with the date and the words "0.3.0 slice"; it stays open for the rest.
Story tag: User story 022-07 rate limits. 63 tasks: 38 existing, 25 new.

### Existing tasks in the slice

| Task | In the slice as | Narrowed to |
|---|---|---|
| Task 022-001 | Owner review | replaced for the slice by Task 022-066 (Architecture decision 0056, Architecture decision 0088, Owner question 1163–Owner question 1168); Owner question 1160–Owner question 1162 stay with their stories |
| Task 022-002 | Fixtures | the concurrency and rate-limit fixtures and one invalid document per rule of `contracts/errors.md` that names them |
| Task 022-003 | Test targets | as written |
| Task 022-004 | Domain policies | `ConcurrencyPolicy` and its combination rules; `RateLimitPolicy` is Task 022-068 |
| Task 022-005 | Capability gates | `concurrencyKeys`; `rateLimits` is Task 022-069 |
| Task 022-006 | IR codec | `concurrency` (top level and node); `rateLimit` is Task 022-069 |
| Task 022-007 | Keyed digests | as written; rotation refusal also covers rate rows (Task 022-070) |
| Task 022-008 | Journal events | the five `concurrency.*` events; `rate_limit.*` is Task 022-068 |
| Task 022-009 | Migration | the four concurrency tables only; no `runs` column, no origin value; rate tables are Task 022-070 |
| Task 022-010 | Classification | the concurrency tables |
| Task 022-012 | Errors | the rows of `contracts/errors.md` that name concurrency |
| Task 022-013 | Quotas | the concurrency rows of the ceilings table and `queued_runs` |
| Task 022-014 | Metrics and spans | `concurrency_*` and `workflow.concurrency.*` |
| Task 022-021..029 | User story 022-02 | as written; Task 022-022's creators are those that exist on the tree (plan, slice table) |
| Task 022-048..052 | Five SDKs | the `concurrency` builder only; Rust is Task 022-067 |
| Task 022-053 | Conformance | `flow-concurrency` only, in six languages |
| Task 022-054..056 | Studio | `concurrency` in the settings and the node inspector, the waiting state on a run, the keys list |
| Task 022-058 | Battery and canaries | `GET .../concurrency-keys` and the raw-key canary |
| Task 022-059 | Restart e2e | queued runs and waiting steps |
| Task 022-060 | Contract merge | the concurrency parts of the IR and OpenAPI fragments |
| Task 022-061 | Runbook | the queue, the digest key and `concurrency_queue_stuck` |
| Task 022-062 | Benchmark | permit acquisition with 1, 16 and 256 contenders and the grant delay |
| Task 022-064 | Run creators | the creators that exist; 018's cases when its branch is on the tree, else reported pending |
| Task 022-065 | Final gates | as written, for the slice |

Not in the slice: Task 022-011 (no new permission is needed), Task 022-015..020 (User story 022-01), Task 022-030..034 (User story 022-03),
Task 022-035..038 (User story 022-04), Task 022-039..041 (User story 022-05), Task 022-042..047 (User story 022-06), Task 022-057 (no CLI command of the slice),
Task 022-063 (020 erasure).

### Phase 10: follow-up tasks of the slice (Task 022-066..090)

- [ ] Task 022-066 Owner gate for the slice: Owner decision 2026-11-13-11 present in `docs/project/owner-decisions.md`; answers to Owner question 1163–Owner question 1168 recorded there and in `research.md`; Architecture decision 0056 and Architecture decision 0088 accepted or changed by the owner. Requirement 022-017..022,039..050. Owner-gate: every task below that builds behaviour. Evidence: the recorded answers; ADR status set by a person.
  - 2026-11-13, partly done: Owner question 1163–Owner question 1168 answered, every recommendation accepted ("Aceitar todas", Owner decision 2026-11-13-16, recorded in `research.md`; the row in `docs/project/owner-decisions.md` is added on `develop` by the coordinator). Not done: Architecture decision 0056 and Architecture decision 0088 are still Proposed; the task stays open until a person sets their status.
  - *Amended 2026-11-13 after review* (Decision 022-023): Architecture decision 0056 and Architecture decision 0088 were accepted on 2026-11-13 (Owner decision 2026-11-13-17, commit `1a21cbdc`). At the review revision, `origin/develop`'s `docs/project/owner-decisions.md` holds none of Owner decision 2026-11-13-11, -16, -17 (checked with `git show origin/develop:docs/project/owner-decisions.md`), so the task stays open until the coordinator's rows land; Architecture decision 0089 and Owner question 1169 are Task 022-107.
- [ ] Task 022-067 [P] [User story 022-02] Rust SDK `concurrency` builder in `sdks/rust` (the sixth SDK, Decision 022-016). Requirement 022-035,050. Evidence: unit tests; canonical fixture byte-identical to the other five.
- [ ] Task 022-068 [User story 022-07] `RateLimitPolicy` and its validation in `crates/domain/src/workflow/flow_control.rs`; events `rate_limit.queued/granted/wait_timed_out/dequeued`, wait kind `RATE_LIMIT` for runs and steps and their reducer rules in `crates/domain/src/execution/{event.rs,state.rs,flow_control.rs}`. Requirement 022-039,045. Evidence: unit and property tests; one replay test per event of `contracts/journal-events.md`; old definitions and journals unchanged.
- [ ] Task 022-069 [User story 022-07] IR codec for `rateLimit` and the `rateLimits` gate in `crates/infra-ir/src/{flow_control.rs,convert.rs}`, with `RATE_LIMIT_POLICY_INVALID`, `SCOPED_RATE_LIMIT`, `FLOW_CONTROL_COMBINATION` and the `RATE_LIMIT_MISMATCH` warning. Requirement 022-039,050; Success criterion 022-013. Evidence: contract test over the fixture corpus of Task 022-002; previous corpus unchanged with the gate on and off; a disabled gate refuses before a version exists.
- [ ] Task 022-070 [User story 022-07] Additive migration for `rate_limit_windows`, `rate_limit_grants`, `rate_limit_waiters` (`data-model.md`) with `sagat_app` grants, a refusing down migration and entries in `storage-classification.json`; the digest key rotation refusal of Task 022-007 extended to them. Requirement 022-040. Evidence: up/down test; runtime-privilege sweep; manifest test.
- [ ] Task 022-071 [User story 022-07] The pure window decision in `crates/domain/src/execution/flow_control.rs`: which grants count for an acquirer (run scope from the grant, step scope from the lease or while unleased), admit or wait, position and estimate, as a function of instants passed in. Requirement 022-040,048; Decision 022-003,005,014. Evidence: property tests that no sequence of decisions puts more than `limit` counted instants in any window, for mixed acquirer limits and windows; clock-backwards cases.
- [ ] Task 022-072 [User story 022-07] Grant or buffer at admission (T19) through the one admission-gate port, for every run creator on the tree; permit and slot together when both are declared; queue-full and key-error outcomes; start delay evaluated at release. `crates/application/src/{rate_limits.rs,concurrency.rs,runs.rs}`, `crates/infra-postgres/src/{rate_limits.rs,execution.rs}`. Requirement 022-041,042,044,047. Evidence: integration tests for API, event, cron and child starts; `RATE_LIMIT_QUEUE_FULL`; a run never commits with a permit and no slot or the reverse.
  - *Amended 2026-11-13 after review* (Decision 022-033, Decision 022-024): invariants 8–10 land in this task's change; per-key run waiters default 100; the child-start outcome is Task 022-102.
- [ ] Task 022-073 [User story 022-07] Grant pass (T20) and queue timeout (T21) in `crates/scheduler/src/flow_control.rs` and `crates/infra-postgres/src/rate_limits.rs`: shard fence, oldest admitted waiter first with skip-ahead, bounded grants per key and tenant rotation per pass, first commit wins against the timer. Requirement 022-041,042,047; Architecture decision 0088. Evidence: admission-order grants; a fence rejects a stale replica; a waiter of another key and tenant is granted during a flood within two passes.
  - *Amended 2026-11-13 after review* (Decision 022-021, Decision 022-022): superseded by Task 022-097 (grant) and Task 022-098 (timeout), which serve both gates.
- [ ] Task 022-074 [User story 022-07] Step slots: ask at readiness (T22) for the first attempt and each retry, step `WAITING` (`RATE_LIMIT`) until granted, lease recording and slot return by the pass (T23), step queue timeout through the failure route. `crates/infra-postgres/src/{rate_limits.rs,execution.rs}`, `crates/scheduler/src/flow_control.rs`; `crates/infra-postgres/src/workers.rs` is not edited. Requirement 022-040,043; Decision 022-005,008. Evidence: no attempt spent while waiting; with no worker for three windows at most `limit` grants are unleased; a returning worker leases at most `limit` in its first window (Success criterion 022-021).
  - *Amended 2026-11-13 after review* (Decision 022-020, Decision 022-028, Decision 022-029): the readiness ask is Task 022-096 for every source; the grant names attempt `attempt() + 1` and lease recording accepts only that attempt's `step.leased` after the grant, locking the grant row only; returns are Task 022-100.
- [ ] Task 022-075 [User story 022-07] Lifecycle (T24): cancellation and run deadline of a waiter, pause skips a waiter, a lowered declaration and a lowered policy ceiling, a granted step cancelled before its lease, node-level `concurrency` with node-level `rateLimit`, a body `child` node starting a rate-limited workflow. Requirement 022-044,046. Evidence: one integration test per item (Success criterion 022-022).
- [ ] Task 022-076 [User story 022-07] Hot-path budget: the budget of `tests/integration/claim-transition-efficiency/work_budget.rs` unchanged for a definition without the new fields; a new line for the claim of a rate-limited step equal to the plain claim; recorded lines for a completion whose next step declares `rateLimit` and for an admission that declares it. Non-functional requirement 022-007; Requirement 038-001. Evidence: `integration_claim_transition_efficiency` passes; seen failing first with a statement added to the claim by hand. Lands before any call site in a completion.
  - *Amended 2026-11-13 after review* (Decision 022-030): moved to Phase 2, after Task 022-091 and before Task 022-022.
- [ ] Task 022-077 [User story 022-07] Ceilings of the plan's rate-limit table in `crates/domain/src/quota.rs`, `crates/application/src/quotas.rs`, `crates/infra-postgres/src/quotas.rs`; buffered runs in `active_runs`, `tenant_active_runs` and `queued_runs`. Requirement 022-047; Requirement 022-034. Evidence: an at-bound and an over-bound test per ceiling; zero refuses.
- [ ] Task 022-078 [User story 022-07] `Run.rateLimit`, the step's waiting state and `GET /namespaces/{namespaceId}/rate-limit-keys` in `crates/api-http/src/{dto_flow_control.rs,routes/rate_limits.rs}`; position and estimate computed at read. Requirement 022-048. Evidence: REST tests; the estimate is absent in the cases of Decision 022-014; raw-key canary absent.
- [ ] Task 022-079 [User story 022-07] Invariants 8–10 of `data-model.md` in `verify_run` (`crates/infra-postgres/src/execution.rs`) and `assert_consistent` (`tests/support/engine.rs`), with the journal window check. Requirement 022-040,045. Evidence: fails on a seeded extra grant and on a waiter without its event; passes after every fault case.
  - *Amended 2026-11-13 after review* (Decision 022-032, Decision 022-033): invariant 10 per grant over `(t_e − period_e, t_e]`; the `verify_run` checks land with Task 022-072 and Task 022-096, this task keeps `assert_consistent`.
- [ ] Task 022-080 [P] [User story 022-07] Fault and race suite `tests/fault/flow-control-step-policies/rate_limits.rs`: grant versus timeout and grant versus cancel (20 rounds each, barriers, no sleeps), a crash at each commit point of T19–T24, a duplicate grant across a shard takeover, a lost hint, a restart after several windows, a flood of 1,000 starts on one key, the limit lowered while runs wait, replicas with offset process clocks, the database clock set back. Success criterion 022-017,018,022,023; Non-functional requirement 022-001,008. Evidence: results recorded as Architecture decision 0088 evidence.
  - *Amended 2026-11-13 after review* (Decision 022-027): the set-back clock uses `libfaketime` inside the PostgreSQL test container; the grant instant is `clock_timestamp()` after the window lock.
- [ ] Task 022-081 [P] [User story 022-07] Lock-order barriers `tests/integration/flow-control-step-policies/rate_limit_locks.rs` for each path of Architecture decision 0088 decision 4 (admission, grant, timeout, readiness, lease recording, cancellation, purge), alone and with a semaphore. Requirement 022-044; Success criterion 022-019. Evidence: no deadlock; the reversed-order control waits as expected.
  - *Amended 2026-11-13 after review* (Decision 022-026): with the `flow_control_counts` rows last.
- [ ] Task 022-082 [P] [User story 022-07] Metrics and spans of the plan in `crates/telemetry/src/{metrics.rs,span.rs}`; alerts `rate_limit_grant_lagging` and `rate_limit_queue_saturated` in `crates/scheduler/src/monitor.rs`. Requirement 022-049. Evidence: telemetry tests reject unknown labels; each alert raised and cleared in a test.
- [ ] Task 022-083 [P] [User story 022-07] `rateLimit` builder in the six SDKs (`sdks/typescript/src/workflow.ts`, `sdks/go/workflow/workflow.go`, `sdks/python/sagat_octopus_orchestrator/workflow.py`, `sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/Workflows/Flow.cs`, `sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/workflow/WorkflowBuilder.java`, `sdks/rust`). Requirement 022-050. Evidence: unit tests and each SDK's lints; canonical fixture byte-identical in six languages.
- [ ] Task 022-084 [User story 022-07] Scenario `flow-rate-limit` of `contracts/conformance.md` in `tests/contract/sdk-conformance/scenarios/` with independent assertions and reviewed goldens. Success criterion 022-023. Evidence: `SAGAT_SDK_SCENARIO=flow-rate-limit cargo test -p sagat-tests --test sdk_conformance --locked -- --ignored --nocapture` passes in six languages, rerun without the bless switch.
- [ ] Task 022-085 [User story 022-07] Studio: `rateLimit` fields beside `concurrency` in `frontend/apps/studio/src/features/workflows/` (settings and node inspector), a run or step waiting for a rate slot with position and estimate in `features/runs/`, the rate-limit keys list in `features/operations/`; unknown capability shown as unsupported (Requirement 007-010); WCAG AA. Requirement 022-048,050. Evidence: Vitest; a browser journey including keyboard; same IR as the SDKs.
- [ ] Task 022-086 [User story 022-07] Run-creator cases of Task 022-064 extended to the rate gate, failing when a creator bypasses the port; with 018 on the tree, its creators, the reset refusal `RATE_LIMIT_SLOT_UNAVAILABLE` and the reset rules of the four `rate_limit.*` events registered in 018's registry (Gap 1181). Requirement 022-041,046; Requirement 022-038. Evidence: `tests/integration/flow-control-step-policies/run_creators.rs`; the 018 cases reported pending while its branch is not merged.
  - *Amended 2026-11-13 after review* (Decision 022-031): the schedule-firing case is built now; Gap 1181 corrected.
- [ ] Task 022-087 [User story 022-07] Merge the rate-limit parts of the fragments into `contracts/{openapi.yaml,workflow.schema.json}` and regenerate the Studio client; the OpenAPI baseline is changed only after reading the diff. Requirement 022-039,048. Evidence: contract lint and compatibility tests; `(cd frontend/apps/studio && npm run api && npm run check:api)`.
- [ ] Task 022-088 [P] [User story 022-07] Rate-limit sections of `docs/runbooks/flow-control.md` (the two alerts, a stuck or saturated key, the clock, lowering a limit) and `docs/runbooks/alerts.md`; `docs/architecture/execution-semantics.md`; `docs/project/traceability.md`; the release notes of 0.3.0; the quickstart's section 7 run as a demo of the happy and the failure scenario. Requirement 022-049; Non-functional requirement 022-005. Evidence: reviewed docs; `contract_developer_experience` without the bless switch.
- [ ] Task 022-089 [P] [User story 022-07] Benchmark `tests/performance/flow-control-step-policies/` for rate limits: grant lag at 1, 16 and 256 waiters on one key, one key with 10,000 waiters, 1,000 keys with one waiter each, admission cost with and without the declaration. Non-functional requirement 022-004; Gap 1174, Gap 1178. Evidence: report with environment, raw data and failures; no figure presented as a commitment.
  - *Amended 2026-11-13 after review* (Decision 022-021; Success criterion 022-029): three engines, `limit: 100, per: second`, saturated buffer, floor of 90 grants a second for 60 seconds; the per-second hard ceiling of 100 is published only when the floor is met.
- [ ] Task 022-090 [P] [User story 022-07] `GET .../rate-limit-keys` and the new run fields in `tests/contract/security-multitenancy/rest/battery.rs`; raw-key canaries in logs, spans, metrics and listings. Success criterion 022-023; Non-functional requirement 022-002. Evidence: battery and canaries pass, also as the runtime role.

### Order of the slice

- Task 022-066 first. Then Task 022-002, 003; then Task 022-004..010, 012..014 (narrowed) and Task 022-068..070.
- User story 022-02: Task 022-021 → 022 → 023 → 024 → 025..027, with Task 022-028 and Task 022-029 once 023 and 024 exist.
- User story 022-07 after Task 022-022 (it extends the same port): Task 022-071 → 072 → 073 → 076 → 074 → 075, 077..079, with
  Task 022-080 and Task 022-081 once 073 and 074 exist. Task 022-076 precedes 074's call site in a completion.
- Surfaces after the story they show: Task 022-048..052, 067, 083 after the codec; Task 022-053, 084 after the
  stories; Task 022-054..056, 085 after Task 022-026 and 078; Task 022-060, 087 before Task 022-065.
- Parallel: Task 022-067 and 083 per language; Task 022-082, 088, 089, 090.

### Phase 11: follow-up tasks of the review of 2026-11-13 (Task 022-091..107)

Added for the findings recorded in `reviews/2026-11-13/` (Decision 022-019..034). The slice now has 80 tasks.

- [ ] Task 022-091 Budget line for a plain admission (no gate declared) in `tests/integration/claim-transition-efficiency/work_budget.rs`, in Phase 2 before Task 022-022. Non-functional requirement 022-007; Decision 022-030. Evidence: `integration_claim_transition_efficiency` passes with the new line; seen failing with a statement added to `create` by hand.
- [ ] Task 022-092 [P] Extend the budget rule of `scripts/select-test-targets.py` to `crates/scheduler/`, `crates/domain/src/execution/` and `crates/application/src/{concurrency,rate_limits,flow_control}.rs`, with a fixture in `scripts/tests/test_select_test_targets.py`. Non-functional requirement 022-007; Decision 022-030. Evidence: `python3 -m pytest scripts/tests/test_select_test_targets.py` passes; the fixture fails before the change.
- [ ] Task 022-093 The gate inside `PgRunStore::create`; an assertion in both inserts of `crates/infra-postgres/src/chain_progress.rs` that the definition declares no run-level gate; a rule in `scripts/check-architecture.py` that `INSERT INTO runs` appears only in `execution.rs` and `chain_progress.rs`. Requirement 022-059; Decision 022-031. Evidence: the script's test in `scripts/tests/test_check_architecture.py` with a negative fixture; an integration test that a gated definition reaching a successor is refused.
- [ ] Task 022-094 Instance capabilities `flow-control-concurrency-v1` and `flow-control-rate-v1` registered by control-plane and engine binaries through 018's registry; `FLOW_CONTROL_ACTIVATION_PENDING` until activation; the activation command. Prerequisite: Task 018-080 (pull request 98) on `develop`. Requirement 022-053; Success criterion 022-027; Decision 022-023. Evidence: with one live engine lacking a capability, activation is refused and publication and start are refused `FLOW_CONTROL_ACTIVATION_PENDING`; after activation a process without it answers `503`/`BINARY_CAPABILITY_MISSING`.
- [ ] Task 022-095 `flow_control_key_versions` row read in each deciding transaction; per-key rotation (both digests during a rotation, existing row wins, retirement when unused). Requirement 022-053, Requirement 022-056; Decision 022-025. Evidence: rotation with live holders, waiters and grants never splits a key; the old version retires when its last row goes.
- [ ] Task 022-096 Readiness gate: the reducer maps `step.released`, `step.retry_due`, `step.retry_requested` of a gated node to `WAITING` (`crates/domain/src/execution/{state.rs,state_effects.rs,flow_control.rs}`); the adapter at `persist` (`crates/infra-postgres/src/execution.rs`) locks the keys once and journals grant or queued; no task-ready hint for a waiting step; invariant 11 in `verify_run`. Requirement 022-051; Success criterion 022-025; Decision 022-020. Evidence: one test per readiness source (worker completion, retry pass, timer, signal, approval, update, finished child, operator retry, admission, resume); a seeded breach fails `verify_run`.
- [ ] Task 022-097 One grant routine (T26) for runs and steps and both gates: key-driven pass with `key_shard`, `next_eligible_at`, the partial index and `crates/scheduler/src/fairness.rs`; the reservation rule; skip past-deadline waiters; orphaned waiter alert. Replaces the grant parts of Task 022-023 and Task 022-073. Requirement 022-044, Requirement 022-052; Success criterion 022-017, Success criterion 022-026; Decision 022-021. Evidence: dual-gated head not starved; a saturated second key granted at its limit; many keys and tenants beyond one pass's budget each granted within two passes; fence rejects a stale replica.
- [ ] Task 022-098 One timeout routine (T27): one deadline per waiter; the refusing gate's `wait_timed_out` (rate first) and the other's `dequeued`. Replaces the timeout parts of Task 022-023 and Task 022-073. Requirement 022-052; Success criterion 022-026; Decision 022-022. Evidence: each precedence case; races against T26 decided by first commit over 20 rounds.
- [ ] Task 022-099 Poll-window test: 64 or more steps of key A of one activity waiting for a permit (and, separately, for a slot) and one step of key B; the next poll leases B; the claim's probe counters show no candidate of A. Requirement 022-019; Success criterion 022-024; Requirement 038-002. Evidence: `integration_claim_transition_efficiency` or the flow-control suite passes; seen failing with Architecture decision 0056 decision 3 as written (permit at claim) by hand.
- [ ] Task 022-100 Return slot and permit of a granted, unleased step on pause, review marking, cancellation and run end (T29, `rate_limit.returned`, `concurrency.released`); ask again on resume and retry. Requirement 022-040, Requirement 022-046; Decision 022-028. Evidence: one test per path; at no instant more than `limit` granted and unleased steps of a key.
- [ ] Task 022-101 A step key that fails to evaluate or exceeds 256 bytes fails `FLOW_CONTROL_KEY_INVALID`, a live-keys ceiling `FLOW_CONTROL_LIMIT`, through the failure route, no attempt spent; rows in `contracts/errors.md`. Requirement 022-054; Decision 022-025. Evidence: one test per cause; the step is never granted.
- [ ] Task 022-102 A child node (root and in a collection body) meeting a full buffer, `queued_runs` or the live-keys ceiling fails with its typed retryable code; no child run is created. Requirement 022-055; Decision 022-024. Evidence: integration test with the retry policy retrying it and the failure route taking it.
- [ ] Task 022-103 Publication refuses identity-only keys (`FLOW_CONTROL_KEY_UNBOUNDED`); window rows keep `max_period_ms`; the purge keeps grants for that period plus one minute and decrements `live_grants` by the rows it actually deleted. Requirement 022-056; Decision 022-025. Evidence: codec tests; purge test with mixed periods.
- [ ] Task 022-104 Key classification: `FLOW_CONTROL_KEY_SECRET` refused, `FLOW_CONTROL_KEY_PII` warned; `keyLabel` `null` for callers who may not disclose every location the key reads. Requirement 022-057; Gap 1185. Evidence: codec tests over 016 carriers; REST tests with and without disclosure rights.
- [ ] Task 022-105 `flow_control_counts` slot rows with `SECURITY DEFINER` triggers and `SELECT`-only grants; foreign keys `(tenant_id, namespace_id, run_id)`; column-limited `UPDATE` grants on semaphores and windows (`next_eligible_at`, `updated_at`). Requirement 022-058; Decision 022-026. Evidence: runtime-privilege sweep; a direct `UPDATE` of a counter as `sagat_app` is refused; a dual-gated run counts once.
- [ ] Task 022-106 A grant from the buffer does not re-authorize: a buffered run whose initiator lost `run:start` is granted, and its journal and audit keep the original initiator. Requirement 022-060; Decision 022-034. Evidence: integration test.
- [ ] Task 022-107 Owner gate for Architecture decision 0089 and Owner question 1169: the owner's answer recorded in `docs/project/owner-decisions.md` and `research.md`; ADR status set by a person. Owner-gate: Task 022-024, Task 022-096, Task 022-097, Task 022-098, Task 022-099. Evidence: the recorded answer.

### Order of the slice, revised (2026-11-13)

- Prerequisite: 018's instance-capability registry (Task 018-080, pull request 98) merged into `develop`; then
  Task 022-094. Task 022-107 before the tasks it gates.
- Phase 2 gains Task 022-091, Task 022-092, Task 022-093 and Task 022-076 (moved), before Task 022-022; then Task 022-095.
- User story 022-02 and User story 022-07 share Task 022-096 (readiness gate), Task 022-097 (grant) and Task 022-098 (timeout); Task 022-022 and
  Task 022-072 each land their invariants (Decision 022-033); Task 022-099 and Task 022-100 after Task 022-096.
- Task 022-101..106 after the codec (Task 022-069) and the gate (Task 022-096).
