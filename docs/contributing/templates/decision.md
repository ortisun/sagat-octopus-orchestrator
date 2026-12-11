---
title: "Template: an architecture decision record"
type: template
area: contributing
date: 2026-12-11
summary: "The headings of a decision record: the forces, the rule, the alternatives that lost, the consequences and the evidence."
---

# Template: an architecture decision record

Copy the block below to `docs/adr/ADR-<number>-<the-decision-in-a-few-words>.md`. The `/adr`
skill says how to take the number and when a decision deserves a record.

````markdown
---
title: "Architecture decision <number>: <the decision as a sentence>"
type: decision
area: architecture
number: <number>
status: proposed
date: <the day it was written>
---

# Architecture decision <number>: <the decision as a sentence>

Decided by: <the owner | the owner, on a proposal of ... | not yet decided>.
Supersedes: <Architecture decision NNNN, or nothing>.
Enforced by: <the test, script or CI step that fails when the rule is broken, or "review only", and why>.

## Context

The forces: the requirement or the incident, the constraints, what is known and what is not.
Facts and measurements.

## Decision

The rules, each one checkable, with MUST and MUST NOT.

## Options considered

1.  **<the one chosen>.** Why it won.
2.  **<an alternative>.** Why it lost: its cost, its risk, the constraint it breaks.
3.  **<an alternative>.** Why it lost.

## Consequences

What gets better, what gets worse and what becomes harder. The operating cost, the
compatibility with runs in flight, the path to migrate and the way back.

## Evidence

The measurements, failure tests, prototypes or incidents behind the decision, with links to
the specification and the tests.
````
