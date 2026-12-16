---
title: "Template: a design"
type: template
area: contributing
date: 2026-12-11
summary: "The headings of design.md, the document an engineer builds a feature from."
---

# Template: a design

Copy the block below to `docs/specs/<number>-<name>/design.md` once the specification is
approved. The rules are in
[the specification standard](../specification-standard.md#the-design-designmd). Keep it under
5,000 words. A section that does not apply stays and says so in one line.

```markdown
---
title: "Design: <the feature>"
type: design
area: specs
number: <number>
date: <the day of the first draft>
summary: "<one sentence: the shape of the solution>"
---

# Design: <the feature>

<Two to four sentences: the shape of the solution and the one or two choices that define it.
Link to [the specification](spec.md).>

## What exists today

<The code and behavior the design starts from, with paths. Link to the architecture page
that owns the subject; do not retell it.>

## The design

<The data, the states and the messages, in the order a request moves through them. Name each
transaction and what commits inside it. Draw the state machine. Link to the files under
`contracts/`.>

## Decisions

**Decision 1: <what was chosen>.** <The alternative refused, and the reason.>

## Failure and races

| Case | Outcome | Proved by |
|---|---|---|
| A crash after <commit point> | | `<test name>` |
| The same report delivered twice | | |
| <Event A> and <event B> in either order | | |

## Compatibility and rollout

<Runs in flight. An older worker or SDK. An older server during an upgrade. How the change is
rolled back, and what a rollback cannot undo.>

## Security and the tenant boundary

<Who may do what. What crosses the boundary. What is stored and at what classification. Which
secrets are read, and by which process.>

## What an operator sees

<Metrics, logs, audit records, alerts, and the runbook section that will describe them.>

## How it is tested

| The specification says | Proved by |
|---|---|
| Scenario 1 | `<test name>` in `<suite>` |
| Requirement 1 | |

## Risks

*   <What could make the design wrong, and what would show it early.>

## What the build changed

Nothing yet.

## History

| Date | What changed |
|---|---|
| <date> | First draft. |
```
