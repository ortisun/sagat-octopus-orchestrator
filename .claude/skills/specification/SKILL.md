---
name: specification
description: Specify a feature before it is built, as three documents under docs/specs/<number>-<name>/ - a specification the owner approves (spec.md), a design an engineer builds from (design.md) and a plan of checkable steps (plan.md). Use when the owner asks for a new feature or a change of behavior, when asked to write, review or amend a spec, a design or a plan, when a feature is too large and must be split, or before starting to build anything that has no approved specification.
when_to_use: "specify this feature; write a spec; write the design; plan the steps; new feature; change the behavior of; split this feature; is this spec ready"
---

# Specify a feature

The rule is `docs/contributing/specification-standard.md`. Read it once per session before
writing any of the three documents; the sentences follow
`docs/contributing/documentation-standard.md`, section "How to write". The templates are in
`docs/contributing/templates/` (`spec.md`, `design.md`, `plan.md`).

Three documents, three readers. Do not merge them and do not let one grow past its budget:
`spec.md` 1,500 words for the owner, `design.md` 5,000 words for the engineer, `plan.md`
30 steps for the builder.

## 1. Before writing

1.  **Find out whether it exists.** `ls docs/specs | grep -i <word>`,
    `git branch -a | grep -i <word>`, `git worktree list`, `gh pr list --search <word>`.
    Another session may hold the feature; a second specification of one feature is waste.
2.  **Read what the feature touches**: the guide of its area, the architecture page
    that owns the subject, and the code those pages name. Read
    `docs/project/comparison.md` when the feature answers something Temporal or Windmill
    does.
3.  **Take a number and a branch**: `python3 scripts/next-feature-id.py`, then
    `feature/<number>-<name>` cut from `develop`.

## 2. The specification

1.  **Ask the owner only what changes the document.** At most five questions, together,
    each with the options, what each costs and your recommendation. Do not ask what the
    code, the principles or an earlier decision already settle.
2.  **Write `spec.md` from the template.** Write the scenarios first, with real values: if
    you cannot write three, you do not understand the feature yet. At least one scenario is
    a failure.
3.  **Read it as the owner would**, and fix what fails:
    *   Does the opening paragraph alone say what a user gets?
    *   Is there a table name, a crate, a library, a protocol field? Move it to the design.
    *   Is each requirement one sentence that a test could prove wrong?
    *   Does "What it does not do" name what a reader would otherwise assume?
    *   Is it under 1,500 words? Count: `wc -w docs/specs/<number>-<name>/spec.md`.
4.  **Open a pull request with `spec.md` alone and stop.** Its status is `draft`. Say what
    you need from the owner: the answers to the questions, and approval.
5.  **When the owner approves**, write each answer into the section it changes, delete the
    question, set `status: approved`, and add the row "Approved by the owner." with the day
    to the history. Only the owner approves; never set it on your own judgment.

## 3. The design

1.  **Write `design.md` from the template**, in this order: the state machine and the
    transactions, then "Failure and races", then the rest. A design whose failure table is
    written last is usually wrong.
2.  **Put contracts in files** under `contracts/` (OpenAPI, Protobuf, AsyncAPI, JSON
    Schema) and link to them. Do not copy a schema into prose.
3.  **A choice that is expensive to reverse** is a decision record: use `/adr`.
4.  **Fill "How it is tested"**: one row for every scenario and requirement of the
    specification. A row without a test says why.
5.  **Get an independent read.** Start `architecture-reviewer` and `correctness-reviewer`
    with the path of the design and of the specification, and nothing else: not your
    summary, not your opinion. Add `security-reviewer` when the feature crosses a trust
    boundary (a tenant, a secret, the sandbox, a new credential, a new network path).
6.  **Act on each finding once.** If it is right, change the document. If you decline it,
    write it and the reason in the pull request. Reports are not committed. Stop when no
    open finding would change what is built.

## 4. The plan

1.  **Write `plan.md` from the template.** Group the steps into deliveries by what a user
    gets; each delivery leaves the platform releasable.
2.  **Every step has "Done when"** naming a test or a command and its output. Write the
    step so that a person with only the design and this step can build it.
3.  **Count the steps.** More than 30: split the feature (section 6).

## 5. While building

*   One step, one pull request where possible: the failing test first, then the code, then
    the pages. Tick the step in that pull request and write its number after the step.
*   When the build shows the design is wrong, correct the design in place and add a line to
    "What the build changed". When a step is wrong, rewrite the step.
*   When the build shows the specification is wrong, stop and ask the owner. Edit `spec.md`
    in place, add a history row, and continue after the owner agrees.
*   The last steps write the living pages (use `/documentation`), set `status: built` and
    fill "What the build changed".

## 6. Splitting a feature that is too large

Split by what a user gets, not by layer. Each part gets its own number, folder and
approval, and the first part is useful alone. Move the scenarios to the part that delivers
them. A requirement that no part delivers is cut or becomes its own feature.

## What never goes into these documents

*   Who reviewed, in which round, with which tool, at which commit.
*   Test output, transcripts, hashes. A step names its proof; the pull request shows it ran.
*   Registers of research, gaps and questions. Write what matters in the section it changes
    and delete the rest.
*   Identifiers built from a letter and a number. Write "Requirement 7", "Step 14",
    "Decision 2"; from another document, "Requirement 7 of feature 045" with a link; in a
    commit, `Refs: feature 045, step 14`.
*   A sentence written to satisfy a checker or to pre-empt a reviewer.
