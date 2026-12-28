---
name: independent-review
description: Get a design or a change read by reviewers who did not write it - the architecture, correctness and security reviewers - then prove each finding before fixing it and answer every one in the pull request. Use when a design.md is ready, when a change crosses a trust boundary (tenant, secret, sandbox, authorization) or a transaction boundary (transition, lease, outbox, timer), and before saying such a feature is done.
when_to_use: "review this design; review this change; independent review; security review; is this safe to merge; second opinion on the diff"
---

# Have a change reviewed

An independent reader finds defects the author's own tests missed. In this repository about
half of the commits that followed a review were fixes. The review is worth its cost on a design
and on a change that crosses a trust or transaction boundary; a rename or a page of
documentation does not need it.

## 1. Give the reviewers the change, not your opinion

1.  Commit the work. Reviewers read files; they do not see your conversation.
2.  Write the change to a file they can read:
    `git diff $(git merge-base origin/develop HEAD)..HEAD > <scratch>/change.diff`.
    For a second reading, also write what changed since the first:
    `git diff <commit of the first reading>..HEAD > <scratch>/since-first.diff`.
3.  Start the reviewers in one message so they run together:

    | Reviewer | Reads | Start it when |
    |---|---|---|
    | `architecture-reviewer` | the design against the principles, the decisions and the layering | a design is ready, a decision is proposed, a change crosses packages |
    | `correctness-reviewer` | transactions, idempotency, races, replay, error paths, tests that cannot fail | any change to the engine, a store or a protocol |
    | `security-reviewer` | the tenant boundary, secrets, the sandbox, authorization, injection, database privileges | the change touches a trust boundary |

4.  The brief of each one names: the worktree path (read only under it), the file with the
    change, the specification and the design of the feature, and what the reviewer should not
    spend time on. It does not say what you think the answer is.

## 2. Prove each finding before you act on it

A finding is a claim. For each one:

1.  Write the test that fails if the finding is true. If it fails, the finding is real: fix
    the code and keep the test.
2.  If the test passes, or the scenario cannot happen, say why in one or two sentences with the
    file and line that shows it.
3.  Fix the findings together and push once. Every push restarts CI.

## 3. Answer in the pull request

Post one comment that lists every finding with what was done: fixed (the commit and the test),
or stands (the reason). Reports are not committed to the repository; the pull request is the
record.

- A finding about security is fixed. Only the owner may accept one instead; ask, and quote the
  finding in full.
- A finding that changes what the feature does goes back to the specification, and the owner
  approves the change.

## 4. One more reading, then stop

After the fixes, ask the same reviewers to read only `since-first.diff` and say whether each
of their findings is closed. Two readings are the norm. If the second still finds a defect of
substance, the design has a problem that more readings will not fix: stop and rethink the
part that keeps failing, or ask the owner.

Never start a review of a tree with a hand-made fault applied to it, and wait when the harness
says too many agents are running; do not review in the main session instead.
