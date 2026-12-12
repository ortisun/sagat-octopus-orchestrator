---
title: "Tasks — 029 custom roles, groups, folders and per-operation access lists"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 029, tasks — 029 custom roles, groups, folders and per-operation access lists, with the proof that closes each."
---

# Tasks — 029 custom roles, groups, folders and per-operation access lists

Status: Proposed — not started. Each task names the evidence that closes it. Tests come first and must
fail first. Rust suites use real PostgreSQL; store and HTTP suites also run with `SAGAT_TEST_AS_RUNTIME_ROLE=1`.

Format: `- [ ] T029-NNN [P?] [USn?] Description (paths). Refs. Evidence.` `[P]`: different files, no open dependency.

## Phase 1 — Setup and prerequisite release

- [ ] Task 029-001 Owner decision on Architecture decision 0064 and Owner question 1440–Owner question 1442, recorded in `docs/project/owner-decisions.md`, `docs/adr/README.md` and the ADR; "Refined by Architecture decision 0064" notes for Architecture decision 0018, 0028, 0031, 0035, 0036 once accepted; dependency notes in 013, 018, 019, 020, 021, 022, 024, 025, 026, 027, 028, 030, 031, 032 (by their owners): permissions and machine roles to classify, and the evaluator adoption of 018 schedules, 020 list queries and saved views, 021 resources (folder placement), 025 MCP listing and calls, 026 links. Refs: all. Evidence: merged change. *Note (2026-11-24):* the decisions are taken (Architecture decision 0064 accepted, Owner question 1440–Owner question 1442 answered, Owner decision 2026-11-24-710 to Owner decision 2026-11-24-713); the "Refined by" notes in other ADRs and the dependency notes in other features remain, so this task stays open.
- [ ] Task 029-002 [P] Targets `{integration,contract_rest,fault,e2e,perf}_custom_roles_folders` in `tests/Cargo.toml`, `main.rs` in `tests/{integration,contract,fault,e2e}/custom-roles-folders/`. Evidence: `--list` shows each suite.
- [ ] Task 029-003 Prerequisite (no separate release since 2026-11-24: the registry is built, Task 018-080, and ships with this feature in 0.3.0; the activation refusal while any live control plane lacks the capability gives the guarantee the earlier release gave): feature 018's instance-capability registry (Task 018-080: `serving_instances`, `platform_requirements`, `platform_requirement_epoch`, registration before serving, heartbeat, per-admission and per-stream re-check, `BINARY_CAPABILITY_MISSING`) fleet-wide; activation of `access-narrowing-v1` (kind `CONTROL_PLANE`) is the operator's audited 018 command, not a tenant transaction; 029 adds the check, used by Task 029-031/T029-046, that refuses narrowing writes (`ACCESS_CAPABILITY_DISABLED`) until the requirement is recorded, and the removal precondition (no restricted folder or list remains). Depends on Task 018-080. Refs: Requirement 029-037. Evidence: integration test with a live older replica (narrowing refused before activation; activation refused while the older replica is live; `503` after activation, including after a pause beyond the liveness window) (Success criterion 029-017).

## Phase 2 — Foundational (blocks every story)

