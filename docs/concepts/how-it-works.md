---
title: "How the platform works"
type: concept
area: concepts
date: 2026-12-11
summary: "A workflow, a run and a step; who runs the code; what survives a crash; and what the platform does not promise."
---

# How the platform works

Sagat runs a business process that takes minutes or months and must finish even when machines
fail on the way. This page gives the model in the order a newcomer needs it. It names each part
and links to the page that describes it in full.

## A workflow, a run and a step

A **workflow** is the description of a process: its steps and the order between them. It is a
JSON document, written by hand, drawn in the Studio, or built with one of the six SDKs. When it
is published it becomes a **version**, which never changes again.

A **run** is one execution of a version, with its own input. A run pins the version it started
on, so publishing a new version does not change a run that is already going.

A **step** is one piece of work inside a run: an activity, an inline script, a timer, a wait for
an event or a signal, an approval by a person, a child workflow, a loop over a collection.
[The workflow document reference](../reference/workflow-document.md) lists every kind.

## Who runs the code

The platform never runs your code inside its own processes. There are two ways it runs:

- An **activity** is a function in your own program. The program links an SDK and runs as a
  **worker**: it asks the platform for work, does it, and reports the result.
- An **inline script** is code you publish to the platform. It runs in a **sandbox**: a
  container made for that one execution, with no network of its own and only the secrets the
  script declared.

## What survives a crash

Every change of state is a row in PostgreSQL, written in the same transaction as the decision
that caused it: the step that finished, the step that becomes ready next, the timer that was
set, the message that must be sent. This record is the **journal**. PostgreSQL is the only
authority; the message broker (NATS or Redis) only tells workers that there is work, and a lost
message costs a delay, never a step.

A worker holds a step under a **lease** that it renews with heartbeats. If the worker dies, the
lease runs out and another worker takes the step. Each lease has a generation number, so a
worker that comes back late cannot overwrite the result of the one that replaced it.

A run that is waiting, for a timer, an event or a person, holds no worker and no thread. It is
rows in the database until what it waits for arrives.

## When a step cannot be undone by the database

A step that charged a card cannot be rolled back. A **saga** is a part of a workflow whose steps
each name a **compensation**: the activity that asks the provider to undo it. When a later step
fails, the platform runs the compensations of the steps that succeeded, in reverse order. When
the outcome of a step is unknown, it asks the provider before deciding; when a compensation
keeps failing, the run stops for a person to decide. [The saga model](../architecture/sagas.md)
describes each case.

## What the platform does not promise

- **An activity may run more than once.** If a worker finishes the work and dies before
  reporting, the step runs again. Each attempt carries a stable idempotency key; an activity
  with an effect outside the platform must use it.
- **A compensation is a request, not a rollback.** The platform asks the provider to undo. It
  cannot make an effect reversible that the provider cannot reverse.
- **A measured number is a measurement.** The throughput figures in the documents were
  measured on a stated machine with a stated workload. They are not a capacity guarantee.

## Who may see what

Everything belongs to a **tenant**, and inside it to a **workspace** and a **namespace**. Every
row carries its tenant, every request is authorized against it, and no request can name
another tenant's data. [Security and the sandbox](../architecture/security-and-sandbox.md)
describes the boundaries.

## Where to go next

- Run a workflow: [the quickstart](../quickstarts/README.md).
- Learn one part: [the guides](../guides/README.md).
- Operate it: [the runbooks](../runbooks/README.md).
- Understand how it is built: [the architecture overview](../architecture/overview.md) and
  [execution semantics](../architecture/execution-semantics.md).
