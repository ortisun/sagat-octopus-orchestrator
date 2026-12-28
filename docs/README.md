---
title: "Documentation"
type: index
area: docs
date: 2026-12-11
summary: "The home of the documents: what the platform is, and which folder answers which question."
---

# Documentation

Sagat Octopus Orchestrator is a self-hosted platform for durable workflows, sagas and
event-driven automation. A workflow is built in the Studio or with an SDK in TypeScript, Go,
Python, C#, Java or Rust. Your own workers run the activities; inline scripts run in isolated
containers. PostgreSQL is the only authority; a message broker carries hints that wake the
workers, and losing a hint loses nothing.

```mermaid
flowchart LR
  authors["Studio, CLI and SDKs"] --> control["Control plane:<br/>sign-in, registry, REST and gRPC APIs"]
  triggers["Webhooks, Kafka, SQS,<br/>NATS, cron"] --> gateway["Event gateway and inbox"]
  control --> db[("PostgreSQL:<br/>definitions, journal,<br/>state, outbox")]
  gateway --> db
  db <--> engine["Execution engine:<br/>planner, scheduler, sagas"]
  engine --> outbox["Outbox publisher"]
  outbox --> hint[("NATS or Redis:<br/>hints only")]
  hint --> workers["Your workers<br/>and the script sandbox"]
  workers --> control
```

The diagram is logical. Authors and triggers reach the control plane and the event gateway,
which write to PostgreSQL. The execution engine reads and writes the same database and
publishes hints through the outbox. Workers claim and report work through the worker API, never
by writing to the database.

## The platform as it is now

Read these in order the first time.

| Folder | The question it answers |
|---|---|
| [concepts/](concepts/README.md) | What is this platform, and how does it behave? |
| [quickstarts/](quickstarts/README.md) | Can I run a workflow once, from nothing? |
| [guides/](guides/README.md) | How does this part work, and how do I use it? |
| [reference/](reference/README.md) | What exactly is this operation, command, field, error or word? |
| [runbooks/](runbooks/README.md) | How do I install it, upgrade it, watch it and repair it? |
| [releases/](releases/README.md) | What changed in this version? |
| [architecture/](architecture/README.md) | How is it built, and why this way? |

## The record of the project

| Folder | The question it answers |
|---|---|
| [project/](project/README.md) | Where does the project stand against its goals and its competitors? |
| [specs/](specs/README.md) | What was agreed for each feature, how was it to be built, and what state is it in? |
| [adr/](adr/README.md) | What was decided, and is it still in force? |
| [verification/](verification/README.md) | Was this measured, and what came out? |

## Changing the platform

| Folder | The question it answers |
|---|---|
| [contributing/](contributing/README.md) | How do I specify, write, test and review a change? |

## Where do I find

| You are | Start at |
|---|---|
| New to the platform | [how the platform works](concepts/how-it-works.md), then [the quickstart](quickstarts/README.md) |
| A workflow author | [the guides](guides/README.md) and [the workflow document reference](reference/workflow-document.md) |
| An SDK user | [the SDK contract](architecture/sdk-contract.md) and [SDK compatibility](reference/sdk-compatibility.md) |
| An operator | [the runbooks](runbooks/README.md) and [the command-line reference](reference/cli.md) |
| A contributor | [`AGENTS.md`](../AGENTS.md), [the principles](architecture/principles.md) and [contributing](contributing/README.md) |
| The owner | [the comparison](project/comparison.md), [the roadmap](project/roadmap.md), [the features](specs/README.md) and [the owner decisions](project/owner-decisions.md) |

## Which document wins

[The principles](architecture/principles.md) outrank every other page. Below them, an accepted
[architecture decision](adr/README.md) outranks a feature's design, and the design outranks its
plan. A living page describes the platform as it is; when it disagrees with the code, the one
that is wrong is fixed.

How these folders are organized and how a page is written is in
[the documentation standard](contributing/documentation-standard.md).
