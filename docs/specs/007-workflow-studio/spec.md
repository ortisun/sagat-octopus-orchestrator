---
title: "Visual Studio, Monaco and runtime graph"
type: specification
area: specs
number: 007
status: built
date: 2026-10-07
summary: "What feature 007 does, visual Studio, Monaco and runtime graph: who it is for, the requirements and how success is measured."
---

# Visual Studio, Monaco and runtime graph

**Feature Branch:** `007-workflow-studio`  
**Created:** 2026-10-07  
**Status:** Delivered: all 58 tasks of [tasks.md](plan.md) are ticked with their evidence  
**Input:** Durable workflow platform, Sagas, SDKs, inline scripts, messaging, webhooks, observability and Studio.

## Vision and value

Offer intuitive authoring and operation of complex processes with a faithful depiction of executions.

**Priority:** M4. **Dependencies:** 001, 002, 003, 004.

## User Scenarios & Testing (mandatory)

### User Story 1 — Create a workflow without programming (P1)

**As** a user of this feature, **I want** to create a workflow without programming, **so that** I can offer intuitive authoring and operation of complex processes with a faithful depiction of executions.

**Why P1:** independent, verifiable value requirement; supports the M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US01-AC01**

- **Given** an author in the Studio; **When** they drag activity/condition/parallel/saga and configure parameters; **Then** the validator displays errors and saves the IR draft.

### User Story 2 — Edit code in a node (P1)

**As** a user of this feature, **I want** to edit code in a node, **so that** I can offer intuitive authoring and operation of complex processes with a faithful depiction of executions.

**Why P1:** independent, verifiable value requirement; supports the M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US02-AC01**

- **Given** a selected Script node; **When** the user edits TS/Python/C# and tests; **Then** Monaco shows the result in a sandbox and the version is only published after validation.

### User Story 3 — Analyze a real execution (P1)

**As** a user of this feature, **I want** to analyze a real execution, **so that** I can offer intuitive authoring and operation of complex processes with a faithful depiction of executions.

**Why P1:** independent, verifiable value requirement; supports the M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US03-AC01**

- **Given** a Run with retries and an untraversed branch; **When** the operator opens the graph; **Then** attempts, duration, states, compensations and timeline reflect the journal.

### User Story 4 — Investigate and act on a failure (P1)

**As** a user of this feature, **I want** to investigate and act on a failure, **so that** I can offer intuitive authoring and operation of complex processes with a faithful depiction of executions.

**Why P1:** independent, verifiable value requirement; supports the M4 delivery.

**Independent test:** demonstrate the acceptance scenario with API/Studio/SDK, proving persisted transitions and events.

**Acceptance scenario US04-AC01**

- **Given** a failed run and an authorized operator; **When** they open the trace, adjust the operational decision and perform a retry; **Then** the action is audited and does not overwrite the history.

## Functional Requirements

- **Requirement 007-001**: The system MUST implement Workflow Canvas with React Flow and typed node registry (Trigger, Step, Condition, Parallel, Join, Timer, Wait, Saga, Webhook, Child).
- **Requirement 007-002**: The system MUST implement Monaco editor, schema-aware input/output editors, autocomplete and lint.
- **Requirement 007-003**: The system MUST compile/verify the graph into Workflow IR with versioned node IDs, with no illegal cycles or broken references.
- **Requirement 007-004**: The system MUST implement Draft/Published versions, diff, and a warning for contract-breaking changes, with no in-place modification of the published version.
- **Requirement 007-005**: The system MUST project the journal into an execution graph with attempts, retries, compensations, trace links, redacted payload.
  A deployment may publish `SAGAT_STUDIO_TRACE_URL` with exactly one `{traceId}` placeholder. The
  Studio shows **Open trace** only for a nonzero 32-hex trace id and a safe absolute template:
  HTTPS, or HTTP on a loopback address, without URL credentials. The link is explicit, opens in a
  separate tab with `noopener noreferrer`, and never causes an automatic tracing-tool request.
  Missing or invalid configuration leaves the trace id and copy action intact without inventing a
  link. The setting is read from runtime `/studio/config.json`, so it does not require a new build.
  The redacted-payload implementation is the authorized, audited structural inspection in
  [Architecture decision 0028](../../adr/ADR-0028-authorized-structural-payload-inspection.md): actual persisted
  input or journal-selected output, with every scalar value and object key hidden, bounded
  structure/type/count/size metadata, and explicit unavailable/external-content states. It requires
  `run:payload:inspect` in addition to run read access. No schema annotation authorizes value
  disclosure. Task 007-048 is implemented and verified; its PostgreSQL/API, application/projector,
  identity, Studio and real-browser evidence is recorded in `tasks.md` and `quickstart.md`.
  Customer classification and raw-value disclosure remain pending under G42/G39.
