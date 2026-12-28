---
title: "Authoring model: IR, SDK, inline scripts and execution graph"
type: concept
area: architecture
date: 2026-10-07
summary: "How Studio, declarative documents, SDK builders and isolated scripts work together, and how procedural workflows will join them."
---

# Authoring model: IR, SDK, inline scripts and execution graph

## Three experiences, a single engine

| Experience | Flow definition | Orchestration logic executor | Executes arbitrary code | Rendering |
|---|---|---|---|---|
| Visual-first | JSON IR via Studio | Rust engine | Yes, in isolated Activity/Script nodes | Complete static graph + execution |
| Declarative code-first | SDK builder produces JSON IR for publication | Rust engine | Yes, BYO worker Activities or Script | Complete static graph + execution |
| Procedural code-first (planned in design 044) | Workflow function with deterministic commands, pinned by the digest of its code | SDK worker, replayed against the engine journal | The workflow function itself (deterministic, replayed, no effects); effects only in activities and steps | Observed dynamic graph, partial blueprint |

Studio and SDK builders produce declarative workflows today. The CLI reads JSON
and YAML documents and converts YAML to JSON before submission. The CLI or REST API
publishes the definition.

Procedural workflows are planned. [Principle IV](principles.md#two-models-of-a-workflow)
defines how a workflow function will run.

- the workflow function runs in an SDK worker, never in a platform process;
- it proposes commands; the server checks each against the version's envelope (activities, secrets, signals, child
  workflows, scripts, approvals), the current authorization and the quotas, and commits the whole completion under a
  lease and a fencing token in one transaction, all or nothing (journal, steps, timers, waits, outbox and the next
  workflow task);
- the worker's memory is a cache that replay rebuilds;
- a replay that diverges from the journal stops with a typed non-determinism error and commits nothing;
- a run pins one version at any moment and changes it only by a verified move (an explicit, authorized request per run,
  applied with the run locked and no workflow task leased, only after the server finds that a replay of its own history
  against the target code matches); version markers in a later version let it branch for older histories.

Design 044 (and its records Architecture decision 0103 to Architecture decision 0109) holds the mechanism. It starts with a determinism study per
language, and the mode ships in an SDK only after that study and the shared replay conformance scenarios pass; an SDK
without it says so in its capabilities. The declarative graph stays a first-class model beside it.

## Hybrid authoring

