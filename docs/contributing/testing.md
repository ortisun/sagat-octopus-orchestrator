---
title: "Testing"
type: guide
area: contributing
date: 2026-10-07
summary: "The kinds of test, what each proves, what a pull request runs and what a release runs."
---

# Testing

## Pyramid

- Unit: journal event reduction, DAG planner, backoff policies, IR validation, authz, serialization.
- Integration: real Postgres via Testcontainers, real NATS JetStream, S3-compatible object store, HTTP stub and MinIO when feasible.
- Contract: REST OpenAPI, gRPC Protobuf, AsyncAPI and `SDK compliance suite` per language.
- Property-based/model-based: state and ordering invariants; forbid terminal→running without creating a new instance.
- Fault injection: interrupt workers at claim/execute/ack, cut off the database/broker, duplicate messages, delay timers, diverging clocks, S3 outage.
- Security: cross tenant, secret exfiltration, code sandbox breakout, webhook replay, SSRF, RBAC, quotas.
- E2E: author→publish→trigger→run→saga compensation→visualize; inline code TypeScript and C#; human approval.
- Load/stress: partitioning, active steps, 10k/100k/1M waits, pools/quotas, high fanout, huge DAG and backpressure.

## What CI runs

The rule is in the constitution (Development Workflow, CI gates) and is checked by `scripts/tests/test_ci_workflow.py`.

**A pull request** runs only the tests of what it changes (a merge into `develop` starts no run, since the push that
merges a pull request would prove again what the pull request proved):

- the unit tests of the workspace packages that contain a changed file and of every package that depends on one of them,
  directly or not (`cargo test -p <package>`), and every package when
  `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/`, `clippy.toml`, `rustfmt.toml` or `vendor/` changes;
- the unit tests of an SDK when a file under `sdks/<language>/` changes, of the Studio when a file under `frontend/` changes,
  and of the scripts when code under `scripts/`, the [parity work list](../../tasks/todo.md)
  or its [comparison matrix](../../tasks/reviews/2026-12-27-competitive-parity/matriz.html) changes.
  Run the unit tests of the lake runtime (Python, `runners/lake/`) with the
  audit of its lock when a file other than Markdown under it changes;