- **Requirement 007-006**: The system MUST offer SSE/WebSocket incremental updates and polling fallback, avoiding full DAG reload.
- **Requirement 007-007**: The system MUST enforce operational actions via RBAC and confirmation explaining the consequences of retry/compensation.
- **Requirement 007-008**: The system MUST implement a WCAG AA accessibility target and an alternative table/list view.
- **Requirement 007-009**: The Studio MUST follow the visual direction recorded in [`design/README.md`](design/README.md) on all of its screens: the
  tokens (colour, type, radius, spacing) as the only source of values for every theme, the application shell (sidebar with the
  namespace and the navigation, a top bar), the Runs screen as a list beside a detail pane with the graph, and the language of the
  graph's cards and edges. Where the direction and Requirement 007-008 disagree, Requirement 007-008 wins and the deviation is listed, with its
  contrast ratio, in `design/README.md`. The Studio's labels stay in English. It has a light and a dark theme, both derived from
  the same tokens, and **follows the system's colour scheme by default** (Decision 157; `prefers-color-scheme`, with forced colours as before).
- **Requirement 007-010**: An element of the design for which the platform has no data or no feature MUST NOT be drawn with sample values or as a
  link to nothing: it is omitted, or shown unavailable with the reason (queue, worker and trigger kind of a run, counts, workers and
  backlog of the platform, pages of other features, the payload tab). The table of such elements is in `design/README.md`.

Asset recovery acceptance (Task 007-050, Requirement 007-008/009): after a completed Studio build is replaced,
new page requests must reference the current assets without a control-plane restart. HTML is
bounded and never cached; unavailable or unsafe HTML fails closed. A lazy route load failure must
offer an accessible, explicit reload action, explain loss of unsaved edits and the need to sign in
again, and hide exception text and stack traces. No automatic reload loop is allowed.

Graph text acceptance (Task 007-051, Requirement 007-001/005/008/009): following the owner's Temporal/Windmill
UX direction, separate the canvas summary from the selected step's detailed editor/inspection.
Node identity, type and execution status must remain legible, without squeezed line boxes or
ellipsis on valid node IDs. Give badges and connection labels their own space; rounded borders
must not clip glyphs. Longer configuration/expression previews may be explicit summaries; the
complete value stays available in the selected inspector. Keep duration amounts and their units
usable independently. Verify actual text geometry, rich states, 64-character IDs, both layout
directions and narrow viewports, while preserving stable runtime positions and virtualization.

Visual defect acceptance (2026-10-12, Requirement 007-008/009): initial workflow and run graphs must show
readable cards rather than shrinking the entire graph to microscopic text. Explicit fit/zoom and
the alternative list/table remain available. At desktop widths the run graph controls must fit in
the visible canvas; workflow palettes and inspectors must not squeeze the canvas or overflow their
panels. Run identity/actions remain legible, with secondary metadata available through an accessible
disclosure. Verify rendered geometry at 320, 768, 1024, 1280 and 1470px and selected controls in light,
dark and forced-colour modes; presence-only and page-width checks are insufficient.

## Edge Cases

- graph with 50k nodes.
- run started on an unpublished version.
- signal between snapshots.
- worker without OTel trace.
- two simultaneous draft edits.
- circular validation error.
- redacted payload in history.

## Mandatory cross-cutting requirements

- **NFR-007-SEC:** tenant isolation, RBAC, least privilege, secrets never in logs or in the journal.
- **NFR-007-DUR:** after commit, loss of a worker/broker must not lose a transition; use lease/fencing where applicable.
- **NFR-007-OBS:** structured logs, correlated traces, essential metrics and auditability per Run/Step.
- **NFR-007-COMP:** versioned protocol and schemas; do not break in-flight runs.
- **NFR-007-PERF:** 1k-node DAG usable in the reference browser; virtualized lists for 10k+; FPS targets per UX benchmark.

