---
title: "Feature 027 — Baseline, sources, decisions, gaps and owner questions"
type: record
area: specs
date: 2026-10-27
---

# Feature 027 — Baseline, sources, decisions, gaps and owner questions

Baseline investigation: 2026-10-26, on the worktree `sagat-octopus-parity-specs` (branch
`feature/018-032-parity-specs`, cut from `origin/develop` at `70f09435`, release 0.2.0). Nothing in
this feature is implemented. Every repository path below was opened or listed during the
investigation; behaviour is described as it exists at that revision.

## Repository evidence

- **Scope statement.** `docs/architecture/overview.md` ("Explicit scope left for later releases")
  lists a "Generic low-code style application designer". The constitution's Delivery Constraints do
  not exclude an app builder, but the overview does. This feature proposes a *bounded* builder and
  asks the owner to accept it (Owner question 1360); the overview text is the coordinator's to change.
- **Studio serving and CSP.** `crates/api-http/src/studio.rs` serves the Studio under `/studio/`,
  same origin as the API (Architecture decision 0016), with `default-src 'none'`, `script-src 'self'`,
  `style-src 'self' 'unsafe-inline'`, `connect-src 'self' <issuer>`, `frame-ancestors 'none'` and no
  `frame-src`: the Studio can neither be framed nor frame anything today. The token is in memory only.
- **Declared operations.** `POST /runs/{runId}/queries/{operationName}` and
  `POST /runs/{runId}/updates/{operationName}` (and the chain-addressed variants) are implemented
  (`x-implemented: '014'` in `contracts/openapi.yaml`;
  `crates/api-http/src/routes/declared_operations.rs`; use cases in
  `crates/application/src/declared_operations.rs`). The IR declares them under `state.queries` /
  `state.updates` with `disclosure: declared-business-result-v1`
  (`contracts/workflow.schema.json`, `$defs/query`, `$defs/update`).
  `DeclaredUpdateRequest.updateKey` is the caller's idempotency key (1–128 printable ASCII).
- **Starting and listing runs.** `startRun` (`POST /runs`, `Idempotency-Key`, `StartRunRequest`
  with `workflowId`, optional `versionId`) and `listRuns` (filters `workflowId`, `status`, `origin`)
  exist; `crates/application/src/runs.rs` holds `RunService::start`.
- **Classified disclosure.** `POST /runs/{runId}/payload-disclosures` (`x-implemented: '016'`,
  `crates/api-http/src/routes/payload_disclosure.rs`) discloses input/result/journal values under the
  pinned `x-sagat-classification` carrier, with `reveal: [pii]` and a namespace reveal grant for
  `pii` (Architecture decision 0033, Requirement 016-006..009). Query results are **not** classification carriers
  (Requirement 016-002): Architecture decision 0031 governs them.
- **Permissions and roles.** `crates/domain/src/identity.rs` has 48 permissions and seven built-in
  roles (`admin`, `developer`, `operator`, `viewer`, `worker`, `runner`, `database-runner`).
  `viewer` holds `run:read` but neither `run:query`, `run:update` nor `run:start`; `operator` and
  `developer` hold all three. No app permission exists.
- **Publication machinery.** Architecture decision 0018 / feature 011: drafts with CAS, immutable versions with a
  digest, append-only `workflow_activations`, publication policy per namespace (0–3 approvals) with
  `publication_requests`/`publication_decisions`, promotion of the same document, the `sagat` CLI as a
  client of the public API (`apps/cli/src/manifest.rs`), and
  `docs/specs/011-gitops-versioning/contracts/manifest.schema.json` (root `additionalProperties: false`,
  only `workflows`).
- **Audit and quotas.** `audit_records` (migration `20261008000000_identity`) is append-only
  (`actor`, `action`, `resource_type`, `resource_id`, `reason`, `trace_id`; names in
  `crates/domain/src/audit.rs` such as `run.queried`). `crates/domain/src/quota.rs` holds count and
  byte/rate resources (Architecture decision 0027); `crates/infra-postgres/storage-classification.json` covers every
  variable-size column.
