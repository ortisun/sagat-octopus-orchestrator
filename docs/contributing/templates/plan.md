---
title: "Template: a plan"
type: template
area: contributing
date: 2026-12-11
summary: "The shape of plan.md, the list of steps that build a design, each with the proof that it is done."
---

# Template: a plan

Copy the block below to `docs/specs/<number>-<name>/plan.md` when the design is ready for
review. The rules are in
[the specification standard](../specification-standard.md#the-plan-planmd). A plan that
passes 30 steps is two features.

```markdown
---
title: "Plan: <the feature>"
type: plan
area: specs
number: <number>
date: <the day of the first draft>
summary: "<one sentence: the deliveries, in order>"
---

# Plan: <the feature>

<One or two sentences: the order of the deliveries and what can be released after each.>

## Delivery 1: <what a user gets>

1.  [ ] <A verb, then the one change.>
    Done when `<test name>` passes.
2.  [ ] <A verb, then the one change.>
    Done when `<command>` prints `<what>`.
    After step 1.

## Delivery 2: <what a user gets>

3.  [ ] <The steps are numbered through the whole plan, not from 1 in each delivery.>
    Done when <the proof>.

## The last steps of every plan

<n>.  [ ] Write the guide page, the reference entries and the runbook section.
    Done when `python3 scripts/check-docs.py` reports nothing for the pages changed.
<n>.  [ ] Set `status: built` in `spec.md` and fill "What the build changed" in `design.md`.
```