## Success Criteria (measurable)

- **Success criterion 007-001:** E2E create→validate→publish→trigger→fail→compensate→inspect journal/traces.
- **Success criterion 007-002:** 100% of scenarios User story 007-01..US04 pass in a reproducible automated suite.
- **Success criterion 007-003:** no violation of the Constitution's gates and no silent loss of persisted state.
- **Success criterion 007-004:** critical errors expose `code`, `trace_id` and remediation without leaking payload/secrets.
- **Success criterion 007-005:** (Requirement 007-009, Requirement 007-010) no stylesheet of the Studio holds a literal colour outside the token definitions; every text,
  control-border and focus pair of every theme (light, dark, forced colours) meets its WCAG threshold, checked by a test; axe-core finds
  no serious or critical violation on any page in any of the three; the User story 007-01..US04 journeys pass unchanged in what they assert; and
  the Runs screen was compared with `design/runs-prototype.jpg` by a person (a review, reported as one: no tool judges intent).

## Key Entities

Check `docs/architecture/overview.md`, `docs/architecture/execution-semantics.md` and `docs/specs/001-platform-foundation/data-model.md` for the persisted entity; feature abstractions are described in the local `data-model.md`.

## Assumptions

- Workflow IRs and versions are immutable after publication.
- External integrations are at-least-once, subject to idempotency or reconciliation.
- V1 single-region HA; multi-region active-active requirements are out of scope.
  *Note (2026-11-24, constitution 5.0.0):* this feature's scope is unchanged; the platform now admits standby regions per cell with fenced active-passive failover (feature 032), and active-active inside a cell stays out.
- The design is a snapshot of a project its owner may keep editing: the owner's export of 2026-10-10, whose Runs prototype is kept in `design/source/`. It is exact for the dark theme of the Runs screen; `design/README.md` says what it does not cover (Gap 160).

## Out of Scope

- Reimplementing Temporal/Restate; implementing the entire connector market; automatic migration of arbitrary code; exactly-once physical execution of external side effects.
  *Note (2026-11-24, constitution 5.0.0):* this feature's scope is unchanged; the platform no longer excludes Temporal's programming model (workflow as code, design 044) or a curated integration and template hub (features 021, 028, design 047); wire or history compatibility with Temporal or Restate and an open marketplace stay out.
- The pages the design's navigation lists that belong to other features (schedules, workers, task queues, secrets, settings) and a Portuguese interface (an internationalisation feature).

## Open Design Questions

- Define capacity/quota values per tier, after benchmark and security testing.
- Confirm the payload classification/retention scheme per customer and regulator.
  This remains open for value disclosure and retention policy; Architecture decision 0028's `structure-only-v1`
  inspection makes neither decision and reveals no scalar value or object key.
- Adjust SDK ergonomics based on interviews and proof-of-concept.
- The design's owner: the light theme and the screens beyond Runs (editor, scripts, sign-in, states), the logo, where Scripts sits in the navigation, and whether *Send signal* and the per-step *Timeline* bars are part of this feature (Gap 160–Gap 163, Gap 167, Gap 168).

## Traceability

Requirements `FR-007-###` and criteria `SC-007-###` must be mapped to tasks and tests in `tasks.md` before the start of each implementation.

Implementation status (2026-10-11): Requirement 007-009/010 visual changes and technical checks are implemented: 1 033 Vitest tests, 18 executed browser journeys (light/dark/forced colours, 320px reflow and system-font fallback), and both three-round benchmarks passed. Review captures are linked in `design/README.md`; detailed evidence is in `quickstart.md`. The owner approved the proposal on 2026-10-11; Task 007-044 is complete after the real-sandbox CI journey; User story 007-02 was excluded from this local browser run because Docker's sandbox runtime was unavailable. The Studio CI job passed 1 034 unit tests and all 19 browser journeys, including User story 007-02; see `quickstart.md` for the exact job.

Owner review recorded on 2026-10-11: Marcelo explicitly approved the visual proposal ("Aprovo a proposta visual")
after opening the local Studio. This approval covers Runs, the light theme, editor, Scripts and sign-in;
automated CI evidence for this branch is recorded separately.

