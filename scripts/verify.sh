#!/usr/bin/env bash
# Run on this machine what CI will run for this branch, and print one line for each check.
#
# Usage: scripts/verify.sh [--base <revision>] [--all] [--runtime-role] [--no-tests]
#
#   --base <revision>  what the branch is compared with (default: origin/develop)
#   --all              everything a release runs: the lints and the tests of the whole workspace
#   --runtime-role     run the selected suites a second time as the least-privilege role sagat_app
#   --no-tests         formatting, lints and the two checkers only
#
# What it runs is what scripts/select-test-targets.py selects for a pull request into develop: the
# lints and unit tests of the packages the branch changes and of those that depend on them, and the
# integration suites the branch changes. The suites need Docker; without it they fail and say so.
#
# It builds into CARGO_TARGET_DIR when that is set, and otherwise into a folder of its own outside
# the repository, never into ./target. Each check writes its output to a log; a check that fails
# does not stop the others. The exit code is 1 when a check failed, 2 when the script could not run.
set -uo pipefail

base="origin/develop"
all=false
runtime_role=false
tests=true
while [ $# -gt 0 ]; do
  case "$1" in
    --base) base="${2:?--base needs a revision}"; shift 2 ;;
    --all) all=true; shift ;;
    --runtime-role) runtime_role=true; shift ;;
    --no-tests) tests=false; shift ;;
    -h|--help) sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "verify: unknown option $1" >&2; exit 2 ;;
  esac
done

root="$(git rev-parse --show-toplevel 2>/dev/null)" || { echo "verify: not inside a git repository" >&2; exit 2; }
cd "$root" || exit 2

# A workspace build needs tens of gigabytes; a full disk stops every session on the machine.
free_kb="$(df -Pk "$root" | awk 'NR==2 {print $4}')"
if [ "${free_kb:-0}" -lt $((20 * 1024 * 1024)) ]; then
  echo "verify: less than 20 GiB free on this disk ($((free_kb / 1024 / 1024)) GiB): free space first (see the free-disk skill)" >&2
  exit 2
fi

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${SAGAT_TARGET_ROOT:-$HOME/.cache/sagat-targets}/$(basename "$root")}"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-2}"
logs="$CARGO_TARGET_DIR/verify-logs"
mkdir -p "$logs" || exit 2

crates=""; targets=""; scripts_changed=false; full=$all
if [ "$all" = false ]; then
  merge_base="$(git merge-base "$base" HEAD 2>/dev/null)" || { echo "verify: no common commit with $base (run git fetch)" >&2; exit 2; }
  decision="$(env -u GITHUB_OUTPUT python3 scripts/select-test-targets.py --event pull_request --base-ref develop --base "$merge_base")" \
    || { echo "verify: the test selector failed" >&2; exit 2; }
  value() { printf '%s\n' "$decision" | sed -n "s/^$1=//p" | head -1; }
  full="$(value full)"; crates="$(value crates)"; targets="$(value targets)"; scripts_changed="$(value scripts)"
fi
[ "$full" = true ] && crates="ALL"

echo "branch   $(git rev-parse --abbrev-ref HEAD) against $base"
echo "packages ${crates:-none}"
echo "suites   ${targets:-none}"
echo "target   $CARGO_TARGET_DIR"
echo

failed=0
number=0
check() {
  # check <name> <command...>: run it, keep its output in a log, print one line.
  local name="$1"; shift
  number=$((number + 1))
  local log; log="$logs/$(printf '%02d' "$number")-$(printf '%s' "$name" | tr ' /' '--').log"
  local started=$SECONDS
  if "$@" >"$log" 2>&1; then
    printf 'ok      %-34s %4ss\n' "$name" "$((SECONDS - started))"
  else
    failed=$((failed + 1))
    printf 'FAILED  %-34s %4ss  %s\n' "$name" "$((SECONDS - started))" "$log"
    grep -E '^(error|test result: FAILED|failures:|---- .* stdout ----)|panicked at|error: ' "$log" | head -8 | sed 's/^/          /'
  fi
}

package_arguments=()
if [ "$crates" = ALL ]; then
  package_arguments=(--workspace)
else
  for crate in $crates; do package_arguments+=(-p "$crate"); done
fi

if [ -n "$crates" ]; then
  check "formatting" cargo fmt --all -- --check
  check "lints" cargo clippy "${package_arguments[@]}" --all-targets --locked -- -D warnings
fi
check "architecture rules" python3 scripts/check-architecture.py
check "documents" python3 scripts/check-docs.py --strict
if [ "$full" = true ] || [ "$scripts_changed" = true ]; then
  check "tests of the scripts" python3 -m unittest discover -s scripts/tests
fi

selected_suite() {
  [ "$full" = true ] || [[ " $targets " == *" $1 "* ]]
}

prepare_dotnet_image() {
  local kind="$1" image="$2"
  docker image inspect "$image" >/dev/null 2>&1 ||
    docker build -f "runners/dotnet/Dockerfile.$kind" -t "$image" .
}

if [ "$tests" = true ]; then
  # Process tests launch real binaries outside the Rust test harness. Cargo test alone
  # does not place those executables in the target profile directory.
  if selected_suite integration_database_runner || selected_suite e2e_database_connections; then
    check "database runner" cargo build -p sagat-database-runner --bin database-runner --locked
  fi
  if selected_suite integration_schedules_bulk_operations; then
    check "handover processes" cargo build -p sagat-control-plane --bin control-plane \
      -p sagat-execution-engine --bin execution-engine --locked
  fi
  if selected_suite integration_inline_code_sandbox || selected_suite e2e_inline_code_sandbox ||
     selected_suite fault_inline_code_sandbox; then
    check "C# builder" prepare_dotnet_image builder sagat/dotnet-builder:10.0.401
    check "C# runtime" prepare_dotnet_image runtime sagat/dotnet-runtime:10.0.12
  fi
  if [ "$full" = true ]; then
    check "every test" cargo test --workspace --locked --no-fail-fast
  else
    if [ "$crates" = ALL ]; then
      check "unit tests" cargo test --workspace --exclude sagat-tests --locked --no-fail-fast
    elif [ -n "$crates" ]; then
      check "unit tests" cargo test "${package_arguments[@]}" --locked --no-fail-fast
    fi
    if [ -n "$targets" ]; then
      suite_arguments=()
      for target in $targets; do
        # The six-language conformance suite needs every SDK toolchain; CI runs it in its own job.
        [ "$target" = sdk_conformance ] || suite_arguments+=(--test "$target")
      done
      if [ ${#suite_arguments[@]} -gt 0 ]; then
        check "suites" cargo test -p sagat-tests --locked --no-fail-fast "${suite_arguments[@]}"
        if [ "$runtime_role" = true ]; then
          check "suites as sagat_app" env SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test -p sagat-tests --locked --no-fail-fast "${suite_arguments[@]}"
        fi
      fi
    fi
  fi
fi

echo
if [ "$failed" -gt 0 ]; then
  echo "$failed check(s) failed. Logs: $logs"
  exit 1
fi
echo "Every check passed. Logs: $logs"
