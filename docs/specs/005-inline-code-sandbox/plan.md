---
title: "Plan: Script registry, code editor and inline execution"
type: plan
area: specs
date: 2026-10-07
summary: "The steps that build feature 005, script registry, code editor and inline execution, with the proof that closes each."
---

# Plan: Script registry, code editor and inline execution

**Input:** `docs/specs/005-inline-code-sandbox/spec.md`, `plan.md`, `research.md`, `data-model.md`, contracts from 001.
**Format:** `[ID] [P?] [US?] Description with exact paths`. Run each phase's gates sequentially.

## Phase 1: Setup / contracts
- [x] Task 005-001 Check Requirement 005-001..FR-005-008, SCs and ADRs; record gaps in `docs/specs/005-inline-code-sandbox/research.md`. — gaps G96–Gap 120 and decisions D95–Decision 117 in `research.md`; the review of the implementation is Decision 116 (35 findings, what was done about each).
- [x] Task 005-002 [P] Define fixtures and contract validation in `tests/contract/inline-code-sandbox/fixtures/`. — there is no `fixtures/` directory: the bodies of the requests are built inline in `tests/contract/inline-code-sandbox/rest/conformance.rs` and the contract is the OpenAPI file, which the suite drives and validates every response against.
- [x] Task 005-003 [P] Document types, transitions and invariants in `docs/specs/005-inline-code-sandbox/data-model.md`. — `data-model.md` (tables, state machines, invariants, the artifact bundle, the build key).