Namespace creation acceptance (Task 007-052): an authorized user can open **Namespaces** in the main menu, then **New namespace**, choose a tenant workspace and environment, and create a valid unique slug.
The created namespace becomes selected without a reload. Empty workspace lists, validation,
conflicts and API failures are actionable; unauthorized users have no creation action.

Owner correction (Task 007-052): **Namespaces** is a dedicated navigation menu and `/namespaces`
page, listing namespaces and hosting **New namespace**. The sidebar selector remains for
switching context; creation is not a sidebar button. Reuse identity contracts and permissions.

Owner correction (Task 007-058): the menu follows the hierarchy. **Namespaces** is the tenant's own entry; the selector
comes next and, under it, only while a namespace is chosen, its destinations: Workflows, Runs, Operations, Scripts and Integrations.
The Studio does not choose a namespace for the person; a remembered choice the tenant no longer lists is forgotten. A page of a
namespace reached without one says *Choose a namespace*. No wire, permission or execution change.

Integrations acceptance (Task 007-053, owner request): a dedicated **Integrations** menu lists the
current namespace's inbound broker connectors and provides create/edit forms for NATS, Kafka and
SQS. Type-specific connection and authentication fields use the existing connector/secret APIs.
Credentials are write-only, never returned or stored in browser persistence, and never put in broker
URLs or connector settings. Configuration status is not represented as a successful connection test.

Namespace completeness (Task 007-054): namespace selection and the Namespaces page must follow every
cursor. A later-page error or cancellation must not publish a partial list as a successful result.

Send signal acceptance (Task 007-056/G167): [`signal-completion.md`](signal-completion.md) defines
the authorized confirmation, bounded JSON input, retry identity and context-disposal behavior.
It uses the existing durable feature 002 signal API; no execution or audit semantics change.


## Approved workflow-primitives dependency (2026-10-14)

[Architecture decision 0030](../../adr/ADR-0030-structured-instances-and-continuation-chains.md) and
[Architecture decision 0031](../../adr/ADR-0031-declared-operation-result-disclosure.md) accept the feature-014
architecture and separate declared-result disclosure policy.
[Architecture decision 0032](../../adr/ADR-0032-additive-workflow-ir.md) keeps the workflow IR at v1 and
supersedes the earlier separate-revision allocation. The journal-derived graph may project scoped instances/routes/chain links and unknown revisions must degrade safely. This dependency does not authorize full new-node visual authoring or a raw-value viewer; structural payload inspection retains Architecture decision 0028.

This approves the described dependency for implementation, not a runtime guarantee. Canonical
contracts, migration/replay, tenant/fault tests and applicable five-SDK evidence remain the
feature-014 release gates; existing feature behavior stays supported.
## Approved dependent delivery: database connections

Feature [017](../017-database-connections/spec.md) and [Architecture decision 0035](../../adr/ADR-0035-database-connections-and-managed-execution.md) were approved on 2026-10-16. Its [plan](../017-database-connections/design.md) defines the bounded extension to shared contracts, admission/leases, effects, SDKs, Studio, telemetry, secret-provider/security and immutable revisions. Existing transactional, tenant and general payload-inspection guarantees remain binding. Track implementation and new runtime evidence in feature 017; this dependency note does not mark its requirements complete.

## Workflow authoring from SDK documents (2026-12-15)

Follow ordered switch destinations, the default, and approval decisions in reachability
and rename operations. Refuse deletion of a required destination while it is in use.
Preserve unknown data. Offer all five script languages backed by the service and explain
any deployment refusal. Page scripts by name and versions by number, scoped to the
namespace. In a script node the author may open the script editor, create a script or
copy a selected version, test the saved revision and publish. The workflow keeps its
previous artifact until the author explicitly selects a ready version. A workflow may
have no recorded origin for its digest, so require explicit selection of the source
rather than guessing among identical builds. Editing a shared draft requires write
permission, and a build still requires publish permission.

On reopen the [Studio authoring hint](../../architecture/studio-ux.md#workflow-builder)
may restore a script and its ready version from authorized summaries. Older workflows,
inaccessible scripts and changed builds require a choice. The hint grants no access.
