---
name: parallel-agents
description: Split work between implementer agents in sibling git worktrees, brief each one so it can work alone, and merge their branches without duplicating work, filling the disk or trusting a report that nobody checked. Use before starting more than one agent on code, and when merging what they built.
when_to_use: "run agents in parallel; split this feature between agents; start an implementer; merge the agents' branches; brief an agent"
---

# Work with agents in parallel

## 1. Before you start one

- **Is somebody already building it?** `git fetch`, `git branch -a | grep <number>`,
  `git worktree list`, `gh pr list --search <number>`. If another session has it, leave it.
- **Is the work independent?** Give each agent a set of packages and test folders that no
  other agent touches. Two agents may add to the same list (an index, the owner decisions);
  you merge those by hand.
- **Does the machine have room?** `df -h`. At most two heavy builds at once, counting yours.
  Below about 20 GiB free, free space first (`/free-disk`).
- **Do not enter a worktree with the harness's own worktree command while agents run**: it
  pins the whole session there and their shell calls are refused. Create worktrees with git.

## 2. Set up the lane

```sh
git worktree add -b feature/<number>-<name>-<part> ../sagat-wt-<name>-<part> origin/develop
```

One worktree, one branch and one build folder for each agent.

## 3. The brief

The agent knows only what the brief says. A good brief has these parts, in this order:

```text
You are building <one sentence>. You know only this brief and the repository.

Where: worktree <absolute path>, branch <name>, cut from <commit>. Work only there.
Read first: AGENTS.md; docs/specs/<feature>/spec.md, design.md, plan.md; <the two or three source files>.
Build: steps <n> to <m> of the plan. Not yours: <what the other agents hold>.
Already decided: <what you ruled out, so it is not explored again>.
How: write each test first and see it fail for the right reason. Run only the tests your change can affect.
Machine: CARGO_TARGET_DIR=<a folder outside the repository, yours alone>; CARGO_PROFILE_DEV_DEBUG=0;
  check df -h before a build; no cargo clean, no docker prune, no kill by pattern.
Git: commit on your branch in Conventional Commits, with no Co-Authored-By trailer. Do not push,
  do not open a pull request, do not tick the plan.
Report, in under 300 words: what changed; for each step the tests and which you saw fail first;
  the commands you ran and their counts; what is NOT done; what you could not run and why.
```

Start the agents that are independent in one message so they run together. If the harness
says too many are running, wait; do not do the agent's work in the main session meanwhile.

## 4. Merge what comes back

A report is a claim until you have checked it.

1.  Read the diff of each branch (`git diff origin/develop...<branch>`), most of all the parts
    the agent said it could not run.
2.  Merge each branch into the integration branch with `--no-ff`; resolve shared lists by
    keeping both sides (`/merge-develop` has the rules).
3.  Run `scripts/verify.sh` on the merged tree. Each agent's tests passed on its own branch,
    which is not this tree.
4.  Tick the steps of the plan from what you saw pass, not from the reports.
5.  Remove the worktrees and build folders of the lanes that merged, and only those.
