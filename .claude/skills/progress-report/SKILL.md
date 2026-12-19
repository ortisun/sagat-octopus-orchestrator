---
name: progress-report
description: Tell the owner where the work stands in a form they can act on - what is done with its proof, what is running, what is left, and what waits on a decision of theirs, each with a recommendation. Use when the owner asks whether work stopped, how much is left, what they must approve or decide, and at the end of a long task.
when_to_use: "status; where are we; how much is left; did it stop; what do I need to decide; what must I approve; parou; falta muito; o que preciso aprovar"
---

# Report where the work stands

The owner reads this between other things. Lead with what they asked, keep it short, and
state only what you checked in this session.

## 1. Collect

```sh
git -C <worktree> status --short | wc -l ; git -C <worktree> log --oneline origin/develop..HEAD
gh pr list --state open --json number,title,isDraft,mergeStateStatus,headRefName
gh pr checks <number>                               # for each pull request of this work
grep -c '^\s*[0-9]*\.\?\s*\[x\]' docs/specs/<feature>/plan.md ; grep -c '\[ \]' docs/specs/<feature>/plan.md
grep -l '^status: draft' docs/specs/*/spec.md      # specifications that wait for approval
```

Also: the agents and background commands still running, and what each is doing.

## 2. Write it

In the owner's language, in this order, leaving out a part that is empty:

1.  **The answer** to what was asked, in one sentence. "No, it has not stopped: the suite is
    running and has 40 minutes left." "Three steps of twelve are left."
2.  **Done**, with the proof: the test or the command and its counts, the pull request.
3.  **Running**: what, since when, when you will look again.
4.  **Left**: the steps not started, in order.
5.  **Waiting on you**: each decision as a question that can be answered in a word, with the
    options, what each costs, and the one you recommend. Search
    `docs/project/owner-decisions.md` first; do not ask again what was already answered.
6.  **Not done and why**: what was skipped, what could not be verified, what failed.

Never write that something passed, merged or was verified unless you saw it in this session.
"Not run" and "I do not know" are answers.

## 3. When the owner decides

Write the decision in `docs/project/owner-decisions.md`, with its date and their words, in
the pull request it unblocks. Approving a specification is theirs alone: after they say so,
set `status: approved` in its `spec.md` and quote them in the pull request.
