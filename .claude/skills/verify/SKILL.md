---
name: verify
description: Run the checklist that says a change is ready - formatting, lints, architecture rules, document check, the tests the change can affect, the same suites as the least-privilege database role, and the extra checks of contracts, SDKs, the Studio and migrations - and report what each command printed. Use before saying work is done, before opening a pull request, and on the merged tree after merging branches.
when_to_use: "is it done; ready for a pull request; run the checks; verify the merge; what does CI check; run the gates"
---

# Verify a change

A result is reported only if it was seen. Run the checks, read what they print, and report
each one. A check that could not run is reported as not run, with the reason.

## 1. Run what CI will run

```sh
scripts/verify.sh                  # the lints and tests CI selects for this branch against origin/develop
scripts/verify.sh --runtime-role   # the same, and the suites again as the role sagat_app
scripts/verify.sh --all            # everything a release runs (hours; only before a release or after merging a stack)
scripts/verify.sh --no-tests       # formatting, lints and the two checkers
```

The script checks the free disk, builds into a target folder outside the repository, prints one
line for each check and keeps a log of each. It does not stop at the first failure.

The suites of `sagat-tests` start their own PostgreSQL in Docker. On a machine whose Docker
daemon is shared or stopped they fail for that reason alone: say "not run, no Docker", never
"passed" and never "flaky".

## 2. Add what the change needs

| The change touches | Also run |
|---|---|
| SQL, a permission or an HTTP operation | `integration_platform_foundation` (the privilege audit) and `integration_security_multitenancy`, both again with `SAGAT_TEST_AS_RUNTIME_ROLE=1` |
| `contracts/` (OpenAPI, the worker protocol, the events, the schema of the workflow document) | `contract_developer_experience`, the `contract_rest_*` suites, `(cd frontend/apps/studio && npm run api && npm run check:api)`. A new operation needs a body in the cross-tenant battery and its marker. The pinned baseline of the OpenAPI document is never rewritten. |
| A new error code | the help in `apps/cli/src/diagnostics.rs` and the section in `docs/quickstarts/errors.md`, same sentence; `cargo test -p sagat-cli` |
| An SDK or a conformance scenario | every check in `sdks/AGENTS.md`, then the scenario without the switch that rewrites its golden file |
| The Rust SDK's dependencies | its four lock files move together: the root, `sdks/rust`, its conformance crate and its consumer crate |
| The Studio | `frontend/AGENTS.md` |
| A migration | `/migration` |

A golden or generated file is rewritten only after reading the diff; then the test runs again
without the switch.

## 3. When a check fails

1.  Read the first error in its log, not the last line.
2.  Reproduce it alone: `cargo test -p <package> --test <target> -- <test name> --exact --nocapture`.
3.  A test that fails once in several runs has a cause: a race, a shared port, a full disk
    (`ENOSPC` in the Docker machine: rerun only the names in the `failures:` block, in a fresh
    process, and report both runs). Find it. Do not retry until green and do not delete it.
4.  A build that hangs is killed by its process id (`pgrep -fl rustc`), never by pattern.

## 4. Report

For each check: the command, the result with its counts, and how long it took. Then what was
not run and why, and anything that failed once and passed on a rerun, with its cause. Tick a
step of the plan only for what this output proves.

After merging more than one branch into `develop`, run the checklist on the merged tree: a
merge into `develop` starts no CI, so this is the only check it gets before a release.

When you finish, remove your target folder (`rm -rf "$CARGO_TARGET_DIR"`), and only yours.
