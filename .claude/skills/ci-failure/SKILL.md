---
name: ci-failure
description: Find out why a check of a pull request failed, reproduce it on this machine, fix the cause and push once. Use when a CI check is red, when a monitor reports a failed run, a conflict or a branch that is behind, and when a run seems stuck.
when_to_use: "CI failed; the check is red; why did the run fail; the pull request is failing; rerun the job; the build is stuck"
---

# Fix a failed check

Every push restarts one to two hours of CI. Find the cause, reproduce it here, and push one
fix; do not push to see what happens.

## 1. Is the failure about your commit?

```sh
gh pr checks <number>
gh pr view <number> --json headRefOid,mergeStateStatus
git -C <worktree> rev-parse HEAD
```

If the head of the pull request is not your `HEAD`, the result is of an older push: wait for
the run of the current one. If `mergeStateStatus` is `DIRTY` or `BEHIND`, the problem is the
base, not a test: `/merge-develop`.

## 2. Which step failed

```sh
gh run view <run> --json jobs --jq '.jobs[] | select(.conclusion=="failure") | {name, steps: [.steps[] | select(.conclusion=="failure") | .name]}'
gh run view <run> --log-failed | tail -200        # available once the run has ended
gh api repos/{owner}/{repo}/actions/jobs/<job>/logs | grep -nE 'error|FAILED|panicked|##\[error\]' | head -40
```

The log of a run is not available while the run is in progress; the list of jobs and steps is.
A step that was skipped did not pass: read the conclusion of the step, not the color of the job.

## 3. What kind of failure

| It says | It is | Do |
|---|---|---|
| a test name and an assertion | a defect, or a test that depends on timing | reproduce it (step 4) |
| `error[E...]`, a lint, `Diff in ...` | a build, lint or formatting error that `scripts/verify.sh` would have shown | fix; run the script before pushing |
| a link that leads nowhere, a page not listed | `python3 scripts/check-docs.py --strict` | fix the link or add the page to its index |
| `No space left on device` | the runner's disk | rerun the failed jobs once; if it repeats, the job needs its disk step |
| a download that failed (Maven, npm, a container image) | the network of the runner | `gh run rerun <run> --failed`, once |
| nothing for a long time | a hung build or a suite past its time | read the last lines of the step; cancel and rerun once |

Rerun without a change only for the network and the disk, and only once. A test that passes on
a rerun still failed once: find out why before the pull request merges.

## 4. Reproduce and fix

```sh
cargo test -p sagat-tests --test <target> -- <test name> --exact --nocapture
```

Run it several times if it failed on timing; test a race with a held lock or a barrier, never
with a longer sleep. Write the fix, run `scripts/verify.sh`, and push once with a commit that
names the cause.

If the failure is in code your branch did not touch, check whether `develop` has it too
(`gh run list --branch develop --limit 5`, or run the test on `origin/develop`). If it does,
the fix is its own `bugfix/` branch, not a commit on yours.
