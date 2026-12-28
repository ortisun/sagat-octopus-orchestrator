---
title: "Runbook: the Studio (feature 007)"
type: runbook
area: runbooks
date: 2026-10-10
summary: "For the people who run the platform and for the people who use the Studio."
---

# Runbook: the Studio (feature 007)

For the people who run the platform and for the people who use the Studio. Design: [Architecture decision 0016](../adr/ADR-0016-the-studio-is-a-same-origin-app-over-the-rest-api-that-follows-runs-by-journal-sequence.md);
decisions and gaps: [`docs/specs/007-workflow-studio/research.md`](../specs/007-workflow-studio/research.md); the contract: the operations
marked `x-implemented: '007'` in `contracts/openapi.yaml`.

## 1. What it is

A single-page application (React, TypeScript) that the control plane serves under `/studio/` from a directory of files, on the same origin
as the API. It has three parts: **Workflows** (a canvas and a list to build a workflow without programming, a validator that is the
platform's own, a diff against the active version before publishing), **Runs** (the execution graph, a table, the journal as a timeline,
live; the operator's decisions) and **Scripts** (a code editor, the sandbox test, publishing a version). It keeps no data of its own: it
reads and writes what the API already offers.

### Check which workflow fields the server accepts

Call `GET /v1/version` with an authenticated session. The response lists the serving replica's
workflow capabilities. Every tenant sees the same names. The list grants no permission.
During an upgrade, check the switches on every replica before relying on a name.

| Capability | Field enabled for publication |
|---|---|
| `workflow.collection-operators` | Operator stages on a `forEach` node |
| `workflow.reset-reapply` | `reapplyOnReset` on a declared Update |

If the list is absent, treat both names as unavailable. Ignore unknown names. Keep existing
values when editing an older draft. Validation and publication still check the document on the server.

## 2. Serving it

Build once (`npm ci --ignore-scripts && npm run build` in `frontend/`; the output is `frontend/apps/studio/dist`) and point the control plane at it:

| Variable | Meaning |
|---|---|
| `SAGAT_STUDIO_DIR` | The directory of the build (it must hold `index.html`). Unset: the Studio is not served and `/studio/` is a `404`. The process refuses to start if the directory has no `index.html`. |
| `SAGAT_STUDIO_OIDC_ISSUER`, `SAGAT_STUDIO_OIDC_CLIENT_ID`, `SAGAT_STUDIO_OIDC_SCOPE` | Optional. Sign-in with your identity provider (authorization code with PKCE, a *public* client: it has an id and no secret). The issuer must be an `https` URL (an `http` one only on a loopback address) without credentials; the client id and the issuer must both be set or neither. The default scope is `openid profile`. The redirect URI to register at the provider is `https://<studio host>/studio/auth/callback`. |

Without the OIDC variables the sign-in is a token the user pastes (development and automation). In both cases the token is held in the
page's memory only, ends at its expiry, and is gone when the page is reloaded.

What the server does for the files (`crates/api-http/src/studio.rs`, tested in `crates/api-http/tests/studio.rs`):
a path with no extension that matches no file gets the page (the app's routes); a missing *file* is a `404`; dot segments, backslashes, NUL, hidden
files and links that resolve outside the directory are not served; assets under `assets/` are `immutable`, the page is `no-store`; every answer carries
`Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'
[+ the issuer's origin]; worker-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'`, `nosniff`, `Referrer-Policy: no-referrer`,
`Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Resource-Policy: same-origin`. Behind a reverse proxy: pass these headers through, and do not
buffer `text/event-stream` (the stream sends `X-Accel-Buffering: no`). A Studio on another origin than the API is not supported by the API (it has no CORS);
put both behind one host.

The page is read from the configured directory on each request, including deep links and
`/studio/index.html`. It must be a regular, readable file of at most 64 KiB, not a symlink. A missing,
oversized or unsafe page after startup returns `503`, `Retry-After: 1` and `no-store`; it never falls
back to HTML that references a previous build. Asset transfer quotas still apply independently.

For deployments, build in a separate directory, publish new hashed assets before replacing
`index.html` atomically, and retain previous hashed assets for existing tabs during rollout. Running
Vite directly over the served directory removes old assets and can temporarily leave no page.
Once the build is complete, new page requests see it without restarting the control plane.
If an existing tab cannot load a route, **Reload Studio** loads the current document. It explicitly
warns that unsaved edits will be lost and authentication is required again; there is no automatic
reload. If even a fresh page requests obsolete assets, compare its asset names with the served
directory and verify that the control plane includes Task 007-050 (older binaries retained HTML in
memory until restart). A browser-cache purge cannot correct that old server behavior.

## 3. Using it (short)

The menu starts with **Namespaces**, **Audit log** for people with `audit:read`, and the namespace selector. Workflows, Runs, Operations,
Scripts and Integrations appear under the selector only once a namespace is chosen. On a first visit nothing is chosen (the Studio opens the
namespace list): choose one in the selector or with **Use namespace**. The choice is remembered in the browser as a slug (`studio.namespace`) and
dropped if the tenant does not list it.

Open [Integrations](events.md#studio-configuration) for event sources and database connections.
Studio shows validation messages alongside the controls and uses banners for request errors.
When saving an integration is disabled, choose **Review fields** to focus the first invalid
control. Correct the highlighted values and save again. An unavailable connector service
does not block the database catalog.

Use **Hide sidebar** beside the current location to give the workspace the full window.
**Show sidebar** restores the menu without changing the namespace. On a phone, open
**Navigation** to see the destinations. Press Escape to close the menu and return to its button.
The namespace selector stays visible. The **Theme** control follows the system by default.
Choosing **Light** or **Dark** overrides it for this tab until sign-out or reload.

- **Sign in**: paste a token, or use your organisation's single sign-on. The header shows who you are and your role; what you cannot do is not hidden but explained.
- **Build a workflow** with **Add node** or open **Nodes** to browse the palette.
  Drag a connection or choose a destination in **Inspector**. Hide either panel to give the graph more room. The checks of the
  platform run as you work and are listed with the node each is about; advice the platform does not give is listed apart. The draft is saved by itself; if someone else saved first you are
  shown the difference and nothing is overwritten without it. *Publish…* shows what changes against the active version and which changes can break callers.
- **Watch a run** using **Filters** to narrow the list. Expand **Input and result data** to inspect the available data. On wide screens the filtered Runs list stays beside the detail; selecting another run preserves its filters,
  loaded rows and scroll position. The filters are in the address (`/runs?status=FAILED&workflow=<id>`), so a link carries them;
  *Open a run by id* takes a pasted id. Below 74rem the list is cards, and on narrow screens use the separate Runs list and detail
  routes. Where the page area is 62rem or wider the selected step opens beside the graph, not under it; the *Overview map* toggle
  shows a map of the graph. *Start run…* (Workflows list, Runs page; needs `run:start`) starts a run of a published workflow
  from a JSON input you type; the platform checks it against the workflow's input schema and says what is wrong. The graph shows each step's
  identity, type, state and the way the run took. Select a step for attempts, failure/wait details,
  saga information and child-run links; the *Table* tab has the same data as a list; the *Timeline* is the journal. A banner
  tells how the view is kept current (live, polling, reconnecting). Missing finish times stay unknown rather than counting through now.
- **Act on a failure**: choose the step, *Retry*, *Retry compensation*, *Skip compensation* or *Resolve*; each asks for a reason, says what it will do, and is recorded with your name.
  Skipping or resolving needs the administrator permission `saga:override`.
- **Everything the canvas does, the list view does** (*Canvas | List* toggle), for keyboard and screen-reader use.
- Small graphs open with an overview when space allows. Larger graphs start at reading size.
  On a phone, the view starts at the first card. Pan to follow a branch or choose **Fit workflow**
  or **Fit graph** to see the whole diagram. When the browser supports
  **Enter full screen**, use it beside the zoom controls. Press Escape to return to the editor.
  **Re-layout** clears manual positions and arranges the cards in the selected direction.
  In a simple fork, the first exit leads to the upper branch in a horizontal diagram and to the
  left branch in a vertical diagram. Run graphs place lookup and undo cards below the matching
  step when space permits. An arrow shows an actual connection, even when it points back
  along the compensation path.
- In a run, **Run details** expands tenant/namespace, correlation, trace, deadline and
  parent facts. Small-screen Scripts tables can be focused and scrolled horizontally with the keyboard.
- **A reader** (`definition:read` without `definition:write`) can open every workflow but is not sent to the platform's checks, which answer only people who can change a workflow; the
  validation panel says so. The same reader on a run sees every action, disabled, with the permission it needs.

### Finding a choice and setting a time

Use the search button beside a namespace, workflow or time zone to find a choice in a long list.
Type part of a name, move with the arrow keys and press Enter. If no match appears,
shorten the search or press Escape to keep the current choice.

Under **Schedules**, choose **New schedule**. The time zone sets the clock for the cron
expression. Searching for `São Paulo` finds `America/Sao_Paulo`. The calendar for **Not before**
and **Not at or after** uses the browser's local clock independently of the cron time zone.
Move by day or week with the arrows and by month with Page Up and Page Down. Choose
**Use date and time** to write the instant in UTC. Escape leaves the previous value intact.
You can also enter an instant with an explicit offset, for example `2026-12-01T09:00:00-03:00`.
If a clock change skips a local time, choose a valid time or enter the exact instant.

## 4. Operating it

| Concern | What to look at |
|---|---|
| Open streams | `run_streams_open` (gauge) and `run_streams_refused_total` (counter, a stream was refused because the subject, the tenant or the process is at its cap: 20 per subject, 200 per tenant, and `SAGAT_STREAMS_MAX` in all) and `run_streams_tick_errors_total` (a tick could not read the database: the stream tries again at the next one). A client that is refused polls instead (`GET /runs/{id}/graph/changes`), which costs the platform less than a stream per tab. |
| Cost of a stream | A read of the run's row every half second while the run moves and every two seconds once it has been still for half a minute (each with up to a quarter more), and a read of its whole graph only when it moved, until the run ends, the token expires or 15 minutes pass (Gap 143). Every 30 seconds it asks again whether the subject is still a member who may read. Raising the caps raises database load roughly in proportion. |
| A client that stops reading | The server gives up on any connection whose client takes no byte of a pending write for 30 seconds (`SAGAT_WRITE_STALL_TIMEOUT_SECS`; `http_write_stalls_total` counts them and each is logged at `warn`). That frees the transfer or the stream of a client that has stopped reading **once the response has more to send than the kernel's buffers hold** (a file, a stream that has sent a lot); an event stream that only sends small keep-alive pings to a client that reads nothing is not reclaimed by it, and lasts until its token expires or 15 minutes pass (the per-subject and per-tenant caps bound it). The Studio's files are streamed, at most 64 at a time (a request waits two seconds for a place and is then answered `503` with `Retry-After: 1`) and none for longer than a minute. |
| Streams and connections | An open stream holds its connection. `SAGAT_STREAMS_MAX` (open streams in the whole process; default the lesser of 2 000 and half of `SAGAT_MAX_CONNECTIONS`, and the server refuses to start with more than half) leaves the rest of the connections to the API, the health probe and the Studio's files. `SAGAT_STREAMS_PER_TENANT` (200) and `SAGAT_STREAMS_PER_SUBJECT` (20) bound them further. |
| A stream that "never connects" | A proxy that buffers or times out `text/event-stream`; the Studio falls back to polling after three failures, so it works but is less prompt. |
| Sessions | A token's life is the platform's (at most one hour). When it ends the Studio says so and asks again; nothing is stored to refresh it. |
| Audit | The platform records reads of the audit trail, decisions on runs, publications and draft changes. |

### Investigate a change in the audit log

Open **Audit log** with `audit:read`. The page covers the whole tenant, including
namespaces other than the one selected in the sidebar. Without that permission
the menu hides the page and a direct visit shows **Page not found**.

For a policy change, enter `publication.policy_changed` under **Action**.
You can also enter an action missing from the suggestions. Add an actor, resource
type or identifier to narrow the results. Enter local times or choose them in the calendar. **From** includes the
instant you enter and **Until** excludes it. Choose **Apply filters**. The filters
stay off the Studio address bar. The API receives them as query parameters, so
keep query strings out of proxy logs. Repeated reads with the same caller and
filters within five minutes share an `audit.read` record.

Select the action on a row for the record identifier and trace. The trace link
requires a configured trace service. The record has no namespace field. To open
a scoped resource, choose its namespace in the dialog. Following the link changes
the current namespace. If the resource cannot be found, check the namespace and
your permissions. Connections and namespaces open their lists.

**Download JSON lines** starts at the first page with the applied filters.
Protect the file as personal data. The first of 10,000 records, 250 pages
or 32 MiB limits the download. A message distinguishes a complete download
from a partial one. Use smaller time ranges to retrieve the rest. After a
rate limit response the client waits as directed, up to a minute. The third
refusal, a failed page or leaving the results cancels the download without
saving a partial file.

## 5. Accessibility

WCAG 2.2 AA is the target (Decision 148, Gap 146): every action has a keyboard route, status is never only a colour, dialogs are native, changes are announced, motion respects
`prefers-reduced-motion`, and `forced-colors` is supported. It is checked by automated runs of axe-core over the main pages in the browser journeys and by a keyboard
walkthrough in them; it has **not** been tested by people using a screen reader. Report a barrier as a defect.

The [visual-direction record](../specs/007-workflow-studio/design/README.md) documents accessible deviations from the prototype.
Shared tokens supply light, dark and forced-colour roles, with locally bundled Geist fonts and system fallbacks. The browser
checks now include light, dark and forced colours, plus 320px reflow checks; their latest outcome and any outstanding failures
are recorded in [the quickstart](../specs/007-workflow-studio/quickstart.md#visual-direction-validation--2026-10-11).
All 18 executed final browser journeys passed; US02 remains excluded from the local partial run. The
[ten preserved captures](../specs/007-workflow-studio/design/README.md#owner-review-captures--2026-10-11) support owner review;
automated screenshots do not complete visual acceptance.

## 6. What is not built

Raw input, output or error values (the authorized structure-only inspection hides all values and keys: Architecture decision 0028); *retry run as new* and *mark manual review* (the API refuses them: Gap 145); human approval and
for-each nodes can be drawn but not published (Gap 147); manual positions of cards are kept in the browser only (Gap 148); pushing changes from the engine instead of polling
the database (Gap 143); a screen-reader test by a person (Gap 146).

## 7. Checking it

| What | How |
|---|---|
| Lint, types, unit tests, build, generated API types | in `frontend/`: `npm run lint`, `npm run typecheck`, `npm run typecheck --workspace @sagat/e2e`, `npm test`, `npm run build`, `npm run check:api` |
| The journeys (US01..US04, Success criterion 007-001, accessibility, security, sign-in) | `cargo test -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture`; needs Node, the frontend's dependencies (`npm ci` in `frontend/`), Chromium (`npx playwright install chromium` in `frontend/e2e/`) and Docker. `SAGAT_STUDIO_GREP="US04"` plays one; `SAGAT_STUDIO_REBUILD=0` reuses the build in `frontend/apps/studio/dist`. A failure leaves screenshots and traces in `frontend/e2e/test-results/`. |
| The benchmark | `STUDIO_PERF=1 STUDIO_PERF_OUT=$PWD/frontend/e2e/perf-results/perf.json SAGAT_STUDIO_GREP=PERF cargo test -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture`, then `node frontend/e2e/scripts/perf-report.mjs frontend/e2e/perf-results/perf.json tests/performance/reports/workflow-studio.md`. The floors it asserts are in `frontend/e2e/tests/perf.spec.ts`; the report says what it does not measure. |
| Dependency advisories | `npm audit --audit-level=moderate` in `frontend/` (CI runs it; two low advisories are accepted: Gap 152) |

When Docker's sandbox runtime is unavailable, an explicitly partial development check is possible:

```sh
SAGAT_STUDIO_NO_SANDBOX=1 cargo test -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

The harness prints `PARTIAL STUDIO RUN`, starts no sandbox runner and excludes US02 with Playwright's `--grep-invert`.
The API, engine and browser remain real. PostgreSQL is still required; `SAGAT_TEST_DATABASE_URL` can point to an existing
administrative test connection when Docker cannot start it. The default/CI path still starts real containers and includes US02.
Report partial results as such: they provide no evidence that scripts build or execute in the sandbox.


## Payload structure inspection

An Admin or Operator can explicitly inspect the run input or a selected journal event from the run
detail view. The server authorizes `run:payload:inspect` and commits a bounded access audit before
returning a projection. The view contains JSON types, structure and bounded counts; every field name
and scalar value is removed. Large external content is represented only by verified catalog
metadata, and missing/unsupported content has an explicit unavailable state. There is no raw-value
export or automatic fetch of external object bytes.

The selected journal sequence identifies historical output, not the node's latest attempt. Changing
the run, event or authenticated session clears the prior result and cancels its request. Responses
use `Cache-Control: private, no-store`. Customer payload classification and permission to disclose
actual values remain separate decisions; structure-only inspection does not infer those permissions.

## Trace links and signals

Set `SAGAT_STUDIO_TRACE_URL` on the control plane to a public URL template with exactly one
`{traceId}`, for example `http://127.0.0.1:16686/trace/{traceId}` for local Jaeger. HTTPS is
required outside loopback; embedded credentials are refused. Restart the control plane after
changing its environment. The browser loads this setting from `/studio/config.json`; no Studio
rebuild is needed. Run details retain **Copy trace id** and add **Open trace** when configured.
The link opens only on user action and sends no authorization header or referrer. The trace
backend must enforce its own access policy. A missing trace in that backend is not proof of a
missing journal transition.

**Send signal** is available on unfinished runs with `run:signal`. Enter the exact awaited event
name and a JSON object up to 256 KiB, read the consequences and choose **Confirm signal**. All
matching waiting steps receive the payload; signals are not buffered. A conflict means the run
may no longer be waiting. Repeating an unchanged request after a lost response keeps its
idempotency key. Changing fields creates a new request. Closing the dialog clears the local
payload; closing during a request does not undo a signal already committed by the server.


## Operations menu

Select a namespace and open **Operations** to inspect alerts and worker sessions. Alert filters
follow every result page. Persistent drained identities remain visible even after their last
session expires. Read access requires `ops:read`; drain and resume require `worker:manage`.

A drain applies to every session of that identity in the selected namespace. It prevents new
claims and does not cancel work already leased. Confirm the identity, namespace and reason in the
dialog; the platform audits the decision. Resume enables new claims again. A failed request keeps
its retry identity while the input is unchanged. Changing namespace or authentication context
clears confirmation and ignores late responses. Runbook links require safe HTTP(S) destinations;
repository-relative paths are shown as text to locate in the project documentation.

### Structured workflow editing

The Add node menu, drag and drop, and the palette share the same list for the current graph.
Use **For each**, **While**, or **Repeat until** to name a body. **Return** belongs to a body,
**Continue as new** to the root. Publication notes describe the supported shapes. The server
validates the actual combination. An Iceberg write requires the Iceberg driver in the active namespace.
Without that driver the draft keeps existing writes read-only. An unavailable collection operator
capability leaves existing stages intact. The names of bodies and the ids of steps are separate.

A legacy node remains in place until its author deletes it. Its replacement starts with the
new kind's defaults. Incoming links and the first step move to the replacement. Check its fields
and outgoing links before deleting the old node. Undo reverts the replacement in one action.

### Body navigation and saving

In the inspector, select or create a named body, then open it. The breadcrumb returns to the
workflow. A body referenced by multiple owners asks for confirmation before editing. Renames,
connections and validation highlights stay within the open graph. Undo and redo follow the
whole workflow. Saving, conflict handling and publishing always use the complete document.
Body edits preserve unknown fields, duplicate ids and entries the editor could not read.

### Limits, state and Iceberg writes

Use **Limits and continuation** to lower the instance and depth ceilings and edit the segment
limit and timeout. In **Declared state**, set an initial expression and schema. Add named queries
and updates with argument and result schemas. A server without reset support leaves existing
reapply settings untouched. Only declare a business result that callers may read.

For **Iceberg write**, choose an active lake connection. Enter the namespace as dot-separated
components and the table name separately. Review the write mode and its options. The structured
fields use JSON. Invalid input stays in the draft for validation. The server decides which
tables, operations and record sources the connection permits.

### Checks while editing a body

The active body shows its return count whenever it differs from one, including while a step
is selected. It can still be saved. The server decides whether the workflow can be published.
Each server problem with a matching JSON pointer appears beside the affected field or field
group. The full report keeps the original pointer. Unreadable entries keep their positions
and do not link to a different step that has the same name.

For a collection or loop, remove the default manual trigger from workflow settings
before publishing. The editor warns when a trigger is present and leaves the choice
to the author. Put an activity before the return, link it to the return and finish the
root chain with an end. For example, a body that runs `line.work` in `activity_1`
can return `steps.activity_1.output`.
