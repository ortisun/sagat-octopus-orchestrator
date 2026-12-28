---
title: "Workflow Studio — journeys and screens"
type: concept
area: architecture
date: 2026-10-07
summary: "Author (define), Developer (code/debug), Operator (run/retry/compensate), Approver (human tasks), Security Admin (policies/audit)."
---

# Workflow Studio — journeys and screens

## Personas

Author (define), Developer (code/debug), Operator (run/retry/compensate), Approver (human tasks), Security Admin (policies/audit).

## Navigation

Workspace → Namespace (dev/stage/prod) → Workflows → Versions → Runs → Run Detail → Timeline / DAG / Logs / Traces / Compensation.

## Workflow Builder

- Definition canvas: add node, typed edges (success/failure/timeout/compensate), drag-drop, properties, branch/parallel/join/loop/child/wait.
- The [node inspector](../../frontend/apps/studio/src/features/workflows/ScriptPicker.tsx) opens the [Monaco editor](../../frontend/apps/studio/src/features/scripts/ScriptEditorPage.tsx) for a shared draft or a copy. Test and publication use the saved revision and the isolated runner. Applying a ready build changes the selected node's digest and language. Different scripts can share a digest. Reopen the exact selection only after matching the saved hint with the authorized lists. Otherwise require a choice.
- Store an optional authoring hint under `metadata.labels` at `studio.script.v1/<body>/<node>` (empty body for the root). The value is the decimal version number, a dot and the lowercase SHA-256 hex digest of the UTF-8 JSON array of namespace id, script id, version number, language and artifact digest. It contains no source, names or raw script identifiers. Treat it as untrusted. Compare only with scripts listed in this namespace and check the exact ready version. Never request a source from the hint. Loading another page can resolve an older selection. When Web Crypto is unavailable the author can still pin the digest and select the script manually.
- Write the hint in the same undo step as the pin. Move it on rename and remove it on deletion or manual changes to the digest or language. Preserve unrelated labels. A missing or stale hint has no effect on execution. The runner still uses the immutable artifact digest.
- Script and version lists share cache keys scoped to the namespace and page size. Continue by script name or version number until a short page. A full page without a ready build is inconclusive. Publication refreshes every page size for that script. Changing namespace clears the selection and the editor. A denied read hides previously cached choices for that resource and stops polling. The existing workflow digest stays visible to its author.
- Each opening of a shared draft waits for a fresh, authorized read of the selected script in the selected namespace. A cached revision cannot initialize the editor. The editor rejects a response for a different script or namespace. Closing while this read is pending cancels the request. A background refresh after the editor opens keeps local edits.
- The copy dialog reads the selected version anew each time it opens. It requires a successful authorized response for the exact namespace route, script, version number, digest and language. Closing the dialog releases its source query. A denied or mismatched response cannot create a draft, even if the previous request succeeded. The inspector never chooses another script with the same digest.
- Measure inline editing separately from graph navigation. In three fresh browser contexts with 1,000 cards, time creation through the first visible Monaco source, keyboard input through the rendered edit, and the save acknowledgement. Reload the workflow and verify the saved edit and unchanged node digest. These timings are observations. The existing graph limits still apply to the unchanged navigation scenario.
- Script authors can choose TypeScript, Python, C#, Go or Java. The sandbox needs a runner for that language. A test without a draft revision cannot certify the current draft.
- The switch inspector keeps case order and repeated destinations. Renaming a node updates the switch default and approval routes as well as the cases.
- Original design palette (labels, not a list of executable IR type names; see [current IR acceptance](workflow-ir-and-sdk-modes.md)): Trigger, Activity/Script, Condition, Parallel, Join, ForEach, WaitEvent, Timer, HTTP, Kafka, SQS, ChildWorkflow, SagaBoundary, HumanApproval, End.
- Validate the graph incrementally: orphan nodes, incompatible types, cycles outside an explicit loop, missing timeout, unmapped compensation, irreversible actions, secrets/permissions and fanout limits.
- Version Draft vs Published; publish requires confirmation/diff and contract compatibility. New runs receive the current version according to routing; existing runs are pinned.
- The visual editor operates on canonical declarative IR. Arbitrary code hosted by an SDK may only have a map of steps observed at runtime.

## Run Detail

- Header: run_id, workflow_version, tenant/namespace, status, duration, trigger, correlation_id, initiator, authorized actions.
- Executed graph: nodes colored by status, attempts, duration, edges actually traversed, compensations and omitted branches differentiated; data updated via read-side SSE/WebSocket.
- Timeline based on the journal (source of truth), OTel spans per attempt, filtered logs, masked payload, retries, fences, timeout and DLQ.
- On failures: correlated root cause, `retry step`, `retry run as new`, `pause`, `cancel`, `request compensation`, `resume/manual complete` with justification and audit.
- Current approval requests select eligible subjects/roles, can exclude the initiator and settle on the first authorized committed decision. A single request does not collect a two-person quorum. Versioned-form/SLA and configurable dual-approval UX are design targets requiring explicit scope and acceptance; they are not guarantees of the current approval node. See [approval state machine](../../crates/domain/src/execution/approval.rs).

## Accessibility and UX

WCAG 2.2 AA as a goal, keyboard navigation, contrast, screen reader, labels, alternative list view; virtualization for large DAGs; pagination of history and logs; messages that do not reveal sensitive data.

## Product metrics

Time to first workflow, publish-without-error rate, failures per connector, time to diagnosis, run recovery, top slow steps; instrument without capturing sensitive content.

### Closing the inline script editor

An open script dialog owns the keyboard. A failed save keeps the editor open with its
unsaved text. Discard restores the last acknowledged revision and closes without a
second write. Closing releases the Monaco model and source query. Opening another
node starts from its own authorized draft. No local edit changes a workflow pin.

### Unconfirmed script requests

Before publishing, compare both identifiers and the saved revision on the fresh read.
A failure at this point sends no publication request. For an interrupted test or publication
request, the platform may already have queued the job. Tell the author to check earlier
test runs or versions and refresh that list. Do not automatically resubmit, guess a result
from the latest entry or change the workflow pin. A retry initiated by the author can create
a new job. An explicit refusal such as a revision conflict stays a refusal. Only the response
for the requested script and build number can make a version available for application.