- the integration suites (the `sagat-tests` targets: integration, contract, fault, e2e and performance, which start
  PostgreSQL through Testcontainers) that were themselves changed: the suite whose directory holds a changed file (the
  deepest one, so `tests/contract/<feature>/rest/` does not select its parent) or whose `[[test]]` entry is new or
  changed. A changed package does not select a suite because the suite uses it, or uses what depends on it: the suites are
  expensive and the release runs all of them. The browser
  suites when `frontend/e2e` or `examples/` changes; the SDK suites when `sdks/<language>/conformance` changes; the lake
  suites (`integration`, `fault`, `e2e` and `performance` of `iceberg-writes`) when `runners/lake/` changes; the budget of the
  hot path (`integration_claim_transition_efficiency`, design 038) when a file of `crates/infra-postgres/` or of the worker,
  execution and run modules of `crates/application` changes (constitution 4.4.0, Owner decision 2026-11-12-4). The same change will
  also run design 052's throughput regression gate (constitution 5.1.0, Owner decision 2026-11-25-3): base and head
  alternated on the standard hosted runner, failing on a slowdown beyond the minimum detectable effect of its recorded
  pilot. The gate is not built yet (Task 052-11); until it is, nothing runs it. Design 052's chart checker
  (`scripts/check-chart-wake.py`) will run in the `documentation` job on every pull request (constitution 5.1.0); until
  it does, it runs in the `architecture` job and at every full run and release.
  The step logs of design 041 (constitution 4.5.0, Owner decision 2026-11-15-10; Task 041-32): a file of the server's step-log code
  (a `step_logs` module or directory of any crate, a `step_log*` migration, the gRPC limits and service, the execution
  and scripts routes, the scripts service, the maintenance store and the scheduler's passes) selects
  `integration_step_logs`, the budget and isolation suite `integration_claim_transition_efficiency` and the fitness tests
  of `contract_platform_foundation`; the report path that stores a carry (the worker module of `crates/application` and
  the execution module of `crates/infra-postgres`) also selects `integration_step_logs`; and the worker protocol
  (`worker.proto`, also when it is read as a contract) and each SDK's capture code select `integration_step_logs` and
  `sdk_conformance`.
  A contract file (`docs/specs/<feature>/contracts/`, Markdown included) selects the contract suites (`tests/contract/`) and
  the workspace packages whose Rust sources read it, and the packages that depend on those; the selector finds them from
  the string literals that are paths to the file, or to its directory joined with its name (constitution 4.6.0,
  Owner decision 2026-11-20-7). An integration, fault, e2e or performance suite that also reads a contract is not selected by it.
  What is shared selects no suite: `tests/support`, `tests/fixtures`, any other `runners/` directory, a dependency of
  `tests/Cargo.toml` and `Cargo.lock` (which does select the unit tests of every package) are used by suites nobody
  changed, and the release runs those (Owner decision 2026-11-06-2). The log of the selector says
  `select no suite: <file> is shared by the suites` so that nobody wonders why a suite did not run.

Every pull request, whatever it changes, runs the job `architecture`: the architecture rules
(`scripts/check-architecture.py`) and the document check (`scripts/check-docs.py --strict`: links, folder indexes,
generated pages). A pull request that changes a Rust package also runs `cargo fmt --check` and `clippy` on the
packages it changes; one that changes a script runs the unit tests of the scripts.

Nothing else runs: no contract validation, no advisory audit, no upgrade, Compose smoke-test, scale or native-runner
job. Apart from contract files and the parity work list, a change confined to Markdown,
`.claude/` or `infra/` runs only the job `architecture`.

**A release** runs everything: every unit test and integration suite, formatting, `clippy`, the checks above, the contract
and observability validation, the advisory audit, and the upgrade, Compose smoke-test, scale and native-runner jobs. A
release is a push to `main`, `release/**` or `hotfix/**`, a tag `v*`, a pull request into one of those branches, a manual
run (`workflow_dispatch`), a change of `.github/workflows`, or any run with no usable base commit. For the lake runtime
that adds the types and lint, the image build, the smoke test of the image and its SBOM; its lock is also audited every
week by `.github/workflows/lake-audit.yml`.

**How the selected suites run.** The integration suites that the rules above select, for a pull request or a release,
run in parallel shards: jobs `integration suites (shard i of n)` of `ci.yml`, summed up by one job named
`integration suites`. Sharding changes how the suites run, not which suites run. Run one after another in one step, every
suite took longer than that step's 110 minutes although each one passed (run 44793165198), and a rerun cannot fix that.
`scripts/select-test-targets.py` plans the shards and writes them as `shards` (JSON) next to `targets`. It places the
suites greedily, longest first, each into the least-loaded shard. The durations are the measured ones on the CI runner,
from `scripts/integration-suite-durations.toml` (method and source runs in its header); a suite missing from that table
counts as 600 seconds. The planner starts with as many shards as the total needs at 1,800 seconds of test time each, which is the
longest suite (`integration_workflow_primitives`) and so the shortest any plan can be. It adds a shard while one holds
more than that, up to six shards. A change that selects a few suites gets one shard, a change that selects none gets no
shard and no job, and a release currently gets four. Each shard builds `sagat-tests` for its own targets, runs the
preflight steps of the suites it holds, then runs those suites with `--no-fail-fast`. The environment, the 110-minute
step limit and the runtime-role steps are the same as before. A failing shard does not cancel the others. The cost is one
build of `sagat-tests` per shard instead of one per run: about 17 to 29 runner minutes for each extra shard. The `rust`
job keeps formatting, `clippy` and the unit tests and no longer runs any suite.
`scripts/tests/test_select_test_targets.py` fails when the duration table and `tests/Cargo.toml` list different suites,
when a figure is longer than a shard, or when a release no longer fits in the shards allowed. Add a figure with a new
suite, remove it with the suite, and refresh the table the same way when a suite's time changes noticeably.

**Mutation testing** is not part of a pull request, of a merge or of the CI (Owner decision 2026-11-06-2). It runs when a release is
closed, by whoever closes it, over the guards that the release added or changed: each is weakened once, in a throw-away
copy of the tree, and a named test must fail. A survivor gets a test, or the code it guards is removed as unneeded, and an
equivalent mutant is said to be one. The repository has no mutation tooling, and the scripts are written for the occasion;
run each mutant with bytecode off (`PYTHONDONTWRITEBYTECODE=1`), because two mutants of the same size written within a second
share a bytecode cache entry and the second is then judged by the first one's code. The result goes in the release's
validation report. Until then the tests of a change are written first and seen failing, and nothing more is claimed for them.

What this costs, so it is not forgotten: a violation of a lint or of an architecture rule reaches `develop` and is found when
a release is closed, and a suite that reaches the code only over HTTP, without naming its package, is not selected for a
change to that package. Run the lints and the suites you affect before the pull request (`/verify`). Measured on the
repository: a change to a leaf package (`infra-egress`) selects 12 of the 83 suites, a change to `domain` selects 76,
because almost everything depends on it. A coverage map from test to file would select exactly; it is not built.

Measured on GitHub's runners on 2026-11-05, with two throwaway pull requests against `develop`: a change to one Markdown
file ran the selection job (8 s) and skipped every other job; a comment added to `infra-egress` ran only the `rust` job,
which took 28 min 51 s (the unit tests of that package and the 12 suites above), against 1 h 30 min for the same job in a
release, with every other job skipped. The first run of the release rule, the merge of the change that introduced it, ran
all 13 jobs green because it changed `.github/workflows`.

## Where the tests live and what they are called

`tests/<kind>/<feature>/` with `<kind>` one of `e2e`, `integration`, `contract`, `fault` and `performance`, and `<feature>` the
feature's name without its number (`tests/e2e/sdk-multilanguage/`). The Cargo targets of the `sagat-tests` crate are named the same
way, kind first (`e2e_sdk_multilanguage`, `contract_rest_security_multitenancy`), and a benchmark's report is
`tests/performance/reports/<feature>.md`. A number says nothing a name does not, and it makes a path hard to type and to read; the
number of a feature is kept where it is an identifier (`docs/specs/<number>-<name>/`, `FR-NNN-xxx`, `T0NN-xxx`).

## Local integration resource profile

Run `bash scripts/verify.sh` with a private `CARGO_TARGET_DIR`. The selected database and handover
suites build their process binaries first. The inline sandbox suites use the local C# images
or build missing images from the [builder](../../runners/dotnet/Dockerfile.builder) and
[runtime](../../runners/dotnet/Dockerfile.runtime) definitions. Use `--all` to include all three
groups. The `--no-tests` option skips fixture preparation.

If a C# draft stays queued, check the builder and runtime logs in `$CARGO_TARGET_DIR/verify-logs`.
A runner without both images cannot claim that draft. If a process binary is missing, check the
database runner or handover build log and any explicit binary path in the environment.

When Docker runs in a small VM, bound the number of independent test fixtures while preserving
all concurrency inside each test:

```sh
RUST_TEST_THREADS=2 cargo test --workspace --locked --no-fail-fast
```

The completion validation uses a four-CPU, 6 GiB Colima VM, an explicit `DOCKER_HOST`,
`CARGO_BUILD_JOBS=2`, `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`. Leave
`SAGAT_TEST_DATABASE_URL` unset to give each test process its own Testcontainers server.
Unrestricted host-level test parallelism reproduced transient PostgreSQL pool timeouts and HTTP
503s in the developer-experience fixtures. With two test threads, all 32 runnable DX tests and
all 11 event E2E tests passed against fresh containers. This is a test-runner resource profile,
not a change to production pool sizes, admission limits or the races exercised within tests.
Keep performance benchmarks separate and report their own concurrency and hardware. A benchmark scenario is `#[ignore]`
and its sizes default to a smoke run: a pull request that changes a `perf_*` target runs only the unit tests of its helpers
(CI runs the target without `--ignored`), and the sizes of the report come from the environment of the script that runs it
(`tests/performance/schedules-bulk-operations/run.sh` is the model: a disposable PostgreSQL of its own, the load of the machine
before and after every repetition, N repetitions, fragments the report is written from). The report says which bound each
scenario asserts and whether it held; a bound the data exceeds is a finding, not a number to loosen.

CI sets the Cargo dev and test profiles to `debug = "line-tables-only"`. This retains filename/line
backtraces while omitting type and variable debugging metadata; test commands are unchanged, and
`debug_assertions` and the build-script `DEBUG=true` value remain enabled for these profiles.

The Rust workspace job shares the SDK job's existing dependency-cache key (`sdks`) and enables
`cache-on-failure`. Both jobs use the same root workspace/profile; the action retains its compiler,
environment, platform and manifest hashes, and Cargo checks artifact freshness. Saving compiled
dependencies after a test failure lets later attempts reuse them. Every test gate still executes.
Workspace crates retain the action's default exclusion, so compiling/linking this repository's
test executables can still be substantial. Cache restoration alone does not establish a timing
improvement; inspect the cache-hit log and measured build stages before claiming one.

The loop-drain recovery test performs its expected-error downgrade probes on dedicated
PostgreSQL sessions. SQLx 0.9 returns early on a refused migration before its session advisory
unlock; returning that connection to a pool can block a later probe. The fixture acknowledges
unlock and closes the session before reporting its outcome, with bounded waits and database-scoped
lock assertions. This regression runs first in the capacity/migration CI preflight.

The cancellation tests in `fault_events_webhooks_messaging` check both the store's
`BeginSafely` and the SQLx driver. The workspace requires SQLx 0.9.1 or later in the 0.9
series for PostgreSQL rollback during a cancelled `BEGIN`. One test holds an advisory lock
until PostgreSQL reports that the pooled session is blocked after starting a transaction.
It cancels the request, releases the lock and checks that two statements on the same backend
receive distinct transaction identifiers. A shared identifier means the next borrower inherited
an open transaction. Investigate the driver and pool before deploying that version.

Scoped event quota tests separate a claimed event's durable retry from a mixed lookback/claim
tick. A controlled inbox SHARE permits native lookback while making UPDATE SKIP LOCKED defer
the claim; that tick need not increment a retry counter. The held-source case requires a
positive quota-refusal diagnostic, unchanged execution/receipt/accounting snapshots, and cold
lookback recovery after the explicit unlock. The independent dispatch case requires the stored
quota retry class and zero consumed attempts. Neither proof assumes an unobserved rollback
cleanup timing or relies on sleeping until a lock disappears.

## Critical matrix

| Scenario | Expected invariant |
|---|---|
| Crash after transaction before NATS | Task reappears via outbox |
| NATS redelivery | Single valid lease and single step commit |
| Crash after side effect | Idempotency/reconciliation prevents duplicate effect when the provider cooperates |
| Simultaneous timeout and signal | One atomic resolution, the other is a no-op/audited |
| Compensation also fails | Retry, `COMPENSATION_FAILED` state, human action |
| Version change during Run | Run stays on the pinned version |
| Executor runs malicious script | Isolation, limits and network enforced |
| Tenant A tries to query tenant B | 403/404 without metadata leakage |

## Reproducible benchmarks

Always profile: CPU/cores, RAM, DB size, index, HA config, number of shards/workers, tenancy, payload, operation mix, replay mode and window. Publish p50/p95/p99, sustainable throughput, failures and regression vs baseline.

**Target scenarios to prove**: 10k, 100k and 1M runs waiting for an event/timer without dedicated workers; 100, 1000, 5000 transitions/s on properly sized hardware; shutdown/restart of 30% of the workers over 20 minutes. Numbers are experimental hypotheses/targets and may not be reached in V1.
