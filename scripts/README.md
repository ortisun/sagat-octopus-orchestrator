# Repository verification and packaging scripts

## Overview

Architecture/configuration/vendor fitness checks, version consistency, SDK packaging and disposable Compose smoke verification. Test-only scripts are outside this contract inventory.

## Interface

- `check-agent-config.py [repo-root]` validates agent configuration and documentation links; `check-architecture.py [--metadata FILE]` checks crate layers/dependencies/cycles. [check-agent-config.py:check] [check-architecture.py:main]
- `check-design-docs.py [--root DIR]` checks the design docs under `docs/designs` (sections, status, task ids, evidence, owner gates, the approval record, the body rule against the reviewed commit) and the constitution's principle hashes; `egm-tree-hash.py <plugin-dir>` prints the content hash of an installed EGM plugin; `next-feature-id.py [--root DIR]` prints the next free feature number. [check-design-docs.py:main] [check-design-docs.py:Checker] [egm-tree-hash.py:tree_hash] [next-feature-id.py:main]
- `select-test-targets.py --base <sha>` decides what CI runs: the packages whose unit tests run (the changed ones and their dependents), the SDKs, the Studio and the scripts, and the `sagat-tests` targets that were themselves changed (plus the hot-path budget, `integration_claim_transition_efficiency`, when the PostgreSQL adapter or the claim and command path changes; the step-log suites of design 041, `integration_step_logs` with the budget and the fitness tests of `contract_platform_foundation` or with `sdk_conformance`, when the server's step-log code, the report path that stores a carry, the worker protocol or an SDK's capture code changes; and the contract suites and packages that read a changed contract file), or everything for a release (a merge into `develop` starts no run, so it is never asked about a push to `develop`); it prints why and writes `full`, `crates`, `sdks`, `frontend`, `scripts`, `lake`, `targets`, `any`, `all` and `shards` (the selected suites spread over parallel CI jobs by their measured durations in `integration-suite-durations.toml`) to `$GITHUB_OUTPUT`. [select-test-targets.py:main] [select-test-targets.py:scope] [select-test-targets.py:plan_shards]
- `check-docs-first.py --base <rev> [--head <rev>]` fails a pull request whose own commits change behaviour code (`crates/`, `apps/`, `sdks/`, `runners/`, `frontend/apps/`, `infra/`, migrations) and no file under `docs/` or `specs/`, unless each such commit carries `Docs: none, <reason>`; it prints every exemption, warns when code came before the first document, and judges only commits whose tree contains the script (constitution 4.7.0, Documentation first). [check-docs-first.py:main] [check-docs-first.py:judge]
- `check-plain-words.py --base <rev> [--head <rev>] [--all]` refuses abbreviations (such as "rule R8", "architecture B1", "slice S5", "mutation W3", "UT") in the Markdown lines under `docs/` and `specs/` and the code-comment lines that a pull request's own commits add; `--all` reads every line instead, for measuring and for the sweep; after `docs/governance/identifier-scheme.md` says `Sweep: done` it also refuses the old identifier forms (constitution 4.7.0, Words in full). [check-plain-words.py:main] [check-plain-words.py:findings]
- `check-migration-order.py [--head REV] [--base REV] [--release TAG]` checks that the PostgreSQL migrations apply in order to an upgraded database: every version has one name and both its up and its down; against the last `v*` release tag, every other release tag whose migrations the head holds in full, and the base of a pull request, no migration they hold is removed, renamed or has its up changed, and every new one sorts above the newest they hold, except a hotfix merged forward; a new migration that carries the hotfix header (`-- hotfix: X.Y.Z`, first or after `-- no-transaction`) must be identical to the one at tag `vX.Y.Z`, or, before that tag exists, name the release CI passes as `--hotfix-release` on `hotfix/X.Y.Z` and `main`; it sorts below a reference's newest only when that newest is not part of its release (design 053, Requirement 053-009). The head defaults to the working tree; CI runs it on every pull request and release push. [check-migration-order.py:parse] [check-migration-order.py:compare]
- `check-protocol-against-release.py [--buf PATH] [--release TAG]` runs `buf breaking` on `worker.proto` against the one of the last `v*` release tag, found by name outside `sdks/` in both trees; exit 1 on a breaking change, 2 when the protocol or the tag cannot be found. [check-protocol-against-release.py:main]
- `check-vendor.py` verifies the exact upstream snapshot and reviewed manifest override. `release-version.sh` prints the product version after checking workspace, SDK packaging and Studio declarations. [check-vendor.py:verify] [release-version.sh:workspace]
- `package-sdks.sh [output-directory]` builds six-language artifacts and consumers; `package-rust-sdk.sh <output-directory>` packages committed Rust SDK source and runs an extracted-artifact consumer. [package-sdks.sh:SDK_VERSION] [package-rust-sdk.sh:output_dir]
- `check-docs-index.py [--root DIR]` keeps `docs/` in order: every folder has a `README.md` index that links every file and folder in it (review reports excepted), `docs/README.md` links every folder, and no relative link of an index points nowhere. [check-docs-index.py:check] [check-docs-index.py:main]
- `check-offered-minor.py [--root DIR]` checks that `PROTOCOL_MINOR`, the worker-protocol minor the server offers, is the one `sdks/SPEC.md` states in its register of minors; that every `*_PROTOCOL_MINOR` constant under `crates/` has a row there; that a constant above the offered minor has the compile-time assertion that stops a build offering it; and that the document says nowhere else that the server offers another minor. CI runs it on every pull request and release push. [check-offered-minor.py:check]
- `check-release-notes.py [--release TAG]` checks the release notes being written (`docs/releases/unreleased.md`, or `docs/releases/X.Y.Z.md` once the workspace version is raised) against the last `v*` tag: they name every switch that the `--help` of a binary under `apps/` lists as on by default now and that was absent or not on at the tag; a switch is on in every binary that lists it, or off in every one; the help states the default of a switch the code reads through `flag` or `flag_or`; and the notes of each version name it in their first heading. CI runs it on every pull request and release push. [check-release-notes.py:check]
- `test-released-sdk-compat.sh [--plan] [TAG]` builds the SDKs of a release (by default the last `v*` tag) from the tag and plays against the server of this checkout every conformance scenario the release had; the only differences allowed are those declared in `tests/contract/sdk-conformance/released/<TAG>.json`. It needs Docker, the SDK toolchains and an absolute `CARGO_TARGET_DIR`; CI runs it for a release (job `released-sdks`). [test-released-sdk-compat.sh:release_commit]
- `smoke-compose.sh` supports `ENV_FILE`, optional `SAGAT_BIN` and `SAGAT_SMOKE_BROWSER` for isolated stack and user-journey checks. [smoke-compose.sh:ENV_FILE] [smoke-compose.sh:SAGAT_BIN] [smoke-compose.sh:SAGAT_SMOKE_BROWSER]