- [ ] Task 029-004 [P] Fixtures `tests/contract/custom-roles-folders/fixtures/{evaluation-vectors,permission-catalog}.json` from `contracts/` (V01–V36). Refs: Requirement 029-013, Requirement 029-015, Requirement 029-019, Requirement 029-020. Evidence: loaded by Task 029-005.
- [ ] Task 029-005 `crates/domain/src/access.rs`: classification (`match` with explicit arms and a compile-time default arm of reserved; a contract test lists unclassified permissions), `FolderLevel`, `AccessFacts`, `Target`, `Decision` with sources, `evaluate` (decision order: permission before lookup, then visibility), `visible_folder`, `visible_folders(kind)`, `can_grant`, `can_place`, `can_create_in`, `can_widen_list`, `can_add_member`; classification arms with a compile-time default of reserved; no SQLx/Axum/`serde_json`. Refs: Requirement 029-002, Requirement 029-003, Requirement 029-006, Requirement 029-008, Requirement 029-012, Requirement 029-013, Requirement 029-015, Requirement 029-017, Requirement 029-019, Requirement 029-020. Evidence: all vectors (V01–V36); property tests (permutation, monotonicity, reserved exclusion, built-in floor, developer bound, kind check, listing equivalence, no oracle) over 10,000 cases (Success criterion 029-002).
- [ ] Task 029-006 Five permissions in `crates/domain/src/identity.rs` (`ADMIN_PERMISSIONS` +5; `Role` doc comment); `Principal` carries `tenantWide`. Tests in `crates/domain/tests/identity.rs` assert set properties, not counts (admin holds every assignable classified permission; the five go to admin only; developer holds every level permission; human roles are exactly admin, developer, operator, viewer; any other role is machine). Refs: Requirement 029-001, Requirement 029-002. Evidence: tests still pass after another feature adds a role or grant (simulated in the test).
- [ ] Task 029-007 Access migration per `data-model.md`: `custom_roles` (names unique per owner), `custom_role_revisions` ("cardinality from 1 to the number of assignable permissions", immutable), `role_assignments`, `access_groups`, `access_group_members`, `folders`, `folder_entries` ("≤ 256 per folder"), `item_placements` (one per item, `ON DELETE CASCADE` to items, `RESTRICT` to folders, no private 017 definitions), `operation_lists` ("at most 64 per workflow"), `operation_list_principals` ("≤ 128 per list"); `UNIQUE (tenant_id, namespace_id, id)` on `scripts`; human-role and namespace-role-scope triggers; role-change `SECURITY DEFINER` trigger; quota resource names; `sagat_app` grants; `storage-classification.json` ("description ≤ 512 UTF-8 bytes", "display_name ≤ 128 bytes"). Down refuses while rows exist. Refs: Requirement 029-008, Requirement 029-010, Requirement 029-011, Requirement 029-024, Requirement 029-030, Requirement 029-034, Requirement 029-035. Evidence: `integration_platform_foundation` (migrations, `runtime_privileges`, `least_privilege`); classification test.
- [ ] Task 029-008 [P] Audit actions and resource types (`crates/domain/src/audit.rs`); reasons and remediation rows (`crates/api-http/src/error.rs`). Refs: Requirement 029-027, Requirement 029-028. Evidence: closed-mapping tests like `routes/reveal_grants.rs`.
- [ ] Task 029-009 [P] Metric families incl. `access_fence_wait_seconds` and span attributes as closed enums (`crates/telemetry/src/metrics.rs`). Refs: Requirement 029-029. Evidence: label-set tests.
- [ ] Task 029-010 [P] Quota resources `custom_roles`, `access_groups` (tenant formula) and `folders` (namespace formula) in `crates/domain/src/quota.rs`; namespace-role bound "20 (hard 100)". Refs: Requirement 029-030. Evidence: quota tests.
- [ ] Task 029-011 `crates/infra-postgres/src/access.rs`: one-statement fact query, fences with writer `lock_timeout`, `KEY SHARE NOWAIT` helper with ≤ 3 retries, `effective_permission_in_tx`, one statement that reads item and placement for both missing and hidden targets, listing queries that take the domain's `visible_folders(kind)` set as a parameter (no SQL re-derivation); `begin_safely`. Refs: Requirement 029-020, Requirement 029-021. Evidence: integration as `sagat_app`; `runtime_privileges`.
- [ ] Task 029-012 Lock-order inventory (every caller of `effective_permission_in_tx`, item creation in a folder, publication) against Architecture decision 0050 decision 7 (029 capability check as a read in slot 1; memberships → 029 access fences → namespace row in slot 4a, after slots 2, 3 and 3R) and the 014 and 017 orders, including folder and list creation's `FOR SHARE` read of 018's registry epoch against the operator's activation and removal; barrier tests in `tests/integration/custom-roles-folders/lock_order.rs`: move vs publish, move vs connection admission, folder delete vs create-in-folder, long reader vs queued writer (`ACCESS_WRITE_CONTENDED`). Refs: Requirement 029-021, NFR-029-DUR. Evidence: suite passes; no deadlock in `pg_stat_database`.
- [ ] Task 029-013 `crates/application/src/access.rs`: `AccessStore` port and `Authorizer` (`require`, `require_item`, `visible_folders`, `explain`). Refs: Requirement 029-001, Requirement 029-020. Evidence: unit tests over a fake on domain types.
- [ ] Task 029-014 Typed access extractors and a generated route registry (`crates/api-http/src/routes/mod.rs`); the `access.*` capability names per kind in `GET /version` (design 050's list); if no earlier feature has built it, the registry member keeping its activated requirement set and the tested mapping to advertised names (Architecture decision 0143 decision 2), with `a_replica_started_after_an_activation_advertises_it`. Refs: Requirement 029-022, Requirement 029-034. Evidence: registry equals `x-access` for every handler.
- [ ] Task 029-015 `x-access` (with `discloses`) on every operation of `contracts/openapi.yaml`; `tests/contract/custom-roles-folders/coverage.rs`. Refs: Requirement 029-022. Evidence: fails when one declaration or `discloses` is removed (Success criterion 029-005).
- [ ] Task 029-016 Rule in `scripts/check-architecture.py` failing on `Role::grants`, `Principal::authorize` or `== Role::` outside `domain::access` and a machine-route allowlist; row in `docs/contributing/architecture-checks.md`; tests in `scripts/tests/`. Refs: Requirement 029-020, Requirement 029-021. Evidence: rule fails on a planted violation.
- [ ] Task 029-017 After Task 029-012, switch every store recheck of the plan's inventory (`crates/infra-postgres/src/{declared_operations,approval_progress,event_payloads,payload_disclosure,managed_secrets,reveal_grants,database,database_results,secrets}.rs`, `database/admission.rs`) to `effective_permission_in_tx`. Refs: Requirement 029-021. Evidence: `integration_{workflow_primitives,payload_classification,database_connections,security_multitenancy}` as `sagat_app`.

## Phase 3 — User story 029-01 Define a custom role and assign it (P1) — MVP

- [ ] Task 029-018 [P] [User story 029-01] `tests/integration/custom-roles-folders/roles.rs` for User story 029-01 scenarios 1–6. Refs: Requirement 029-003–005. Evidence: fails first; part of Success criterion 029-001.
- [ ] Task 029-019 [User story 029-01] Role use cases and store: revision CAS, immutable revisions, `ROLE_IN_USE`, `RESERVED_PERMISSION`, `UNKNOWN_PERMISSION`, `PERMISSION_SCOPE_MISMATCH`, stored scope, quota, "at most 1,000 revisions per role". Refs: Requirement 029-003, Requirement 029-004, Requirement 029-030. Evidence: Task 029-018.
- [ ] Task 029-020 [User story 029-01] Assignment use cases: idempotent per (role, principal, scope); human-only with `PRINCIPAL_NOT_ELIGIBLE` for callers without `access:read`; namespace roles only in their namespace; non-escalation under the fence; "Direct assignments per subject 32 (hard 64)". Refs: Requirement 029-005, Requirement 029-006, Requirement 029-007. Evidence: Task 029-018.
- [ ] Task 029-021 [User story 029-01] REST routes `crates/api-http/src/routes/access.rs`, `dto_access.rs` (catalog, roles, revisions, assignments) and `tests/contract/custom-roles-folders/rest.rs`. Refs: Requirement 029-004, Requirement 029-005. Evidence: contract tests.
- [ ] Task 029-022 [User story 029-01] Migrate role-only decisions for definitions, publishing, versioning (`crates/application/src/{definitions,publishing,versioning}.rs`). Refs: Requirement 029-001, Requirement 029-020. Evidence: built-in matrix unchanged without custom facts; custom grants honoured.
- [ ] Task 029-023 [User story 029-01] Migrate runs, operations, chains, declared operations, approvals, payloads, rate admission (`crates/application/src/{runs,operations,chain_progress,primitives,payloads,payload_disclosure,event_payloads,api_admission}.rs`, `runs/ad_hoc.rs`, `crates/domain/src/execution/approval.rs`). Refs: Requirement 029-001, Requirement 029-017, Requirement 029-020. Evidence: as Task 029-022; rate charge of hidden = missing.
- [ ] Task 029-024 [User story 029-01] Migrate scripts, database, secrets (admin bypass of lists stays tied to built-in `admin` in `crates/domain/src/secrets.rs`; `secret:manage` and `worker:bind` stay reserved), bindings, quotas, events, connectors, outbound, egress, identity and the route checks in `crates/api-http/src/routes/{outbound,runner}.rs`. Refs: Requirement 029-001, Requirement 029-003, Requirement 029-020. Evidence: as Task 029-022; Task 029-016 rule passes.
- [ ] Task 029-025 [P] [User story 029-01] `sagat access role|assign` in `apps/cli/src/access.rs` and `args.rs`. Refs: Requirement 029-032. Evidence: CLI tests.
- [ ] Task 029-026 [P] [User story 029-01] Every new operation in `tests/contract/security-multitenancy/rest/battery.rs`. Refs: Requirement 029-035. Evidence: battery passes; an entry missing fails.

## Phase 4 — User story 029-02 Local groups (P1)

- [ ] Task 029-027 [P] [User story 029-02] `tests/integration/custom-roles-folders/groups.rs` for User story 029-02 scenarios 1–5. Evidence: fails first.
- [ ] Task 029-028 [User story 029-02] Group and member use cases, store, REST, CLI: flat, human-only, local only, `GROUP_IN_USE`, `canAddMember` with widening audits for each list and restricted entry naming the group, "Members per group 1,000 (hard 5,000)", "Groups per subject 32 (hard 64)", "entries and list principals naming one group 128 (hard 256)". Refs: Requirement 029-006, Requirement 029-008, Requirement 029-030. Evidence: Task 029-027 (User story 029-02 scenario 6).
- [ ] Task 029-029 [User story 029-02] Membership deletion cascade and role-change trigger tests (operator actions as owner). Refs: Requirement 029-008, Requirement 029-024. Evidence: one `access.revoked_on_role_change` audit per affected subject.

## Phase 5 — User story 029-03 Folders, then restriction for workflows and runs (P1)

- [ ] Task 029-030 [P] [User story 029-03] `tests/integration/custom-roles-folders/folders.rs` for User story 029-03 scenarios 1–8. Evidence: fails first.
- [ ] Task 029-031 [User story 029-03] Folder use cases, store, REST, CLI: create/rename/delete (`FOLDER_NOT_EMPTY` over live items), `visibleFolder`, entries with non-escalation, owner entries need folder administration, mode with `expectedRevision`. Refs: Requirement 029-010, Requirement 029-014. Evidence: Task 029-030.
- [ ] Task 029-032 [User story 029-03] Placement: create in a folder, `moveWorkflow` with `canPlace`, manifest placement through the same use case, runs follow the workflow's folder. Refs: Requirement 029-011, Requirement 029-012, Requirement 029-018, Requirement 029-025. Evidence: integration tests.
- [ ] Task 029-033 [User story 029-03] Filtered listings and disclosing operations (workflows, runs, chains, approvals, alerts, event inbox and dead letters, publication requests), all using the domain's `visible_folders(kind)`; hidden-item probe audits off the response path. Refs: Requirement 029-017, Requirement 029-020. Evidence: listing tests; property test listing ≡ `visible(i)`; query plans at 1,000 folders.
- [ ] Task 029-034 [User story 029-03] Name-keyed writes and replays resolve visibility first: workflow create, promotion target, manifest publish, run-start key replay. Refs: Requirement 029-017, Requirement 029-025. Evidence: hidden rows byte-identical before and after.
- [ ] Task 029-035 [User story 029-03] Preview: counts (subjects, groups, approvals, runs, dependent parents) of items visible to the previewer only, one opaque total for the rest to `folder:manage`/`access:read` holders, principal sample only for `access:read`. Refs: Requirement 029-016. Evidence: preview/apply race (`REVISION_CONFLICT`); a hidden item never identified by a preview.
- [ ] Task 029-036 [User story 029-03] Opacity battery `tests/contract/custom-roles-folders/opacity.rs` for workflow and run kinds and folders, as every built-in human role (viewer, developer, operator, admin) and a level-only member, incl. rate effect and the `403`-before-lookup cases (V31–V35). Refs: Requirement 029-010, Requirement 029-017, Requirement 029-022, NFR-029-SEC. Evidence: Success criterion 029-004.
- [ ] Task 029-037 [User story 029-03] Canary scan `tests/contract/custom-roles-folders/canary_scan.rs` over every implemented operation except audit reads (Gap 1451, asserted as an explicit exclusion list). Refs: Requirement 029-022. Evidence: Success criterion 029-004, Success criterion 029-005.
- [ ] Task 029-038 [User story 029-03] Stream re-evaluation every ≤ 30 s and on resume (`crates/api-http/src/streams.rs`). Refs: Requirement 029-021. Evidence: Success criterion 029-008.
- [ ] Task 029-039 [User story 029-03] Enable `restrictedFolders` for workflow and run kinds only when Task 029-015, Task 029-036, Task 029-037 and Task 029-003 pass; restriction is refused until the operator has activated `access-narrowing-v1` in 018's registry. Refs: Requirement 029-022, Requirement 029-037. Evidence: gate test.
- [ ] Task 029-040 [P] [User story 029-03] Manifest `folder` in `docs/specs/011-gitops-versioning/contracts/manifest.schema.json`, `apps/cli/src/manifest.rs`; promotion `destinationFolder` rules. Refs: Requirement 029-025. Evidence: `contract_manifest_gitops_versioning`, `integration_gitops_versioning` (Success criterion 029-015).
- [ ] Task 029-041 [User story 029-03] Publication reference checks in `crates/application/src/{definitions,publishing}.rs`: `run:start` on children, `script:read`, `database:use`; triggers with a level-only publish right need `event:manage`. `Authorizer::recheck_for_subject` for actions on behalf of a recorded subject, handed to 018 (schedule actions at fire time) and 026 (link submissions). Refs: Requirement 029-023. Evidence: integration tests; User story 029-03 scenario 10 with 018/026 fixtures when those features are present.

## Phase 6 — User story 029-04 Delegation without escalation (P2)

- [ ] Task 029-042 [P] [User story 029-04] Escalation matrix `tests/integration/custom-roles-folders/escalation.rs` (roles, assignments, entries, creates, moves, manifest placement, list widening, group member addition). Refs: Requirement 029-006, Requirement 029-012, Requirement 029-019, NFR-029-SEC. Evidence: Success criterion 029-003.
- [ ] Task 029-043 [User story 029-04] Namespace roles and delegated `role:manage`, `role:assign`, `folder:manage`; barrier test for US04-6. Refs: Requirement 029-004–006, Requirement 029-014. Evidence: Task 029-042; barrier.
- [ ] Task 029-044 [User story 029-04] Listing by granter; assignments survive a granter's loss of authority. Refs: Requirement 029-007. Evidence: integration test.

## Phase 7 — User story 029-05 Operation lists (P2)

- [ ] Task 029-045 [P] [User story 029-05] `tests/integration/custom-roles-folders/operation_lists.rs` (run- and chain-addressed, replay after removal, ahead of declaration, empty list, widening refused). Evidence: fails first.
- [ ] Task 029-046 [User story 029-05] List use cases, store, REST, CLI with the narrowing and widening rules; "Principals per operation list 32 (hard 128)". Refs: Requirement 029-019. Evidence: Task 029-045.
- [ ] Task 029-047 [User story 029-05] Enforce lists in `crates/infra-postgres/src/declared_operations.rs` after current authorization and before receipt replay. Refs: Requirement 029-019. Evidence: Task 029-045; `integration_workflow_primitives`.
- [ ] Task 029-048 [User story 029-05] Enable `operationLists` under the Task 029-039 gate. Refs: Requirement 029-022, Requirement 029-037. Evidence: gate test.

## Phase 8 — User story 029-06 Explanation and Studio (P2)

- [ ] Task 029-049 [P] [User story 029-06] `tests/integration/custom-roles-folders/explain.rs`: explanation equals the evaluator on every vector; hidden targets and folders `404`. Evidence: fails first.
- [ ] Task 029-050 [User story 029-06] Explain endpoint (self or `access:read`) and `AuthContext.namespacePermissions`/`folderLevels`. Refs: Requirement 029-026. Evidence: Task 029-049.
- [ ] Task 029-051 [P] [User story 029-06] Studio Access screens in `frontend/apps/studio/src/features/access/` with component tests. Refs: Requirement 029-031. Evidence: `npm --prefix frontend run test`.
- [ ] Task 029-052 [User story 029-06] Studio folder tree, move action, preview dialog (with the warning that item names are not confidential) in `features/{workflows,scripts,connections}`; explicit confirmation before granting an administrator-equivalent permission; actions hidden per server permissions; regenerate `frontend/apps/studio/src/api/schema.d.ts`. Refs: Requirement 029-031. Evidence: typecheck, tests, `npm run check:api`.
- [ ] Task 029-053 [User story 029-06] Chromium journey and accessibility checks in `tests/e2e/custom-roles-folders/`. Refs: Requirement 029-031, NFR-029-ACC. Evidence: Success criterion 029-010.

## Phase 9 — User story 029-07 Scripts and connections in folders (P3)

- [ ] Task 029-054 [P] [User story 029-07] Opacity battery and canary scan entries for script and connection operations (versions, test runs, executions, probe, ad hoc, results, upsert by name). Evidence: fails first.
- [ ] Task 029-055 [User story 029-07] Script placement, moves, filtered listings (`crates/application/src/scripts.rs`); enable the script kind gate. Refs: Requirement 029-011, Requirement 029-012, Requirement 029-017. Evidence: Task 029-054.
- [ ] Task 029-056 [User story 029-07] Connection placement and moves; admission and capability-use rechecks in `crates/infra-postgres/src/database/admission.rs`; non-admin connection writes need `secret:use` and the secret's list; enable the connection kind gate. Refs: Requirement 029-023, Requirement 029-036. Evidence: User story 029-07 scenarios; `integration_database_connections` as `sagat_app`.

## Phase 10 — User story 029-08 Identity-provider groups stay out (P3)

- [ ] Task 029-057 [P] [User story 029-08] Tests that token group and role claims confer nothing by themselves, that an external group and its members are read-only here (`EXTERNAL_GROUP_READ_ONLY`), and that a fresh external membership counts and a stale one does not (rows written by design 013's sources, or by `tests/support` before 013 is built). Refs: Requirement 029-009. Evidence: integration test.
- [ ] Task 029-058 [User story 029-08] Hand `contracts/group-source.md` to the 013 owner as the dependency contract (documentation only, no schema). Refs: Requirement 029-009. Evidence: dependency note merged in 013. *Note (2026-11-24):* design 013 adopts the contract (its Requirement 013-014 and Architecture decision 0142) and the contract is amended (SCIM in 0.3.0); tick when design 013 merges.

## Phase 11 — Polish and release gates

- [ ] Task 029-059 Fault suite `tests/fault/custom-roles-folders/`: crash at each statement of every access change, create-in-folder, move, preview/apply and membership deletion; audit insert failure; store unavailable; corrupt rows; duplicates; restart. Refs: NFR-029-DUR, Requirement 029-027. Evidence: Success criterion 029-007.
- [ ] Task 029-060 Race suite: revocation vs in-flight Query/Update, approval decision and disclosure; revocation vs signal/update; granter reduction vs grant. Refs: Requirement 029-021. Evidence: Success criterion 029-006.
- [ ] Task 029-061 [P] Canary suite for logs, spans, metrics, audit and error bodies. Refs: Requirement 029-027, Requirement 029-029, NFR-029-OBS. Evidence: Success criterion 029-012.
- [ ] Task 029-062 [P] Six-SDK scenario `tests/contract/sdk-conformance/scenarios/access-control.json` and reason handling in `sdks/{typescript,go,python,dotnet,java,rust}`. Refs: Requirement 029-033. Evidence: `sdk_conformance` for all six (Success criterion 029-009).
- [ ] Task 029-063 [P] Ceiling tests for every row of the plan's ceilings table. Refs: Requirement 029-030. Evidence: Success criterion 029-011.
- [ ] Task 029-064 Benchmark `tests/performance/reports/custom-roles-folders.md`: environment, added latency per request (including the per-admission requirement read) and per filtered listing, fence waits with a long reader, the measured latency difference between hidden and missing targets (Gap 1457), failures. Refs: NFR-029-PERF. Evidence: Success criterion 029-013.
- [ ] Task 029-065 Compatibility gate: tenants without access objects unchanged except the declared `/version` carve-out; update `*.baseline.json`. Refs: Requirement 029-034, NFR-029-COMP. Evidence: Success criterion 029-014.
- [ ] Task 029-066 Merge fragments into the canonical OpenAPI, manifest schema and remediation table; regenerate `docs/reference/{api,cli}.md`. Refs: Requirement 029-022, Requirement 029-028. Evidence: `contract_developer_experience`; CI `contracts`.
- [ ] Task 029-067 [P] Runbook `docs/runbooks/access-control.md` (delegation, restriction, preview, revocation, requirement and downgrade procedure, worker-binding caveat) and updates to `docs/runbooks/{security-governance,control-plane,studio}.md`, `docs/reference/glossary.md`, `docs/architecture/security-and-sandbox.md`, cross-notes for G39/G49 in `docs/specs/009-security-multitenancy/research.md`. Refs: Definition of Done. Evidence: documentation review.
- [ ] Task 029-068 Make `quickstart.md` executable as `e2e_custom_roles_folders quickstart::`, comparing CLI and REST answers. Refs: Requirement 029-032. Evidence: run log (Success criterion 029-016).
- [ ] Task 029-069 Final gates: `cargo fmt`, `clippy -D warnings`, `check-architecture.py`, `check-agent-config.py`, runtime-role suites, workspace tests; `docs/specs/029-custom-roles-folders/traceability.md` and `docs/project/traceability.md` with actual results, failures and skips. Refs: all. Evidence: recorded output.

## Dependencies and order

- Task 029-003's registry is built (Task 018-080); its 029 part comes with Phase 2. Phase 2 blocks every story; Task 029-017 waits for Task 029-012; Task 029-022–024
  wait for Task 029-013/014/016.
- User story 029-01 → User story 029-02 → User story 029-03; User story 029-04 needs User story 029-01 and User story 029-03; User story 029-05 and restriction wait for the gate (Task 029-039); User story 029-07
  enables its kinds through its own battery entries; User story 029-08 is independent.

## Parallel opportunities

- Phase 2: Task 029-004, Task 029-008, Task 029-009, Task 029-010 in parallel; Task 029-005 then Task 029-013.
- Each story's test-writing task runs in parallel with the previous story's implementation.
- Task 029-025, Task 029-026, Task 029-040, Task 029-051, Task 029-061, Task 029-062, Task 029-063, Task 029-067 touch separate files.

## Implementation strategy

MVP = prerequisite release + Phase 2 + User story 029-01 (custom roles, fail-closed migration of call sites). Then groups
and open folders. Restriction and operation lists ship per item kind only after their gates. Each increment
carries its own evidence; an unchecked task is not a shipped guarantee.

## Build slices (2026-11-24)

Two builders run the feature in parallel without touching the same crates or frontend folders. Slice 0 is serial; the
call-site migration (Task 029-022 to Task 029-024) touches every module of `crates/application` and the stores, so it runs in a
window agreed with the coordinating session, module by module in short pull requests, while no other feature's lane
edits the authorization lines of the same module.

| Slice | Tasks | Paths it may change | Starts after |
|---|---|---|---|
| 0, one builder | Task 029-002, Task 029-004 to Task 029-010, Task 029-015, Task 029-016 | `tests/Cargo.toml`, `tests/contract/custom-roles-folders/fixtures/`, `crates/domain/src/{access,identity,audit,quota}.rs`, the access migration, `crates/api-http/src/error.rs`, `crates/telemetry/src/metrics.rs`, `contracts/openapi.yaml` (`x-access` on every operation), `scripts/check-architecture.py` | feature 027's slice 0 merged (both change `identity.rs`, `audit.rs`, `quota.rs` and the OpenAPI document) |
| Lane A, the server builder | A1: Task 029-003, Task 029-011 to Task 029-014, Task 029-017. A2 (the window): Task 029-018 to Task 029-024, Task 029-026. A3: Task 029-027 to Task 029-039, Task 029-041. A4: Task 029-042 to Task 029-050, Task 029-054 to Task 029-057 | `crates/domain/src/access.rs`, `crates/application`, `crates/infra-postgres`, `crates/api-http` (access routes, extractors, `streams.rs`), `apps/control-plane` | slice 0 |
| Lane B, the clients builder | B1: Task 029-025, Task 029-062 (CLI roles and assignments; the six SDKs' reasons). B2: Task 029-051 (Access screens in `features/access/`). B3: the CLI parts of Task 029-028 and Task 029-031, then Task 029-040 once feature 028's Task 028-073 has moved the manifest rules out of `apps/cli/src/manifest.rs`. B4: Task 029-052, Task 029-053 (folder tree on the list pages, after design 050's editor slice) | `apps/cli/src/access.rs` and `args.rs`, `sdks/`, `frontend/apps/studio/src/features/access/`, the list pages of `features/{workflows,scripts,connections}`, new files in `src/ui/`, `tests/e2e/custom-roles-folders/` | slice 0 |
| Join | Task 029-058 to Task 029-061, Task 029-063 to Task 029-069 | tests, reports, documents | both lanes |