The [1.0.0 plan](../project/roadmap.md#hybrid-authoring) combines the two workflow models
in one business process. Each published version still defines either a graph or a
function. A graph can already call activities and run isolated scripts. Calling a
procedural workflow from that graph remains planned.

[Design 044](../specs/044-workflow-as-code/design.md#9-children-continue-as-new-and-mixing)
uses a child run to cross between models. A graph can name a procedural child.
A function can request a graph child at a declared version. The child keeps its own
history. The parent records the outcome and applies the declared cancellation policy.

Studio edits the graph. For a procedural run, Studio will display the commands recorded
in its journal as `Code-orchestrated`. The source function stays in its SDK language.
Authors edit an inline script as part of the workflow, but a separate sandbox runs its
published artifact. The graph references that artifact by digest.

## Editing code and graphs

The [planned synchronisation](../project/roadmap.md#code-and-studio-synchronisation)
will let authors edit supported structures in source or in Studio. A compatible
structure has a mapping in both directions that preserves its behaviour.

For example, an order workflow might call a custom risk function and then branch on
the returned score. Studio could expose the threshold as an editable condition while
showing the function as one code block. Changing the threshold must leave the function
source and its connections intact. Editing the threshold in source must update the graph.

The editor must identify which parts it can change. When it cannot preserve a construct,
it must explain the limitation and leave the original source untouched.
A procedural block can refer to source held outside Studio. Displaying the block does
not require running user code in Studio or sending private source to the control plane.

A runtime graph shows the path one execution took. It cannot recover branches that did
not run. [Design 044](../specs/044-workflow-as-code/design.md#non-goals) covers procedural
execution and excludes source conversion. Its observed graph cannot serve as the
editable source for this feature.

## Compilation pipeline

```mermaid
flowchart LR
  VS[React Flow / Form] --> V[IR Validator]
  TS[TS Builder] --> V
  GO[Go Builder] --> V
  PY[Python Builder] --> V
  CS[C# Builder] --> V
  JV[Java Builder] --> V
  RS[Rust Builder] --> V
  V --> X[Canonical JSON normalize + hash]
  X --> R[Immutable Registry]
  R --> E[Durable Engine Reducer]
  E --> G[Runtime Journal Projection]
```

SDK builders can generate the workflow document locally for publication through the CLI or REST API. It must not execute business side effects during compilation. JSON canonicalization defines stable sorting of objects, ordered preservation of arrays and explicit representation of decimals.

## v1 node kinds

| Node | Essential input | Semantics | Error/limit |
|---|---|---|---|
| `activity` | activity ref, input mapping | durable external task | retry, timeout, idempotency |
| `script` | artifact digest | sandbox via worker | build version / quotas |
| `condition` | safe CEL expression | decides edge | expression without side effects |
| `parallel` | branches, join policy | fanout with barrier | concurrency/fairness |
| `forEach` | collection expression, named body, result | executes a bounded collection body | maxItems/maxConcurrency and publication-shape limits |
| `while` / `repeatUntil` | condition, body, initial/carry state | bounded sequential iteration | maxIterations and publication-shape limits |
| `timer` | delay/until | creates temporal subscription | timezone when scheduled |
| `waitEvent` | type/key/timeout | waits on subscription | race with deadline |
| `child` | workflow id+version policy | starts child run | cancel propagation |
| `saga` | start, compensation policy | compensation domain | irreversible actions |
| `approval` | eligible subjects/roles, outcome routes | one authorized committed decision | expiry and initiator-exclusion policy |
| `database` | pinned connection revision, typed operation | dedicated managed PostgreSQL executor | root-only supported graph shape; one attempt, ambiguous writes need review |
| `end` | output mapping | terminal closure | output validation |

**Acceptance layers:** schema recognition is not execution support. The legacy names `foreach`
and `humanApproval` remain in the schema but the converter rejects them as non-executable
placeholders. The structured parser can map more shapes than the production publication path
accepts. Production parsing selects restricted collection/loop/continuation/state paths; the
database node has additional root-only constraints. This table is an overview, not an exhaustive
capability matrix. Consult the [schema](../../contracts/workflow.schema.json),
[parser gates](../../crates/infra-ir/src/lib.rs) and [converter](../../crates/infra-ir/src/convert.rs)
before treating a graph as publishable. Do not enable a placeholder merely because it appears in
the schema.

## TypeScript builder model (design API)

This sketch illustrates composition. See the [TypeScript SDK](../../sdks/typescript/README.md)
for the current API.

```typescript
const flow = workflow('procure-to-pay')
  .trigger.webhook('erp/invoice.created')
  .step('validate', activity('invoice.validate'))
  .saga('settlement', saga => saga
     .step('reserve', activity('limits.reserve'), {
        compensate: activity('limits.release'),
        reconcile: activity('limits.lookup')
     })
     .step('send', activity('payments.submit'), {
        reconcile: activity('payments.getStatus'),
        compensate: activity('payments.requestReturn')
     }))
  .waitForEvent('payment.confirmed', { key: '$.input.paymentId', timeout: '5m' })
  .step('notify', script('customer-notification@sha256:...'));
```

## C# builder (design API)

This sketch illustrates composition. See the [C# SDK](../../sdks/dotnet/README.md)
for the current API.

```csharp
var flow = Workflow.Define("procure-to-pay")
   .Trigger(Trigger.Webhook("erp/invoice.created"))
   .Activity("validate", "invoice.validate")
   .Saga("settlement", saga => saga
       .Activity("reserve", "limits.reserve", compensateWith: "limits.release")
       .Activity("send", "payments.submit", reconcileWith: "payments.getStatus"))
   .WaitForEvent("payment.confirmed", "$.input.paymentId", TimeSpan.FromMinutes(5))
   .Activity("notify", "customer.notify");
```

## Canvas consistency

- Editor and builder generate the same normalized IR form; differences only in layout metadata.
- A script code change generates a new artifact digest; a definition change generates a new version.
- The runtime graph includes dynamically generated steps, retry attempts and compensations even if they are not in the blueprint.
- Reprocessing a node does not edit the historical run: it generates a new attempt in the same Run when legal, or a new Run explicitly.
- If a feature is not expressible in visual IR (for example arbitrary imperative control), the UI displays `Code-orchestrated`, with runtime observation and explicit limitations.

## Compilation and validation

1. Parse schema and resolve typed inputs/outputs.
2. Verify existing `entrypoint`, unique IDs, valid targets, no dangling edges.
3. Validate cycles only inside a declared `forEach`/loop with an iteration limit and stable checkpoint.
4. Verify Saga compensations/reconcile for operations marked `external_effect`.
5. Define capability/secret/egress and validate RBAC of dependencies.
6. Normalize IR, compute digest, sign the version and publish atomically.

## History

| Date | Change |
|---|---|
| 2026-12-25 | Explain two-way editing and the boundary around preserved procedural code. |
| 2026-12-24 | Distinguish current graph authoring from planned composition with procedural workflows. |
