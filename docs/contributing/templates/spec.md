---
title: "Template: a specification"
type: template
area: contributing
date: 2026-12-11
summary: "The headings of spec.md, the document the owner reads and approves before a feature is built."
---

# Template: a specification

Copy the block below to `docs/specs/<number>-<name>/spec.md`. Take the number from
`python3 scripts/next-feature-id.py`. The rules are in
[the specification standard](../specification-standard.md#the-specification-specmd). Keep it
under 1,500 words and name no table, crate, library or protocol field.

```markdown
---
title: "<The feature, as a user would name it>"
type: specification
area: specs
number: <number>
status: draft
date: <the day of the first draft, as 2026-12-11>
release: <the release it is meant for, or "unplanned">
summary: "<one sentence of at most 200 characters: what a user can do once this exists>"
---

# <The same title>

<Two to four sentences: what a user can do once this exists, and why it matters now.>

## The problem

<What a user cannot do today, or what goes wrong, with one concrete case.>

## Who it is for

<Each role that meets the feature, and what changes for it, one sentence each.>

## What it does

<The behavior in prose. At most one diagram. A table for named things a reader looks up.>

## Scenarios

**Scenario 1: <a short name>.** <Who does what, with real values, and what they see.>

**Scenario 2: <a failure>.** <A duplicate, a timeout, a restart, a request across the tenant
boundary or a quota reached, and what the user sees.>

## Requirements

1.  <One rule the scenarios do not already fix, in one checkable sentence.>

## What it does not do

*   <What a reader might expect and will not get, and the feature that owns it if one does.>

## Decisions for the owner

**Question 1: <the question>.** <The options, what each costs, and the recommendation.>

## How we will know it works

*   <A measure with its number and the way it is taken.>

## History

| Date | What changed |
|---|---|
| <date> | First draft. |
```