- **Frontend and tests.** `frontend/apps/studio` (React 19, Vite 7) is the only app of the workspace;
  tokens live in `src/styles/base.css` (checked by `tokens.test.ts`); journeys in `frontend/e2e/tests/`;
  `frontend/AGENTS.md` forbids rendering withheld values or putting tokens in the DOM, logs or URLs.
  Test targets are `<kind>_<feature>` without numbers (`tests/AGENTS.md`); the cross-tenant battery is
  `tests/contract/security-multitenancy/rest/battery.rs`.

## External semantics consulted (2026-10-26)

- Windmill low-code apps ([app editor](https://www.windmill.dev/docs/apps/app_editor)): drag-and-drop
  components, "runnables" (scripts/flows) run on click, on refresh or on input change; frontend
  scripts manipulate client state; the editor is now marked legacy in favour of full-code apps.
- Windmill app policy ([`Policy` type, JSR](https://jsr.io/@windmill/windmill/doc/~/Policy);
  [changelog](https://windmill.dev/changelog/user-resources-in-apps)): an app has an
  `execution_mode` of `viewer`, `publisher`, `guest` or `anonymous`; creation defaults to
  `publisher`, so runnables execute "on behalf of publishers"; a policy enumerates the triggerable
  runnables; sandbox isolation from the viewer's session is an opt-in alpha. We take the enumerated
  policy idea and reject the publisher default (Decision 1361).
- Temporal has no app builder; its Web UI is an operator console. Nothing to align beyond
  feature 014's Query/Update semantics.
- Browser isolation: [CSP `sandbox`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/sandbox)
  without `allow-same-origin` gives an opaque (`null`) origin with no storage or cookies;
  [`frame-ancestors`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/frame-ancestors)
  is honoured only as an HTTP header and does not fall back to `default-src`.
- WebRTC is outside `connect-src`; the CSP `webrtc` directive is in the CSP3 draft but was found
  unshipped in browsers ([W3C issue 92](https://github.com/w3c/webappsec-csp/issues/92),
  [WebKit 255651](https://bugs.webkit.org/show_bug.cgi?id=255651); summarized from a web search, not
  re-tested here). A sandboxed frame can also navigate itself. Both ground Gap 1361.

## Decisions

- **Decision 1360 — Bounded builder.** Closed built-in component kinds (`text`, `table`, `form`, `chart`,
  `button`, `tabs`) plus `custom`; no app-defined backend code, no frontend expressions, no author
  HTML/CSS/JavaScript outside a sandboxed custom component. Data transformations belong in the
  workflow's declared Query/Update expressions.
- **Decision 1361 — Viewer identity only.** Every binding executes as the viewer. Effective authority =
  viewer's current permissions ∩ the app's declared bindings ∩ the app audience. An app never
  amplifies authority; no publisher/delegated mode in this feature (Owner question 1361).
- **Decision 1362 — App sessions are opaque, server-side.** 256-bit random tokens, SHA-256 hash stored in
  PostgreSQL, revocable at once, pinned to one app version; no new signing key. A JWT verifier
  rejects them naturally; runtime routes accept nothing else.
- **Decision 1363 — Server dispatch.** The runtime calls one invocation route per declared binding with
  argument values; the server resolves the binding from the pinned version and calls the existing use
  case in-process. The runtime does not call the general public API.
- **Decision 1364 — Closed binding kinds.** `query`, `update`, `start`, `listRuns`, `runResult`. `operation`
  (021/022 resource operations) is reserved in the schema and refused until a standalone-step API
  exists (Gap 1363).
- **Decision 1365 — Action keys (revised after review, arch S2).** The runtime draws a UUID per user action
  and reuses it on retry; the server derives the underlying key
  `app:<app-id, 32 hex>:<binding-id>:<action-key, 32 hex>`. Binding ids are limited to 48 characters
  without `:`, so the key is at most 118 characters (inside `updateKey`'s 128 and `Idempotency-Key`'s
  160). The prefix `app:` is **reserved**: `startRun`, the declared Update routes and every other route
  taking a caller-chosen key refuse a key starting with `app:` (`422`, `RESERVED_KEY_PREFIX`), so an
  ordinary client can never collide with or replay an app action, and two bindings never share a key.
- **Decision 1366 — Closed reference and predicate language.** Dotted references into component state,
  binding results, declared URL parameters and the session context; predicates `eq`, `neq`, `in`,
  `notEmpty`, `and`, `or`, `not` (depth ≤ 4). Predicates control presentation only, never access.
- **Decision 1367 — Lifecycle mirrors Architecture decision 0018.** Draft CAS, immutable digest versions, append-only
  activations, approvals counted against the namespace's existing publication policy, through
  separate `app_publication_requests` tables rather than altering 011's workflow-keyed tables.
- **Decision 1368 — Sessions pin a version.** Activation may revoke open sessions of other versions in its
  transaction (`revokeSessions`).
- **Decision 1369 — Separate apps origin for embedding.** Embedding exists only when the operator configures
  `SAGAT_APPS_ORIGIN`, a host distinct from the Studio's. The Studio keeps `frame-ancestors 'none'`.
  The apps host serves only the runtime page, its sign-in callback, session creation and runtime
  routes; never component frames (Decision 1397). Feature 026's public form pages may share this host under
  their own paths, never the Studio origin.
- **Decision 1370 — Embed origins narrow.** Effective = app list ∩ namespace policy ∩ deployment allowlist
  (`SAGAT_APPS_EMBED_ALLOWLIST`); exact `https` origins, no wildcard, no path.
- **Decision 1371 — Embedded sign-in (revised after review, sec S8).** A user-initiated top-level popup runs
  the authorization-code flow with PKCE against the configured issuer. The callback page sends only
  the **authorization code** and `state` to its opener with `postMessage` targeted at the exact apps
  origin; the runtime accepts it only if `event.origin` is the apps origin, `event.source` is the popup
  it opened and `state` matches its single-use value. The runtime posts code, PKCE verifier and
  redirect URI to session creation; the control plane redeems the code at the issuer's token endpoint,
  verifies the token as it verifies any bearer token, opens the app session and discards the token. No
  issuer token ever exists in apps-origin script. The host page never supplies a credential.
- **Decision 1372 — Components are static bundles.** Uploaded, immutable, digest-addressed JavaScript (and
  optional CSS) with closed props/events schemas; the server checks size, UTF-8 and the absence of
  `</script`/`</style`/`<!--` sequences, matched ASCII case-insensitively (minor review finding), and
  never executes or parses the code. Off by default per namespace (Owner question 1362).
- **Decision 1373 — Component frames.** `<iframe sandbox="allow-scripts">` plus the CSP `sandbox
  allow-scripts` header, hash-pinned inline scripts (no dependence on how `'self'` matches an opaque
  origin), `connect-src 'none'`, `form-action 'none'`, no token. Served only from the component
  sandbox origin (Decision 1397) through a single-use frame capability in the path (Decision 1398): a justified
  exception to "no capability in a URL" (plan, Complexity Tracking).
- **Decision 1374 — What a component may receive.** Values effectively `public` or `internal` pass; `pii`
  only where the published version declares `allowPii` on that property binding and the viewer was
  disclosed the value; `secret` never. Query/Update results count as `pii` for this rule. The viewer's
  level alone is not enough: Decision 1399 adds the author-side rule.
- **Decision 1375 — Frame protocol.** `postMessage` checked by `event.source`, JSON validated against the
  pinned schemas, 64 KiB and 20 messages/s per frame by default; an unexpected second load tears the
  frame down. A component event can set state or request a read binding; a write still needs the
  host's confirmation, and frame-originated values are restricted by Decision 1399.
- **Decision 1376 — One renderer, two entries.** The renderer lives in the Studio package; a second Vite
  entry (`apps.html`) builds the standalone runtime. No new npm package.
- **Decision 1377 — One codec.** App document parsing, canonical form, digest and diff in
  `crates/infra-ir/src/apps/`, shared by the API and `sagat`; the browser shows server problems.
- **Decision 1378 — GitOps.** The manifest gains optional `apps` and `appComponents`; promotion copies the
  canonical document byte for byte and resolves binding targets by name in the destination. This is
  the 011 CLI path (`sagat` applies a manifest). Studio ↔ Git sync of app manifests is a later
  dependency on feature 028, whose first increment excludes app documents (coordinator decision C20).
- **Decision 1379 — Accessibility at publish.** Accessible names, table captions, chart titles and data
  table alternatives are required; layouts reflow to one column at 320 px in document order.
- **Decision 1380 — Audit in the deciding transaction.** Existing use cases gain an optional
  `InvocationOrigin`; their store inserts an `app.binding_invoked` record in the same transaction as
  the underlying decision. Reads collapse per actor/session/binding for 300 s (Architecture decision 0031 rule 7).
- **Decision 1381 — Quotas.** New count resources `apps`, `app_components`, `app_sessions`; structural
  limits are platform constants an operator can only lower.
- **Decision 1382 — No SDK surface.** Apps are authored in the Studio or as manifest files; the five SDKs gain
  nothing. The SDK conformance suite is rerun as a regression only.
- **Decision 1383 — No new message.** No outbox record, AsyncAPI message, worker-protocol minor or workflow
  IR change; underlying operations keep their own outbox writes.
- **Decision 1384 — One form model.** A `form` component renders the server-derived form model of feature 026
  (Requirement 026-001..004: supported subset, classification by text and shape, `secret` write-only, no URL
  prefill), computed from a start target's `inputSchema` or an Update's `argsSchema`. One Rust
  implementation exists; if 027 is built first it implements that model where 026's plan places it,
  under 026's requirements.
- **Decision 1385 — Audience entries.** Subjects and built-in roles, narrowing only; groups arrive with 029.
- **Decision 1386 — Permissions.** `app:read` (admin, developer, operator, viewer), `app:write` and
  `app:publish` (admin, developer), `app:manage` (admin).
- **Decision 1387 — Draft preview.** Holders of `app:write` may open a preview session on a draft revision;
  it runs as the author, is labelled, and confirms every write.
- **Decision 1388 — Platform-written confirmation (revised after review, sec S9).** A write's confirmation
  names the operation kind, the target workflow, operation, run and namespace from the pinned version,
  besides the author's label, **and lists the argument values that will be sent** (paths and values,
  bounded to 32 fields and 200 characters each; `secret` form fields masked). The values shown are
  already in the viewer's page, so nothing is disclosed beyond the viewer's level.
- **Decision 1389 — Run-targeted bindings name a workflow.** The server refuses a run of another workflow
  or namespace as an opaque `NOT_FOUND`.
- **Decision 1390 — Navigation.** "Apps" follows Scripts in the namespace destinations, pending the owner's
  design review (Gap 1369).
- **Decision 1391 — Polling only.** `interval` refresh ≥ 30 s by default (floor 10 s), at most four per page;
  no SSE for bindings in this delivery.
- **Decision 1392 — Retention.** Versions retained while the app exists (hard ceiling 1,000 per app);
  deletion is a tombstone; expired sessions purged 24 h after expiry by a leased loop.
- **Decision 1393 — Text.** Plain text with a closed Markdown subset (emphasis, lists, headings, `https`
  links); raw HTML is never rendered.
- **Decision 1394 — Encoded fields (031).** App positions are rows of 031's encoded-field registry
  (`docs/specs/031-client-side-encryption/contracts/encoded-field-registry.md`, which forbids feature-specific
  encrypted-field codes): display bindings are read positions shown as "Encrypted", never decoded and
  never passed to a frame; a `form` over an encoded target is `ENCODING_READ_BY_FORM`; a `start`
  mapping into an encoded location is `ENCODING_NOT_PRODUCIBLE` at publication (`ENCODING_REQUIRED` at
  runtime); a reference or predicate reading inside an encoded value is `ENCODING_READ_BY_EXPRESSION`. The runtime does not call a codec server in
  this delivery. Replaces this feature's earlier `ENCRYPTED_FIELD_UNSUPPORTED`.
- **Decision 1395 — URL parameters never write.** Declared URL parameters may feed read bindings and run
  targets, never write arguments or form fields (as Requirement 026-004 forbids URL prefill); a write's
  confirmation shows the target run id, so a crafted link cannot silently redirect a write.
- **Decision 1396 — Folder adoption (029).** Visibility of apps (list, detail, open, editor) is decided by
  the 029 evaluator when 029 is enabled (coordinator decision C10). An app is then a folder item kind:
  `viewer` confers `app:read`, `editor` confers `app:write` and `app:publish`, `owner` adds ACL
  administration; `app:manage` stays namespace-level, like 029's sensitive permissions. A binding's
  underlying permission is evaluated on the **target workflow** item, never on the app's folder.
- **Decision 1397 — Component sandbox origin (review arch S1, coordinator decision 1).** Component frames are
  served only from a dedicated **component sandbox origin** (`SAGAT_APPS_SANDBOX_ORIGIN`), distinct from
  the Studio, apps and public-form origins and serving nothing but the frame route; every other path
  there is `404` with the same sandbox headers. Every response of the frame route, whatever its status
  (200, 404, 4xx, 5xx, 503), carries the sandbox CSP. Without a sandbox origin, custom components are
  unavailable and the namespace policy cannot enable them (`COMPONENT_SANDBOX_UNAVAILABLE`). A response
  that lost its headers would then run author code on an origin that holds no token and no trusted page.
- **Decision 1398 — Single-use frame capabilities (review arch Minor).** The runtime mints a frame capability
  per mount through an app-session call; it is valid for 60 s until first use, consumed by the first
  load, and never outlives its session. A second load is refused, which the host already treats as an
  unexpected reload (teardown). A path recorded by an ingress access log is therefore already spent.
- **Decision 1399 — Author-side data rule for frames (review sec B5 and S9, coordinator decision 2).** At
  publication the codec computes, by data flow over references, the highest level any value passed to
  a frame can have (`public` literals; declared URL parameter level; `listRuns` metadata and `session.*`
  as `internal`; `runResult` the highest level of the target carrier; Query/Update results `pii`;
  component state inherits its source). The **app-version publisher and every uploader of a pinned
  component version** must then hold the rights for that level in the namespace (`run:read`;
  `payload:read-internal` for `internal`; the reveal grant for `pii`), else publication fails with
  `COMPONENT_AUTHOR_LEVEL`. Session creation re-checks the uploaders; a component whose uploader lost
  the rights renders unavailable. Values originating in a frame (its `setState` keys and event
  payloads) are **frame-tainted**: publication refuses a tainted reference in the target or arguments
  of any binding whose result can reach a frame, and in the target or arguments of any write binding
  (`FRAME_TAINTED_FLOW`).

- **Decision 1645 — Architecture decision 0062 is the home of the origin and CSP refinement (coordinator decision C15).**
  Architecture decision 0062 decision 8 lists every browser origin (Studio, apps, component sandbox, 026 public forms
  `SAGAT_PUBLIC_FORMS_ORIGIN`) with what each may serve, and the two Studio policy additions (the
  sandbox `frame-src` and 031's operator-approved codec origins `SAGAT_STUDIO_CODEC_ORIGINS` in
  `connect-src`, deployment-wide). Features 026 and 031 cite it. C15's summary lets the apps origin
  serve sandboxed frames; this feature keeps them on the dedicated sandbox origin, as round-1 decision 1
  allowed ("apps origin or a dedicated sandbox origin") and Decision 1397 chose.
- **Decision 1646 — The app session row is in slot 1 of the merged lock order (coordinator decision C4).**
  Architecture decision 0050 (feature 018) is the home of the merged admission lock order; slot 1 is authority: 029
  access check → memberships → namespace row → 026 public-link row / 027 app session. A write
  invocation reads its session row `FOR SHARE` there, before the request receipt and before any chain or
  run row; activation's revocation locks the app row and then session rows and never a run, so no cycle
  exists. The merged order is a coordinator proposal for 018 to write into Architecture decision 0050; until then this
  feature states its slot here and in the plan.

## Gaps

- **Gap 1360** — `docs/architecture/overview.md` marks a generic low-code designer as later scope;
  needs the owner's answer to Owner question 1360 and a coordinator edit. *Closed 2026-11-24:* Owner question 1360 answered by
  Owner decision 2026-11-24-2 and the overview's scope list rewritten with constitution 5.0.0.
- **Gap 1361** — Exfiltration by a custom component: WebRTC, self-navigation and DNS prefetch escape
  CSP. The sandbox protects credentials, the host page and other data; it is **not** a
  confidentiality boundary for values handed to the component.
- **Gap 1362** — Viewer identity plus coarse built-in roles: a `viewer` sees read-only metadata, and
  a write needs `operator`/`developer`, granting the same rights outside the app (Architecture decision 0031 grants are
  namespace-wide). Narrower audiences need 029 or a decision on Owner question 1361.
- **Gap 1363** — `operation` bindings wait for 022 standalone steps (`POST /namespaces/{namespaceId}/step-executions`,
  Requirement 022-023, draft) and 021 for non-database resources. Until then, wrap the operation in a published
  workflow.
- **Gap 1364** — Embedded sign-in depends on the issuer accepting the apps-origin redirect URI for the
  platform's client, the control plane reaching the issuer's token endpoint, and the host page not using
  `Cross-Origin-Opener-Policy: same-origin` (the popup needs its opener). Verified only with the
  development identity provider until tested against a real issuer.
- **Gap 1365** — The platform cannot verify the accessibility of a custom component's content.
- **Gap 1366** — A reload loses the in-memory action key; a later retry is a new action. Updates without
  `expectedStateRevision` and starts can then repeat; publication warns.
- **Gap 1367** — Clickjacking from an allowed host remains possible; trusting the host is the
  administrator's decision.
- **Gap 1368** — App versions and activation history grow until a retention policy exists (as Gap 193/G194
  of feature 011).
- **Gap 1369** — The design snapshot has no editor or runtime screens for apps; the owner must review.
- **Gap 1370** — The existing `style-src 'unsafe-inline'` is inherited by the apps page; not widened.
- **Gap 1371** — No measurement exists; latency and capacity figures are criteria to verify.
- **Gap 1372** — The Helm chart and Compose profile have no apps or component sandbox host; ingress
  work is a task.
- **Gap 1373** — Reserving the `app:` key prefix (Decision 1365) refuses new ordinary keys with that prefix. A
  client already using it breaks on upgrade; the migration counts existing receipts and idempotency
  records with the prefix and the release notes say so. Existing receipts stay replayable.
- **Gap 1374** — Ingress access logs can record frame paths; the capability is single-use and short-lived
  (Decision 1398), and the runbook tells operators to keep such logs out of long retention.
- **Gap 1645** — Decision C15 lets the public-forms origin share a host with the apps origin; with
  the same scheme and port they are one browser origin, so a defect in an anonymous public page could
  script an app-runtime window it opens (which holds an app session in memory). Architecture decision 0062 says a
  deployment SHOULD use distinct hosts; sharing is a residual risk the operator accepts.
- **Gap 1375** — Author-side checks (Decision 1399) bound what a component author could obtain to what that
  author may already read; they cannot stop an authorized author from exfiltrating what they may read
  (Gap 1361 remains).

## Owner questions

- **Owner question 1360 — Accept a bounded app builder into scope?** The overview defers a generic designer.
  *Recommended default:* accept the bounded builder specified here; keep a generic designer
  (own backend, own database, arbitrary code) out of scope and update the overview to say so.
  **Answered 2026-11-24 (Owner decision 2026-11-24-2):** as recommended, in constitution 5.0.0
  (Delivery Constraints, "Admitted scope" and "Out of scope"); the overview is updated (Gap 1360 closed).
  The constitution writes the viewer-authority rule into the admission, so a delegated mode (Owner question 1361)
  would need its own ADR and an amendment.
- **Owner question 1361 — Allow a delegated (publisher or app-principal) execution mode?** It would let people
  without the underlying permission act through an app (Windmill's default). *Recommended default:*
  no in this feature; viewer identity only; revisit after 029, through a separate ADR.
- **Owner question 1362 — Ship custom components in the first release?** *Recommended default:* yes, disabled per
  namespace until an administrator enables it, `pii` only by explicit `allowPii`, and Gap 1361 stated in
  the Studio when the policy is enabled.

## Readiness decisions (2026-11-24)

Taken by the agent the coordinating session briefed for the product surface, under Owner decision 2026-11-24-4
("delegate (Owner decision 2026-11-24-4)"), each weighed over its options for the most architectural and business advantage. New
entries use the feature-scoped form of `docs/contributing/specification-standard.md`.

- **Decision 027-001 — Owner question 1361 answered: no delegated mode.** Options: viewer identity only; a publisher mode with an
  enumerated policy (Windmill's default); an app principal with its own role. Chosen: viewer identity only. The
  business need behind a publisher mode (let a team act through an app without broad rights) is met in the same
  release by feature 029: a custom role or a folder `runner` level on the target workflow, granted to a group, gives
  exactly the rights the app needs, visible in the access explanation, audited and revoked on the next request. A
  publisher mode would make every published app a standing grant outside the role model, make the audited actor
  ambiguous and need its own approval and revocation lifecycle; constitution 5.0.0 ("Admitted scope") admits apps only
  with sessions that carry no more than the viewer's authority. Recorded as Owner decision 2026-11-24-702.
- **Decision 027-002 — Owner question 1362 answered: custom components ship, off by default.** Options: ship them on by default;
  ship them off by default; leave them for a later release. Chosen: ship, off per namespace. Without them the builder
  has a parity gap (Windmill has custom components); the risk is confined by the dedicated sandbox origin and the
  author-level rule (Architecture decision 0062 decisions 6 and 7), and an administrator turns them on knowingly, with Gap 1361 shown.
  Recorded as Owner decision 2026-11-24-703.
- **Decision 027-003 — Architecture decision 0062 accepted with three refinements.** The embedded sign-in issuer is the platform's
  sign-in service when design 013's federation is on (the control plane then redeems the code in process and
  registers the apps origin's redirect itself, which closes Gap 1364 for federated tenants; it stays for the
  deployment issuer); the app-session row is locked `FOR UPDATE` in slot 1, the mode Architecture decision 0050's slot table records
  (Decision 1646 and the plan said `FOR SHARE`; both conflict with the revoking `UPDATE`, and `FOR UPDATE` only serializes one
  viewer's own writes, so aligning with the accepted record costs nothing and needs no new architecture decision);
  built-in components are Astryx components (Architecture decision 0101). Recorded as Owner decision 2026-11-24-701.
- **Decision 027-004 — Start bindings go through the run input gate.** A `start` binding calls `RunService::start`, so
  design 043's gate checks its input; a refusal (`422 VALIDATION_FAILED`, `details.rule`, `details.field`) is shown by
  the form at the field. No new creator path is added (design 043's thirteen rows stay thirteen); Task 027-023 gains the
  test that an app start is refused by the gate.
- **Decision 027-005 — The `operation` binding kind is enabled in 0.3.0 once feature 022's standalone step admission
  is built.** Feature 022's remaining parts are in 0.3.0 (Owner decision 2026-11-24-1), so the kind need not wait for a
  later release; it stays refused (`BINDING_CAPABILITY_UNAVAILABLE`) until that admission exists, behind the capability
  `apps.operation-bindings` (follow-up Task 027-062).
- **Decision 027-006 — Code workflows.** Design 044's code runs answer declared Queries and Updates from declared
  state (its Architecture decision 0108), so `query` and `update` bindings work for them unchanged; its ephemeral worker queries are not
  bindable (not declared, not classified).
