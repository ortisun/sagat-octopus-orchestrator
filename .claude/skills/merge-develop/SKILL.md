---
name: merge-develop
description: Bring a feature branch up to date with develop by a merge, never a rebase, and resolve the conflicts this repository keeps having - shared lists, numbers taken twice, generated files, lock files and the upgrade tests. Use when a branch is behind develop, when a pull request reports a conflict, and before merging a branch that touches files develop changed.
when_to_use: "the branch is behind; merge develop; resolve the conflicts; the pull request has conflicts; update the branch"
---

# Merge develop into a branch

Merge, never rebase: the branch is pushed and other sessions may have it.

```sh
git -C <worktree> fetch origin
git -C <worktree> merge origin/develop
git -C <worktree> diff --name-only --diff-filter=U      # the files in conflict
```

Resolve each file by its kind:

| The file | Rule |
|---|---|
| A list that both sides added to: `docs/project/owner-decisions.md`, `docs/adr/README.md`, an index, a `research.md` | Keep both sides, in order. Nothing is dropped. |
| A number taken twice: an architecture decision, a feature, a migration timestamp | The branch that merges second takes the next free number: rename its file and every mention. Never renumber what `develop` already has. |
| A generated file: `docs/reference/*.md`, `frontend/apps/studio/src/api/schema.d.ts`, the SDK copies of the contracts, `docs/specs/README.md`, `docs/project/timeline.md` | Take `develop`'s (`git checkout --theirs <file>`), then generate again: the test with its rewrite switch, `npm run api`, the SDK sync script, `python3 scripts/check-docs.py --write`. Read the diff. |
| `Cargo.lock` and the other lock files | Take `develop`'s, then `cargo check --locked`; if it asks for a change, `cargo update -p <the package your branch added>` and nothing wider. The four lock files of the Rust SDK move together. |
| A contract in `contracts/` | Merge by hand; both additions stay. Then run the contract suites and never rewrite the pinned baseline. |
| The tests that upgrade from the last release | They pin the newest migration. Set them to the newest of the merged tree. |
| A file `develop` deleted and the branch changed: a folder `README.md` in the generated format (Interface, Invariants, Side Effects), a review report, a process checker and its tests | Keep the deletion (`git rm <file>`). If the branch added something a reader needs, move it to the page that owns the subject. |
| Code | Read both sides. If you do not know what the other side meant, read its commit and its specification before choosing. |

Then:

```sh
git -C <worktree> diff --check                          # no conflict marker left
grep -rn '^<<<<<<<\|^>>>>>>>' --include='*.rs' --include='*.md' <the files you resolved>
scripts/verify.sh                                       # the merged tree, not the branch before it
git -C <worktree> commit                                # the default merge message
git -C <worktree> push                                  # once
```

A conflict between a migration of the branch and one of `develop` is settled by timestamp: the
branch's migration must sort after every migration of `develop`. Rename the branch's files if
it does not, and never edit a migration that `develop` already has.

## A branch cut before the documents moved

A branch older than the move of `specs/` under `docs/` conflicts on almost every document.
Before merging `develop` into it, run on the branch:

```sh
git -C <worktree> show origin/develop:scripts/migrate-docs.py > <scratch>/migrate-docs.py
(cd <worktree> && python3 <scratch>/migrate-docs.py move && git add -A && git commit -m "refactor(docs): move the documents as develop did")
(cd <worktree> && python3 <scratch>/migrate-docs.py front-matter && python3 <scratch>/migrate-docs.py identifiers \
  && python3 <scratch>/migrate-docs.py unlink && git add -A && git commit -m "docs: front matter and identifiers in words, as develop did")
```

The script is deterministic, so the pages the branch did not change come out as `develop` has
them, and only the pages the branch really changed are left to merge.