## Invariants

- Architecture checks enforce domain dependency allow/deny lists, inward layer dependencies and no workspace cycles. Agent checks enforce instruction/skill budgets, read-only reviewer allowlists, hooks, ADR identity and links. [check-architecture.py:DOMAIN_ALLOWED] [check-architecture.py:ALLOWED_LAYER_DEPS] [check-agent-config.py:check]
- Vendor validation requires exactly 84 upstream files with recorded hashes, forbids symlinks/special files and permits only the reviewed zstd manifest substitution. [check-vendor.py:FILE_COUNT] [check-vendor.py:verify]
- Packaging refuses conflicting output/working directories; Rust packaging requires clean committed SDK source and an external absolute Cargo target directory. Cleanup removes only directories created by that invocation. [package-sdks.sh:cleanup] [package-rust-sdk.sh:CARGO_TARGET_DIR]
- Compose smoke reads environment data without sourcing it and owns a PID-scoped project. Version consistency requires matching semver declarations. [smoke-compose.sh:env_value] [smoke-compose.sh:PROJECT] [release-version.sh:workspace]

## Side Effects

- Fitness checks read files, hash contents and print results; architecture checking can invoke Cargo metadata. [check-agent-config.py:main] [check-vendor.py:main] [check-architecture.py:load]
- Packaging invokes language build/package/install tools, writes distribution artifacts, provenance/checksums and temporary consumer/cache directories. Compose smoke builds images, starts services, applies migrations/seeds, optionally runs workflows/browser journeys, then removes its own project and volumes. [package-sdks.sh:SHA256SUMS] [package-rust-sdk.sh:RUST_SDK_PROVENANCE] [smoke-compose.sh:cleanup]

## Verification

Run from the repository root:

```sh
python3 scripts/check-architecture.py
python3 scripts/check-agent-config.py
python3 scripts/check-design-docs.py
python3 scripts/check-vendor.py
bash scripts/release-version.sh
```

Commands are verification entry points, not results from this documentation pass. Use the repository resource profile in [AGENTS.md](../AGENTS.md) for Cargo builds; integration/drill commands need their declared services and tools.
