#!/usr/bin/env bash
# Play the SDKs of a release against the server of this checkout: every conformance scenario that the release had.
# Usage: scripts/test-released-sdk-compat.sh [--plan] [TAG]
# TAG defaults to the last v* tag, or the one before when HEAD has it. --plan prints what would be played and stops.
# SAGAT_SDK_SCENARIO and SAGAT_SDK_LANGS (comma separated) narrow the run. Needs Docker, the toolchains of the SDKs
# and an absolute CARGO_TARGET_DIR. tests/contract/sdk-conformance/README.md, "The SDKs of the last release".
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${repo_root}"
plan=false
if [[ "${1:-}" == --plan ]]; then
  plan=true
  shift
fi
release="${1:-}"
if [[ -z "${release}" ]]; then
  describe=(git describe --tags --abbrev=0 --match 'v[0-9]*')
  while IFS= read -r tag; do
    if [[ -n "${tag}" ]]; then describe+=(--exclude "${tag}"); fi
  done < <(git tag --points-at HEAD)
  if ! release="$("${describe[@]}" HEAD 2>/dev/null)"; then
    echo "no v* tag is reachable from HEAD (is the history fetched?)" >&2
    exit 2
  fi
fi
if ! release_commit="$(git rev-parse --verify --quiet "refs/tags/${release}^{commit}")"; then
  echo "${release} is not a tag of this repository" >&2
  exit 2
fi
readonly scenarios_path=tests/contract/sdk-conformance/scenarios
scenarios="$(git ls-tree --name-only "${release_commit}:${scenarios_path}" | sed -n 's/\.json$//p' | paste -sd, -)"
languages=()
for language in typescript go python dotnet java rust; do
  if git cat-file -e "${release_commit}:sdks/${language}/conformance/run.sh" 2>/dev/null; then
    languages+=("${language}")
  fi
done
if [[ -z "${scenarios}" || ${#languages[@]} -eq 0 ]]; then
  echo "${release} has no conformance scenarios or no SDK runner" >&2
  exit 2
fi
all_languages="$(IFS=,; echo "${languages[*]}")"
echo "SDKs of ${release} (${release_commit}): ${SAGAT_SDK_LANGS:-${all_languages}}"
echo "scenarios: ${SAGAT_SDK_SCENARIO:-${scenarios}}"
if "${plan}"; then exit 0; fi

if [[ -z "${CARGO_TARGET_DIR:-}" || "${CARGO_TARGET_DIR}" != /* ]]; then
  echo "CARGO_TARGET_DIR must name an absolute target folder" >&2
  exit 2
fi
source_root="$(mktemp -d "${TMPDIR:-/tmp}/sagat-released-sdks.XXXXXX")"
trap 'rm -rf "${source_root}"' EXIT
# The preparation scripts of the SDKs copy the shared protocol and catalogue from the contracts of their release.
paths=(sdks)
for path in specs/001-platform-foundation/contracts contracts; do
  if git cat-file -e "${release_commit}:${path}" 2>/dev/null; then paths+=("${path}"); fi
done
git archive "${release_commit}" "${paths[@]}" | tar -x -C "${source_root}"

cargo build -p sagat-database-runner --bin database-runner --locked
env -u SAGAT_SDK_REUSE -u SAGAT_SDK_BLESS \
  SAGAT_SDK_RELEASE="${release}" \
  SAGAT_SDK_SOURCE_ROOT="${source_root}/sdks" \
  SAGAT_SDK_LANGS="${SAGAT_SDK_LANGS:-${all_languages}}" \
  SAGAT_SDK_SCENARIO="${SAGAT_SDK_SCENARIO:-${scenarios}}" \
  RUST_MIN_STACK="${RUST_MIN_STACK:-16777216}" \
  cargo test -p sagat-tests --test sdk_conformance --locked -- --ignored --nocapture every_sdk_conforms_to_every_scenario
