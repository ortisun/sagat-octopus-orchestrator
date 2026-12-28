# scripts

Checks, test selection, packaging and compatibility tests that are run from the repository
root. Each script says in its first lines what it needs and what it writes.

## Checks

| Script | What it does | Run by |
|---|---|---|
| `verify.sh` | Runs on this machine what CI will run for the branch, and prints one line for each check. Builds in a private target folder outside the repository. `--all` runs what a release runs. | you, before a pull request |
| `check-architecture.py` | Fails when a crate depends on a layer it must not know, when the domain imports an infrastructure crate, or when a migration grants the runtime role a privilege it must not hold. | CI, every pull request |
| `check-docs.py` | Reports dead links, pages missing from their folder's index and generated pages out of date under `docs/`. `--write` regenerates `docs/specs/README.md` and `docs/project/timeline.md`; `--strict` fails on an error. | CI, every pull request |
| `check-migration-order.py` | Fails when a PostgreSQL migration would not apply in order to an upgraded database: two migrations share a version, one lacks its down, or, against the last release tag and the base of a pull request, a migration they hold was removed, renamed or had its up changed, or a new one sorts below the newest they hold. The one exception is a hotfix merged forward: a migration whose first line (or second, after `-- no-transaction`) is `-- hotfix: X.Y.Z` and which is identical to the file at tag `vX.Y.Z` (design 053, Requirement 053-009). | CI, every pull request and release push |
| `check-offered-minor.py` | Fails when `PROTOCOL_MINOR`, the worker-protocol minor the server offers, differs from the one `sdks/SPEC.md` states, when a `*_PROTOCOL_MINOR` constant has no row in its register, or when a minor defined above the offered one has no compile-time assertion that stops a build offering it. | CI, every pull request and release push |
| `check-release-notes.py` | Fails when the release notes being written do not name, by its variable, a switch that the `--help` of a binary lists as on by default now and that was absent or off at the last release tag; when a switch is on in one binary and off in another; or when the help states a default the code does not use. See [What the notes must say](../docs/releases/README.md#what-the-notes-must-say). | CI, every pull request and release push |
| `check-released-scenarios.py` | Fails when a conformance scenario or golden file that the last release had is different now and `tests/contract/sdk-conformance/released/<tag>.json` does not declare it with a reason. See [The SDKs of the last release](../tests/contract/sdk-conformance/README.md#the-sdks-of-the-last-release). | CI, every pull request and release push |
| `check-protocol-against-release.py` | Runs `buf breaking` on `worker.proto` against the one of the last release tag, so a change that breaks wire compatibility fails even when the baseline was regenerated. | CI, the contracts job of a release |
| `check-vendor.py` | Fails unless the vendored Kafka client equals its registry source apart from the one reviewed override. | CI, the full run of a release |
| `check-upgrade-boundary.py` | Reads the upgrade tests for the boundaries they declare, before the released producer is compiled. A lexical check, not a proof. | CI, the full run of a release |
| `check-capacity-activation.py` | Fails when production code calls the capacity lease producers that are still switched off. Temporary: it goes when that work is activated. | CI, the full run of a release |

## Test selection

| Script | What it does |
|---|---|
| `select-test-targets.py` | Decides what CI runs: on a pull request, the tests of what the change touches; on a release, everything. `verify.sh` asks it the same question. |
| `next-feature-id.py` | Prints the next free feature number, read from every branch. |

## Packaging and release

| Script | What it does |
|---|---|
| `release-version.sh` | Prints the development version and reports drift. Use `--release` to require agreement across all six SDKs, the Studio, the chart, the lake runner and both API documents. |
| `package-sdks.sh` | Builds the distribution artifacts of the SDKs into an empty folder. Publishes nothing. |
| `package-rust-sdk.sh` | Builds the Rust SDK crate, then compiles and runs a consumer of the packaged artifact. |
| `smoke-compose.sh` | Builds the image, starts its own Compose project, checks the first day end to end, and removes only what it started. |

## Compatibility with released versions

These build an old release from its tag and run it against the current code. They need the
toolchains of that release and a private target folder. CI calls the two marked so, on a
release; the others are run by hand when the code they cover changes.

| Script | What it proves |
|---|---|
| `test-release-upgrade-profile.py` | An upgrade from the last release with runs in flight (called by CI on a release). |
| `test-released-sdk-compat.sh [--plan] [TAG]` | The SDKs of a release (by default the last one) play, against the current server, every conformance scenario that release had; only what `tests/contract/sdk-conformance/released/<TAG>.json` declares may differ (called by CI on a release). |
| `test-payload-classification-compat.sh` | Processes of version 0.1.0 read what the current code writes for classified payloads. |
| `test-payload-classification-surfaces.sh` | HTTP bodies are the same as before payload classification. |
| `test-payload-classification-process-faults.sh` | Classified payloads survive a real process crash. |
| `test-legacy-collection-output-view.sh` | The current reader reads collection output written by an older writer. |
| `test-legacy-collection-inflight-report-v1.sh` | Reports of a collection in flight from an older version are ordered correctly. |

## One-off tools

| Script | What it does |
|---|---|
| `migrate-docs.py` | Moved the documents into their present layout on 2026-12-11. It stays so that a branch cut before that day can run it before merging `develop`; see the `merge-develop` skill. Remove it when no such branch is left. |

The tests of the Python scripts are in `scripts/tests/`:

```sh
python3 -m unittest discover -s scripts/tests
```
