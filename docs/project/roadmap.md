---
title: "Roadmap"
type: plan
area: project
date: 2026-12-11
summary: "What is released, what release 0.3.0 holds by the owner's decision, the order in which the work is done, and what waits on the owner."
---

# Roadmap

This page says what comes next and in what order. The state of each feature is in
[the index of the features](../specs/README.md), which is generated from the features'
own documents and is the source for it. The reasons for the order are in
[the comparison with Temporal and Windmill](comparison.md).

## What is released

| Version | Date | What it holds |
|---|---|---|
| [0.1.0](../releases/0.1.0.md) | 2026-10-13 | The foundation, the durable engine, sagas, events and triggers, inline scripts, five SDKs, the Studio, observability, security and tenancy, scale, promotion from git, the command line |
| [0.2.0](../releases/0.2.0.md) | 2026-10-26 | PostgreSQL connections and OpenBao, classification of each payload field, bounded increments of the workflow primitives |

What has merged into `develop` since 0.2.0 is in [the unreleased notes](../releases/unreleased.md).

## What release 0.3.0 holds

By Owner decisions 2026-11-24-1 to 2026-11-24-3, release 0.3.0 holds every approved feature:
the workflow primitives, schedules and batch operations, step logs, workflows as code in six
SDKs, worker deployments, visibility and archival, the integration surface, the flow-control
features, and the product surface up to a second region. That decision stands until the owner
changes it.

[The comparison](comparison.md#what-it-takes-to-compete) argues that this scope is too large
for one release and proposes three. The proposal is below; it is not decided.

## The order of the work

The order closes what stops an evaluation first and widens the surface second. A feature is
built only when its specification is approved.

| Order | Deliver | Features | Proposed release |
|---|---|---|---|
| 1 | Finish what is open on `develop`: the workflow primitives, schedules and batch operations on by default, step logs, compensation safety | 014, 018, 041, 037 | 0.3.0 |
| 2 | The activity contract: the three missing timeouts, heartbeat details, completion by token, non-retryable codes, terminate, buffered signals | 045, 054 | 0.3.0 |
| 3 | A published benchmark against Temporal and Windmill on the same hardware, and the hot-path work it shows is needed | 051, 052, 038 | 0.3.0 |
| 4 | Retention, archival and partitioning of the journal; search attributes and a list filter | 020, 049 | 0.3.0 |
| 5 | Workflows as code on the server and in TypeScript, with a replay test; then Python and Go; then the other three SDKs | 044 | 0.4.0 |
| 6 | Worker versioning, named queues, priority, concurrency keys and rate limits | 019, 022 | 0.4.0 |
| 7 | Scripts with packages and warm workers; resources, OAuth and the hub; more triggers | 046, 021, 047, 023 | 0.5.0 |
| 8 | The Studio draws everything the engine runs; approvals inbox and forms | 050, 026 | 0.5.0 |
| 9 | Federated sign-in, API keys and custom roles; a reference topology for availability; rolling upgrades | 013, 029, 048, 053 | 0.5.0 |
| 10 | A documentation site and one migration guide from each competitor | not specified yet | 0.5.0 |
| Later | AI agents and MCP, data pipelines, internal apps, calls between namespaces, encryption on the client, a second region, elastic scaling, the security-event standard, stream operators, nested collections | 025, 024, 027, 030, 031, 032, 036, 040, 042, 039 | after 0.5.0 |

Features 015 (OpenTelemetry and OpenBao), 028 (templates and testing), 033 (Redis Streams),
034 and 035 (Iceberg) and 043 (run input validation) are partly on `develop` already; each is
finished with the item above that it serves.

## What waits on the owner

1.  **The scope of 0.3.0**: keep Owner decision 2026-11-24-1, or adopt the three releases above.
2.  **A truth pass over the states** in [the index of the features](../specs/README.md). They
    were derived mechanically on 2026-12-11 from the ticks and status lines of the old documents:
    13 built, 12 building, 29 approved, 1 draft. A feature whose state is wrong is corrected in
    the front matter of its `spec.md`.
3.  **The open pull requests.** Twenty-eight were open on 2026-12-11, sixteen of them drafts,
    several stacked on each other. Each must merge `develop` after the documents moved; the
    `merge-develop` skill has the steps.
4.  **The delegation of Owner decision 2026-11-24-4**, which lets a named delegate decide in the
    owner's place until 0.3.0 is published. About 95 acceptances were recorded under it. It is
    kept as it is; the owner may end it.

## History

| Date | Change |
|---|---|
| 2026-12-11 | Rewritten around the order of work of the comparison. The earlier table of gates for each feature is in the history of this file. |
