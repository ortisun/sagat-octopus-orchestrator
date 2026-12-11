---
title: "The specification standard"
type: standard
area: contributing
date: 2026-12-11
summary: "How a feature is specified before it is built: the three documents, who reads and approves each, how their items are numbered, how they are reviewed, and how large each may grow."
---

# The specification standard

This page is the rule for everything under `docs/specs/`. A feature is specified in three
documents, each written for one reader: a specification the owner can read in ten minutes, a
design an engineer can build from, and a plan whose steps can each be checked alone. A reader
finds here what each document holds, how its items are numbered, who approves it, how it is
reviewed, how large it may grow, and what happens to it after the feature is built.

The sentences of all three follow
[the documentation standard](documentation-standard.md#how-to-write).

## The three documents

A feature has a number and a folder, `docs/specs/<number>-<name>/`. The folder holds:

| File | The reader | The question it answers | Budget | Who approves |
|---|---|---|---|---|
| `spec.md` | The owner, and a person who will use the feature | What will the platform do, for whom, and what will it not do? | 1,500 words | The owner |
| `design.md` | The engineer who builds it, and the reviewers | How is it built, and why this way? | 5,000 words | The reviewers of the pull request |
| `plan.md` | The person or agent building it today | What is the next step, and how do I know it is done? | 30 steps | Nobody: it is a working list |
| `contracts/` | Tests and generated code | What exactly crosses the boundary? | None | With the design |

The split exists because the readers differ. The owner decides product and scope, and cannot
do that from a document that also holds table names and lock orders. The engineer needs those
details, and does not need the case for the feature argued again.

The budgets are limits, not targets. A document that passes its budget describes more than one
feature, or says the same thing twice: [split it](#when-a-feature-is-too-large) or cut it.

## The life of a feature

```mermaid
stateDiagram-v2
    [*] --> draft: the specification is written
    draft --> approved: the owner approves spec.md
    approved --> building: the design is merged and the first step starts
    building --> built: the last step is done and the living pages are written
    draft --> withdrawn
    approved --> withdrawn
    built --> [*]
```

The diagram shows the five states. The state is the `status` field of `spec.md`, and it is
the only place the state is written: the roadmap and the indexes read it.

| State | What is true | What may change |
|---|---|---|
| `draft` | The specification is being written or discussed | Everything |
| `approved` | The owner agreed to what the feature does and to its scope | The design and the plan. A change to `spec.md` goes back to the owner |
| `building` | The design was reviewed and merged, and steps are being built | The plan; the design when the build finds it wrong |
| `built` | Every step is done and the pages a user reads describe the feature | Nothing, but the section "What the build changed" |
| `withdrawn` | The feature will not be built | Nothing. The reason is the last line of the history |

Only the owner moves a specification to `approved`. An agent that writes a specification
leaves it in `draft` and asks. The approval is one line of the history table with the day,
and the merge of the pull request that carries it. Nothing else records it: no hash, no
signature block, no separate register.

## The specification: `spec.md`

The specification says what the platform will do, in the words of the person who uses it. It
names no table, no crate, no library and no protocol field. A reader who has never opened the
repository understands all of it.

```markdown
# <The feature, as a user would name it>

<Two to four sentences: what a user can do once this exists, and why it matters now.>

## The problem
## Who it is for
## What it does
## Scenarios
## Requirements
## What it does not do
## Decisions for the owner
## How we will know it works
## History
```

*   **The problem.** What a user cannot do today, or what goes wrong, with one concrete case.
    If the case is a comparison with another product, name the product and its feature.
*   **Who it is for.** The roles that meet the feature: workflow author, worker developer,
    operator, tenant administrator. One sentence each on what changes for them.
*   **What it does.** The behavior, in prose and at most one diagram. A table when the
    feature adds named things (fields, commands, states) that a reader will look up.
*   **Scenarios.** Three to seven concrete stories with real values: who does what, and what
    they see. At least one is a failure: a duplicate, a timeout, a restart, a request across
    the tenant boundary, a quota reached. Scenarios become the first tests, so each states an
    outcome that can be observed.
*   **Requirements.** The rules the scenarios do not already fix, one sentence each, each
    one checkable. "Fast" is not a requirement; "a claim returns within 50 ms at the
    99th percentile on the reference machine, measured by the hot-path budget" is.
*   **What it does not do.** What a reader might expect and will not get, and which feature
    owns it if one does.
*   **Decisions for the owner.** At most five questions that only the owner can settle:
    product, scope, cost, release, a security exception. Each has the options, what each
    costs, and a recommendation. A question an engineer can settle belongs in the design.
*   **How we will know it works.** The measures, each with a number and the way it is
    taken.

The owner's answers are written into the sections they change, and the question is removed.
A specification that is `approved` has no open question.

## The design: `design.md`

The design says how the feature is built, for the engineer who builds it and for the
engineer who must change it a year later. It is written after the specification is approved,
or beside it when the feature cannot be judged without knowing its cost.

```markdown
# Design: <the feature>

<Two to four sentences: the shape of the solution and the one or two choices that define it.>

## What exists today
## The design
## Decisions
## Failure and races
## Compatibility and rollout
## Security and the tenant boundary
## What an operator sees
## How it is tested
## Risks
## What the build changed
## History
```

*   **What exists today.** The code and the behavior the design starts from, with paths. It
    is short: a link to the architecture page that owns the subject replaces a retelling.
*   **The design.** The data, the states and the messages, in the order a request moves
    through them. Each transaction is named with what commits inside it. A state machine is
    drawn. Contracts are files under `contracts/`, and the text links to them and does not
    copy them.
*   **Decisions.** Each choice that had a real alternative: what was chosen, the alternative
    refused, and the reason. A choice that is expensive to reverse, or that binds other
    features, is an [architecture decision record](../adr/README.md), and
    the design links to it.
*   **Failure and races.** What happens on a crash at each commit point, a duplicate
    delivery, a lost broker message, a lease that lapses, and each pair of events that can
    arrive in either order. For each: the outcome, and the test that proves it.
*   **Compatibility and rollout.** What happens to runs in flight, to an older worker or
    SDK, and to an older server during an upgrade. How the change is rolled back, and what a
    rollback cannot undo.
*   **Security and the tenant boundary.** Who may do what, what crosses the boundary, what
    is stored and at what classification, which secrets are read and by which process.
*   **What an operator sees.** Metrics, logs, audit records, alerts and the runbook section
    that will describe them.
*   **How it is tested.** A table: each scenario and requirement of the specification, and
    the test that proves it, by name. A row without a test says why.
*   **Risks.** What could make the design wrong, and what would show it early.
*   **What the build changed.** Written during and after the build: where the code differs
    from the text, and why.

Sections that do not apply say so in one line and stay. A design with no section on failure
is not a shorter design; it is one where nobody looked.

## The plan: `plan.md`

The plan is the list of steps that build the design. It is the one document of the three
that changes every day while the feature is built.

```markdown
# Plan: <the feature>

<One or two sentences: the order of the deliveries and what can be released after each.>

## Delivery 1: <what a user gets>

1.  [x] Add the start deadline to the lease decision.
    Done when `lease_refuses_an_expired_start_deadline` passes. (#312)
2.  [ ] Journal which deadline ended an attempt.
    Done when `journal_names_the_deadline` passes, also as the runtime role.
    After step 1.

## Delivery 2: <what a user gets>
```

*   **A step is one change that can be checked alone.** Its first line starts with a verb
    and says what changes. A step that needs "and" twice is two steps.
*   **"Done when" names the proof**: a test by name, or a command and what it must print. A
    step with no proof is not ready to be built.
*   **A step is ticked by the pull request that builds it**, and the number of that pull
    request is written after it. The output of the tests is in the pull request, not in the
    plan.
*   **A step that turns out wrong is rewritten**, and the design's section "What the build
    changed" says why. A step is not reinterpreted in silence.
*   **Deliveries** group the steps by what a user gets. Each delivery leaves the platform
    releasable.

## How items are numbered

Scenarios, requirements, decisions, questions and steps are numbered from 1 inside their
document and written in words: "Scenario 3", "Requirement 7", "Decision 2", "Step 14". No
letter stands for a word, and no code is built from a letter and a number.

*   Inside the document, the words and the number are enough: "as Requirement 7 says".
*   From another document, add the feature and link to its section:
    `[Requirement 7 of feature 045](../045-activity-timeouts/spec.md#requirements)`.
*   In a commit message: `Refs: feature 045, step 14`.
*   In a test, the name says what is proved (`lease_refuses_an_expired_start_deadline`). A
    test name carries no number of a requirement or a step: the table "How it is tested"
    holds that link, in one place.

While a document is a draft its items are renumbered freely. Once a specification is
approved, a number is not used again: an item that is removed keeps its line with the word
"Withdrawn" and the reason.

## Review

A document is reviewed in its pull request. The reports of reviewers are not committed.

| Document | Reviewed by | What they look for |
|---|---|---|
| `spec.md` | The owner | Is this what I want built, and is the scope right? |
| `design.md` | The `architecture-reviewer` and the `correctness-reviewer`; the `security-reviewer` when the feature crosses a trust boundary | Can it be built as written, does it keep the [principles](../architecture/principles.md), what fails |
| `plan.md` | Nobody before the build | |

Each reviewer reads the document once, without the author's summary. A finding that is right
changes the document. A finding that is declined is listed in the pull request with the
reason, so that the person who merges sees it. The review ends when no finding that would
change what is built is open. There is no count of rounds and no severity letter: a finding
either changes what is built, or it is a note.

## Changing a document after approval

*   **The specification.** A change of behavior or scope is a pull request that edits
    `spec.md` in place, adds a row to its history, and is approved by the owner. The text
    always reads as the current agreement.
*   **The design.** While the feature is being built, the design is corrected in place and
    the correction is noted under "What the build changed". After the feature is built, the
    design is a record: a later feature that changes the same part writes its own design
    and links back.
*   **The plan.** Changed freely by whoever builds.

## When a feature is too large

A plan that passes 30 steps, or a design that passes its budget, describes more than one
feature. Split it by what a user gets: each part has its own folder, its own number and its
own approval, and the first part is useful alone. A specification that lists 100 steps is
not approved in any real sense, because nobody can hold it in mind.

## What these documents never contain

*   **The record of their own review**: who reviewed, in which round, with which tool, at
    which commit. The pull request holds that.
*   **Evidence pasted in place**: test output, command transcripts, hashes. A step names its
    proof; the pull request shows it ran; a measurement is a
    [verification note](../verification/README.md).
*   **A register of everything considered**: research notes, every gap, every question ever
    asked. What matters is written in the section it changes. The rest is deleted.
*   **A sentence written for a checker.** Every sentence is for the reader named in the
    table at the top.
*   **A citation chain.** A sentence links to at most the one source that supports it.

## After the build

A built feature is described to its users by the living pages: the guide page of its area,
the reference pages it adds to, and the runbook section for its failures. Writing them is
the last steps of the plan, not a task for later
([the documentation standard](documentation-standard.md#where-a-change-goes)). The
specification and the design then stay as they are, as the record of what was agreed and
how it was built. A reader who wants to use the feature never needs to open `docs/specs/`.

## History

| Date | What changed |
|---|---|
| 2026-12-11 | First written. It replaces the design-document cycle and its approval record. |
