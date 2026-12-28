---
name: free-disk
description: Free disk space on the shared machine without touching what belongs to another session - list build folders and worktrees by size, remove the ones that are merged and yours, and check the disk of the Docker machine. Use when the disk is filling, when a build or a container fails with no space left, and when the owner asks to clean up or to remove merged worktrees.
when_to_use: "free the disk; the disk is full; no space left on device; clean up; remove merged worktrees; limpe o disco; deletar as worktrees"
---

# Free disk space

A build of the whole workspace has reached 268 GB here. The machine is shared with other
sessions, so the rule is: remove only what you created or what is plainly finished, and list
before you delete.

## 1. Look

```sh
df -h /System/Volumes/Data
du -sh "${SAGAT_TARGET_ROOT:-$HOME/.cache/sagat-targets}"/* 2>/dev/null | sort -h | tail -20   # build folders outside the repository
du -sh <each worktree>/target 2>/dev/null                                                         # build folders left inside one
git worktree list
git branch -r --merged origin/develop | grep -v 'develop\|main'                                   # branches already in develop
pgrep -fl 'cargo|rustc'                                                                           # builds running now
```

## 2. Remove, in this order

1.  **Your own build folders**, of work that is finished: `rm -rf <the folder>`. Name the
    folder in full; never a pattern, and never while a build that uses it is running.
2.  **Worktrees whose branch is merged** into `origin/develop` and that have no uncommitted
    change: `git -C <worktree> status --short` must print nothing, then
    `git worktree remove <worktree>` (without `--force`), `git branch -d <branch>`, and its
    build folder.
3.  **Inside a worktree you keep**: `node_modules`, a Python virtual environment, a `target`
    folder inside the repository. They are rebuilt on demand.

Stop and ask before removing: a worktree with uncommitted changes, a branch that is not
merged, a folder you cannot tie to a session of yours, anything outside the folders above.

## 3. The Docker machine

The containers of the test suites run in a virtual machine with its own small disk; a long
suite can fill it while the host still has room.

```sh
docker system df
docker ps -a --filter status=exited --format '{{.ID}} {{.Image}} {{.Names}}'
```

Remove the stopped containers and the volumes that your own test run created, by name or id.
Never run `docker system prune`, `docker volume prune` or `docker builder prune`: the daemon is
shared, and another project's data would go with yours. A hook refuses them.

## 4. Never

- `cargo clean` on a target folder that another session may be using.
- `pkill`, `killall` or any kill by pattern. Kill a hung build by its process id.
- Deleting a directory you did not create.

Report what was freed (`df -h` before and after) and what you left in place and why.