## Phase 2: Foundation
- [x] Task 005-004 Create the necessary domain contracts/interfaces in `crates/script-registry/src/builds.rs` and invariant tests. — `crates/domain/src/scripts.rs` (ids, language, policy and its ceiling, limits, digest, failure codes, redaction) with its unit tests; there is no `crates/script-registry` (Gap 109).
- [x] Task 005-005 Implement ports/use cases in the appropriate module based on `docs/specs/005-inline-code-sandbox/design.md`. — `crates/application/src/{scripts,sandbox,script_signing}.rs` (the author's service, the runner's service, the ports).
- [x] Task 005-006 Write additive migrations and rollback/forward tests in `crates/infra-postgres/migrations/`. — `crates/infra-postgres/migrations/20261014000000_scripts.{up,down}.sql`: additive, reversible, checked with data present by `integration_inline_code_sandbox migration::*`.
- [x] Task 005-007 Create PostgreSQL integration and tenant isolation tests in `tests/integration/inline-code-sandbox/`. — `tests/integration/inline-code-sandbox/registry/` (41 tests; another tenant's script, version, test run and artifact are a `404` and the probe is audited).

## Phase 3: User story 005-01 — Edit and test a script in the browser (P1)
**Independent test:** Given an authorized author; When they write TS or Python code in Monaco and run a sandbox test; Then they receive filtered logs, result and inferred schema.
- [x] Task 005-008 [P] [User story 005-01] Write a Given/When/Then test for editing and testing a script in the browser in `tests/e2e/inline-code-sandbox/us01.rs`. — `tests/e2e/inline-code-sandbox/us01.rs` (10).
- [x] Task 005-009 [User story 005-01] Implement the domain path and error handling for editing and testing a script in the browser in `crates/script-registry/src/builds.rs`. — `crates/domain/src/scripts.rs`, `crates/application/src/scripts.rs`, `crates/infra-sandbox/src/docker.rs` and `apps/sandbox-runner` (not `crates/script-registry/src/builds.rs`, Gap 109).
- [x] Task 005-010 [User story 005-01] Integrate adapters and persistence for scenario User story 005-01 in `crates/application/` and `crates/infra-postgres/`. — `crates/application/src/scripts.rs`, `crates/infra-postgres/src/scripts.rs`, `crates/api-http/src/routes/scripts.rs`.
- [x] Task 005-011 [P] [User story 005-01] Add logs/traces/metrics and tenant/secret protection to scenario User story 005-01 in `crates/telemetry/`. — `script_runs_total`, `script_start_seconds`, `script_run_seconds`, `script_memory_peak_bytes`, `script_denied_total`, `script_records_lost_total` on the runner; nothing carries a tenant, a script, a digest or a secret as a label; redaction of the log and the result (runbook §4).
- [x] Task 005-012 [User story 005-01] Run and document duplicate, timeout, worker failure and tenant boundary tests for User story 005-01 in `tests/fault/inline-code-sandbox/`. — `fault_inline_code_sandbox loss::*` (a test run whose runner dies is run again by another), `engine::*` (the engine down is a retryable failure of the platform), `e2e_inline_code_sandbox::us01` (a test run without secrets, the log filtered), `integration_inline_code_sandbox trials::*` (a completion accepted once).

## Phase 4: User story 005-02 — Publish an immutable artifact (P1)
**Independent test:** Given an approved script with a lockfile; When the author publishes a version; Then the artifact digest is signed/immutable and new Runs pin the version.
- [x] Task 005-013 [P] [User story 005-02] Write a Given/When/Then test for publishing an immutable artifact in `tests/e2e/inline-code-sandbox/us02.rs`. — `tests/e2e/inline-code-sandbox/us02.rs` (8).
- [x] Task 005-014 [User story 005-02] Implement the domain path and error handling for publishing an immutable artifact in `crates/script-registry/src/registry.rs`. — `crates/domain/src/scripts.rs`, `crates/application/src/{scripts,script_signing}.rs` (not `crates/script-registry/src/registry.rs`, Gap 109).
- [x] Task 005-015 [User story 005-02] Integrate adapters and persistence for scenario User story 005-02 in `crates/application/` and `crates/infra-postgres/`. — `crates/application/src/scripts.rs`, `crates/infra-postgres/src/scripts.rs` (triggers make versions and artifacts immutable).
- [x] Task 005-016 [P] [User story 005-02] Add logs/traces/metrics and tenant/secret protection to scenario User story 005-02 in `crates/telemetry/`. — `script_builds_total{outcome}`, `script_build_seconds`, `script_bundles_refused_total`; the build log and the audit (`script.published`, `script.built`) carry no secret.
- [x] Task 005-017 [User story 005-02] Run and document duplicate, timeout, worker failure and tenant boundary tests for User story 005-02 in `tests/fault/inline-code-sandbox/`. — `fault_inline_code_sandbox loss::a_build_whose_runner_dies_is_taken_over…`, `integration_inline_code_sandbox builds::*` (a lease fenced by token hash, a late completion refused, a bundle that does not describe its version not signed, the wait before a build is offered again), `e2e_inline_code_sandbox::us02` (a forged signature and tampered bytes are not run).

## Phase 5: User story 005-03 — Run inline C# code (P1)
**Independent test:** Given a C# script with allowed NuGet references; When the author publishes; Then Roslyn compiles in a build worker and an isolated .NET host executes without a manual app deploy.
- [x] Task 005-018 [P] [User story 005-03] Write a Given/When/Then test for running inline C# code in `tests/e2e/inline-code-sandbox/us03.rs`. — A draft using the pinned Newtonsoft.Json package is tested, published, pinned by a workflow and executed by the real runner.
- [x] Task 005-019 [User story 005-03] Implement the domain path and error handling for running inline C# code in `crates/sandbox/src/policy.rs`. — `crates/domain/src/scripts.rs`, `crates/infra-sandbox/` and `runners/dotnet/`: Roslyn compiles in a build container and a distinct runtime image loads the signed v2 assembly bundle.
- [x] Task 005-020 [User story 005-03] Integrate adapters and persistence for scenario User story 005-03 in `crates/application/` and `crates/infra-postgres/`. — The existing language-neutral build lease, artifact signing, persistence and step execution paths carry C# v2 artifacts; the E2E test crosses all of them.
- [x] Task 005-021 [P] [User story 005-03] Add logs/traces/metrics and tenant/secret protection to scenario User story 005-03 in `crates/telemetry/`. — Existing runner metrics carry the `csharp` language label; container tests prove supervised host calls, secret redaction and direct-network denial without adding tenant or secret labels.
- [x] Task 005-022 [User story 005-03] Run and document duplicate, timeout, worker failure and tenant boundary tests for User story 005-03 in `tests/fault/inline-code-sandbox/`. — C# uses the same signed artifact/build-key, fenced lease and tenant-scoped queues; the fault suite takes over a lost C# test-run lease, and the container suite proves CPU timeout, cleanup and the runtime limits.

## Phase 6: User story 005-04 — Block a malicious script (P1)
**Independent test:** Given a script tries to access cloud metadata, the host, or exceed CPU; When the worker executes; Then egress and resources are denied, the failure result is audited.
- [x] Task 005-023 [P] [User story 005-04] Write a Given/When/Then test for blocking a malicious script in `tests/e2e/inline-code-sandbox/us04.rs`. — `tests/e2e/inline-code-sandbox/us04.rs` (8).
- [x] Task 005-024 [User story 005-04] Implement the domain path and error handling for blocking a malicious script in `crates/sandbox/src/supervisor.rs`. — `crates/infra-sandbox/src/docker.rs` (the supervisor of the container: the channel, the host calls, the limits) and `apps/sandbox-runner` (not `crates/sandbox/src/supervisor.rs`, Gap 109).
- [x] Task 005-025 [User story 005-04] Integrate adapters and persistence for scenario User story 005-04 in `crates/application/` and `crates/infra-postgres/`. — `crates/application/src/scripts.rs`, `crates/infra-postgres/src/scripts.rs` (`script.violation` audited once, with a cap).
- [x] Task 005-026 [P] [User story 005-04] Add logs/traces/metrics and tenant/secret protection to scenario User story 005-04 in `crates/telemetry/`. — `script_denied_total{kind}`; the audit stores `fetch <scheme>://<host>` or `secret <name>`, never a path, a query, a credential or a value.
- [x] Task 005-027 [User story 005-04] Run and document duplicate, timeout, worker failure and tenant boundary tests for User story 005-04 in `tests/fault/inline-code-sandbox/`. — `integration_inline_code_sandbox_containers` (23, in real containers: no network, metadata service, engine socket, host files, fork bomb, memory bomb, CPU burn, disk and log floods, a script that does not read its replies), `e2e_inline_code_sandbox::us04` (8), `fault_inline_code_sandbox races::*` (a cancelled run stops its script and leaves no container).

## Phase: Engineering design details (story-linked hardening)

- [x] Task 005-028 [User story 005-01] Implement deterministic build digest source+deps+toolchain+policy in `crates/script-registry/src/builds.rs`. — the build key is the SHA-256 of the length-prefixed language, source, lockfile, toolchain, policy and schemas (`build_key` in `crates/application/src/scripts.rs`); `integration_inline_code_sandbox builds::an_identical_build_is_reused…`.
- [x] Task 005-029 [User story 005-01] Implement C# runner with Roslyn/NuGet in `runners/dotnet/` isolated per container. — Pinned .NET 10 SDK/runtime images, an offline exact Newtonsoft.Json 13.0.4 catalog, separate build/runtime hosts and a managed-assembly-only artifact v2; `integration_inline_code_sandbox_containers::csharp` runs the real images.
- [x] Task 005-030 [User story 005-01] Implement egress permissions and cgroups/seccomp in `crates/sandbox/src/policy.rs` and manifests in `infra/helm/`. — the container's network, read-only root, capabilities, seccomp, cgroups and user are in `crates/infra-sandbox/src/docker.rs` (`config`) and the egress policy in `apps/sandbox-runner/src/host.rs`; there is no `infra/helm` in the repository: the deployment is `infra/docker/compose.yaml` (profile `sandbox`) and `docs/runbooks/scripts.md` (Gap 109).
- [x] Task 005-031 [User story 005-01] Add sandbox escapement/SSRF test in `tests/security/sandbox/`. — `tests/integration/inline-code-sandbox/sandbox/` (what a hostile script cannot do, in real containers) and `e2e_inline_code_sandbox::us04`; there is no `tests/security` target (Gap 110).

## Final Phase: Hardening / rollout
- [x] Task 005-032 Run the relevant REST/gRPC/AsyncAPI contract suite in `tests/contract/inline-code-sandbox/`. — `contract_rest_inline_code_sandbox` drives all 25 operations, normal and error paths, and validates each response against `openapi.yaml`; Redocly lint is valid with the 10 warnings of the baseline.
- [x] Task 005-033 Apply lint and acyclic dependency checks in `crates/` and product rules in `docs/architecture/`. — `cargo clippy --workspace --all-targets -- -D warnings` clean; `scripts/check-architecture.py` passes (19 packages, no cycle, the domain imports no adapter); the control plane's manifest has no dependency on the container driver (checked by reading it; the script does not enforce that one).
- [x] Task 005-034 Run the benchmark defined in `docs/specs/005-inline-code-sandbox/design.md` and publish the report in `tests/performance/reports/inline-code-sandbox.md`. — `tests/performance/inline-code-sandbox/` and the report `tests/performance/reports/inline-code-sandbox.md` (commit f907b6f, release build, real containers and PostgreSQL): every hypothesis held (warm start p50 104 ms TypeScript and 327 ms Python, a build 1.3 s and 0.6 s, an identical build 46 ms with no container, a test run 1.8 s, four containers at once 3.5x one, a hostile script gone within 0.5 s of its limit). The machine was loaded (load average 9 at the start). The first two attempts failed in the log-flood scenario and found a bug in the Node shim (Decision 118); the report says so.
- [x] Task 005-035 Review security, redaction, RBAC, README and runbook; record evidence in `docs/specs/005-inline-code-sandbox/quickstart.md`. — two independent reviews, security and correctness, 35 findings, each checked against the code (Decision 116); `docs/runbooks/scripts.md`, `docs/architecture/security-and-sandbox.md`, Architecture decision 0013, `README.md`; evidence in `quickstart.md`.
- [x] Task 005-036 Update FR/SC traceability and mark proven criteria in `docs/project/traceability.md`. — The 005 evidence table now records the isolated C# runner, exact offline NuGet catalog, schema-validated SBOM, executable Studio starter and syntax grammar. Go/Java runners, arbitrary dependencies and TypeScript/Python package installation remain outside the proven scope.

## Phase 7: User story 005-05/US06 — Native Go and Java 17 runners

**Independent Go test:** a real isolated builder produces a signed target-specific static ELF; a
runner whose native startup probe passed executes it from a sealed memory file under the production
profile and mediates fetch, secret, log and idempotency calls.

**Independent Java test:** a real isolated builder produces only Java 17 `Script` class files; the
production runtime verifies and loads them from memory and mediates the same host-call protocol.

- [x] Task 005-037 [User story 005-05] [User story 005-06] Record artifact, toolchain, isolation, native-target and rollout decisions in `docs/adr/ADR-0024-go-and-java-use-native-v3-artifacts.md`, `spec.md` and `plan.md`.
- [x] Task 005-038 [User story 005-05] [User story 005-06] Add exact additive v3 validation in `crates/infra-schema/src/bundle.rs`: canonical/base64 gzip, decompression bomb and malformed-member rejection, target-specific static ELF checks, Java 17 class name/version/count checks, duplicate/unknown-field rejection and unchanged v1/v2 fixtures.
- [x] Task 005-039 [User story 005-05] Implement and prove `runners/go/` under the exact build/runtime limits: fixed offline module, read-only prebuilt standard-library cache, canonical gzip, signed native target and four-seal direct-fd execution with sealed input fd 3. — The native ARM64 `DockerSandbox::probe_go` passed the production build, validator and runtime path in 1.26 s with 256 MiB, one CPU, 64 processes and 32 MiB `noexec` scratch. The proof artifact was a 1,835,156-byte static ELF and 778,628-byte canonical gzip. AMD64 remains independently gated by Task 005-043.
- [x] Task 005-040 [User story 005-06] Implement `runners/java/`: fixed `javac --release 17 -proc:none` builder, pinned trusted API/Jackson, bounded `Script.class`/nested classes, parent-first in-memory runtime and JSON map/list/primitive contract. — Native ARM64 build/runtime containers passed the unchanged isolation profile; shared supervisor host-call tests remain Task 005-042.
- [x] Task 005-041 [User story 005-05] Configure one Go target per runner deployment and run the bundled compile-and-execute startup probe before capability advertisement; omit optional Go on failure and fail readiness/startup when Go is required. Add homogeneous-pool deployment validation until worker claims become target-aware. — `SAGAT_RUNNER_GO_TARGET` accepts only the exact v3 targets, `SAGAT_RUNNER_GO_REQUIRED` makes failure fatal, and runner startup probes before collecting/advertising toolchains; config/startup tests pass 17/17. Deployment homogeneity is required by Architecture decision 0024 and the quickstart until claims become target-aware.
- [x] Task 005-042 [User story 005-05] [User story 005-06] Add real-container supervisor tests for successful compile/run, fetch, secret, log, idempotency, redaction, network denial, timeout/resource enforcement, non-empty lockfile rejection, target mismatch and cleanup. Run existing TypeScript/Python/C# real-container regressions unchanged. — Native ARM64 production-path tests passed Go/Java mediation, redaction, direct-network denial, target mismatch, Go CPU timeout and zero leftovers; v3 malformed/lockfile units pass; the existing TS/Python/C# real-container suite passed 30/30 serial cases. In edf6374e4, the three Studio starter container tests passed on ARM64 for TypeScript, Python, C#, Go and Java. `studio_starters_require_a_runner_for_their_own_language` passed under the runtime role for all five languages.
- [x] Task 005-043 [User story 005-05] Add a native Linux AMD64 CI proof through the exact production builder, validator, startup probe and sealed-memory runtime before enabling `linux-amd64`. Do not substitute ARM emulation, executable scratch or a relaxed seccomp profile. — Native AMD64 job [114653433277](https://github.com/ortisun/sagat-octopus-orchestrator/actions/runs/38200759888/job/114653433277) passed the production startup probe and six Go/Java build/run samples (2 tests, 32.18 s); native ARM64 job 114653433252 also passed on commit `4aeb618`.
- [x] Task 005-044 [User story 005-05] [User story 005-06] Bind compiler/ABI/target/compression-or-JSON/image identities into build provenance and SBOM metadata, keep compressed Go startup frames bounded, and preserve artifact signature coverage of all v3 metadata.
- [x] Task 005-045 [User story 005-05] [User story 005-06] Publish cold/warm measurements and final image identities in the feature 005 performance report and quickstart for every enabled native target; never include an unproven target. — `tests/performance/reports/inline-code-sandbox-go-java.md` records six native ARM64 isolated build/run samples per language, exact toolchain identities, resource/profile evidence and zero leftovers. The report and quickstart explicitly leave AMD64 pending Task 005-043 rather than inferring it from ARM64; its native result must be added before that target is enabled.

## Dependencies & independent delivery

- This feature requires: 001, 002, 009.
- User story 005-01 creates the smallest vertical slice; User story 005-02..US04 can evolve after Foundation, with stable contracts.
- `[P]` tasks are parallel only if they do not change the same file/contract.
- No `[ ]` may become `[x]` without a verifiable test/artifact.

## Incremental implementation strategy

Contract → first failing test → domain → adapter → happy path → failure/recovery → observability → security gate → performance → release.
