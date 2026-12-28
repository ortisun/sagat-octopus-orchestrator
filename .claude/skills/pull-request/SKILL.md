---
name: pull-request
description: Open a pull request into develop the Gitflow way, follow its checks, and merge it or a stack of them with a merge commit, one at a time, checking the merged tree afterwards. Use when the owner says to commit, push, open, merge or close pull requests, and when a stack of dependent branches must land in order.
when_to_use: "open a pull request; commit and push; merge the pull requests; close the PRs; land this stack; mergear; abrir pr; fechar as prs"
---

# Open and merge a pull request

Gitflow: work reaches `develop` only through a pull request merged with a merge commit. Nobody
commits, merges or pushes directly to `develop` or `main`, rebases a pushed branch or
force-pushes. A hotfix is cut from `main` and merged into both.

## 1. Before pushing

1.  `/verify` on the branch. CI repeats part of it and takes one to two hours; a failure found
    here costs minutes.
2.  One commit for each coherent change, in Conventional Commits, with a `Refs:` footer
    (`Refs: feature 045, step 14`) and no `Co-Authored-By` trailer.
3.  `git fetch && git log --oneline HEAD..origin/develop | wc -l`. If the branch is behind and
    touches the same files, merge `develop` first (`/merge-develop`).

## 2. Open it

```sh
git -C <worktree> push -u origin <branch>      # once: every push restarts CI
gh pr create --base develop --title "<type(scope): subject>" --body-file <file>
```

The body follows `.github/pull_request_template.md`: what changed and why, the feature and the
steps it builds, how it was verified (the commands and their counts), what was not run and why.
A pull request that needs something from the owner says so in its first line.

## 3. Follow the checks

`gh pr checks <number>` shows them. Do not wait in the foreground and do not poll in a loop:
start `gh pr checks <number> --watch` in the background, or come back when notified. When a
check is red, `/ci-failure`.

## 4. Merge

Merge only what the owner asked to merge, or what a standing instruction covers. Then:

```sh
gh pr view <number> --json mergeStateStatus,reviewDecision,statusCheckRollup
gh pr merge <number> --merge            # a merge commit; never --squash, never --rebase
```

**A stack lands one at a time, from the bottom.** After each merge:
`gh pr edit <next> --base develop`, wait for its checks on the new base, then merge it. Two
pull requests that add rows to the same file (the owner decisions, a decisions index) conflict
if they land together.

**Check the merged tree.** A merge into `develop` starts no CI. After the last merge of a
stack: `git fetch`, a worktree on `origin/develop`, and `scripts/verify.sh` there. Report the
result; if it fails, the fix is a `bugfix/` branch and a new pull request.

## 5. Afterwards

Delete the merged branch (`git push origin --delete <branch>`, `git branch -d <branch>`),
remove its worktree and its build folder (`/free-disk`), and tell the owner what merged, what
is still open and what waits on them.

These stay with the owner: merging into `main`, tagging and publishing a release, and merging
a pull request that changes `docs/architecture/principles.md`.
