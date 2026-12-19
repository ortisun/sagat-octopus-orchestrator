---
title: "Plan: 021 Integration resources, managed operations, variables and triggers"
type: plan
area: specs
date: 2026-10-27
summary: "The steps that build feature 021, 021 Integration resources, managed operations, variables and triggers, with the proof that closes each."
---

# Plan: 021 Integration resources, managed operations, variables and triggers

[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md).

Status: Proposed — not started; revised 2026-10-27 after the architecture and security reviews
(Task 021-075..077 added in the phases they belong to; Task 021-078/079 after the coordinator's
cross-feature decisions; Task 021-080 after the final verification). No task is checked; a task is closed only with the evidence it
names, recorded in a future `verification.md`.

Revised 2026-11-24 for build against `develop` at `2c94064f` ([readiness review](research.md#readiness-review-2026-11-24)):
Tasks 021-081 to 021-088 are added in the phases they belong to, the tasks whose text the review made stale carry a
dated note, and the tasks are cut into the [build slices](design.md#build-slices-2026-11-24) of the plan (slice 0, lane A,
lane B, join slices), which decide who builds what and in which order.

Format: `- [ ] T021-NNN [P?] [USnn?] Description — files — evidence — traces`. `[P]` = can run in
parallel with other `[P]` tasks of the same phase (different files, no dependency). Tests are part
of each task (constitution VIII); a test is written first and seen failing.

## Phase 1: Setup

- [ ] Task 021-001 Owner review of spec, [Architecture decision 0055](../../adr/ADR-0055-integration-resources-and-inbox-connector-kinds.md) and Owner question 1120–Owner question 1123 (Owner question 1123: the placement rule of Architecture decision 0055 decision 11); record answers in `docs/specs/021-integration-resources-triggers/research.md`; obtain from the coordinator the protocol minor, migration timestamps and permission order (Decision 1151) — evidence: recorded decisions — all FR. (2026-11-24: the owner review is done by delegation, Owner questions 1120 to 1123 decided and Architecture decision 0055 accepted under Owner decision 2026-11-24-4; what remains is the coordinator's allocation: the next free minor after 1.8, timestamps after `20270119000000`, the permission order.)
- [ ] Task 021-002 [P] Pin and review new dependencies (SMTP, MQTT, WebSocket, GraphQL parser, replication client candidates) in `Cargo.toml` and `crates/infra-integrations/Cargo.toml`; licence and advisory audit — evidence: dependency audit job passes — Requirement 021-036.
- [ ] Task 021-003 [P] Test targets and fixtures: `tests/Cargo.toml` (`integration_integration_resources`, `contract_rest_integration_resources`, `fault_integration_resources`, `e2e_integration_resources`), directories `tests/{contract,integration,fault,e2e,security}/integration-resources/`, Testcontainers for MinIO, Mosquitto, SMTP server, Pub/Sub emulator, HTTP/OAuth2 server, Service Bus REST stub, WebSocket server — evidence: empty targets build and run — Requirement 021-036. (2026-11-24: no OAuth2 server is needed by 021, Decision 021-001; a disposable OpenBao container as 017's tests start, Decision 021-018; all targets are declared here once so that the lanes never edit `tests/Cargo.toml` again.)

## Phase 2: Foundational (blocks every story)

- [ ] Task 021-004 Extract shared revision/receipt/lifecycle rules into `crates/domain/src/managed_catalog.rs`, used by `crates/domain/src/database.rs` — evidence: domain tests plus unchanged `tests/integration/database-connections` and `tests/contract/database-connections` — Requirement 021-005, Success criterion 021-003.
- [ ] Task 021-005 [P] Resource types v1, settings, slots, status, limits in `crates/domain/src/resources.rs` and `crates/domain/src/resources/catalog.rs` — evidence: unit tests per bound and `CREDENTIAL_IN_SETTINGS` — Requirement 021-001..003.
- [ ] Task 021-006 [P] Operations, safe/effect class, effect-key rule, failure vocabulary in `crates/domain/src/resources/{operations,failure}.rs` — evidence: unit tests — Requirement 021-010..015, Requirement 021-017.
- [ ] Task 021-007 [P] Variables in `crates/domain/src/variables.rs` (types, levels, bounds, static references) — evidence: unit tests — Requirement 021-018, Requirement 021-019.
- [ ] Task 021-008 Permissions (six), role `integration-runner`, audit actions, quota resources, alert `CONNECTOR_LAGGING` in `crates/domain/src/{identity,audit,quota}.rs` — evidence: catalog and role-matrix tests — Requirement 021-031..033.
- [ ] Task 021-009 Migration for resources, revisions, bindings, credential pins, `runs.origin`, quota values, grants, ALWAYS and retained-byte triggers in `crates/infra-postgres/migrations/` plus `crates/infra-postgres/storage-classification.json` — evidence: forward/down tests, down refuses with rows — Requirement 021-002, Requirement 021-004. (2026-11-24: timestamps after `20270119000000`; quota values `resources`, `variables` and `cdc_connectors` only, no integration-concurrency values (Decision 021-009); `runs.origin` gains `RESOURCE_PROBE` beside the three existing values.)
- [ ] Task 021-010 [P] Migration for variables, revisions and `run_variable_bindings` — evidence: forward/down tests — Requirement 021-018, Requirement 021-019.
- [ ] Task 021-011 Migration for endpoint kinds, route prefixes, connector kinds/placement/filter/health, `connector_leases.generation`, `inbox_events.envelope_extension`, dead-letter reason — evidence: forward/down tests; existing 004 suites unchanged — Requirement 021-021..029.
- [ ] Task 021-012 Resource catalog service and store in `crates/application/src/resources.rs` and `crates/infra-postgres/src/resources.rs` (receipts, conflicts, Architecture decision 0050 decision 7 lock order, OpenBao-only slots, `secret:manage` required to bind a slot to a destination, refusal of every database driver type, opaque 404) — evidence: real PostgreSQL/OpenBao integration tests — Requirement 021-002, Requirement 021-003, Requirement 021-005, Requirement 021-031.
- [ ] Task 021-013 [P] Variable service and store in `crates/application/src/variables.rs` and `crates/infra-postgres/src/variables.rs` — evidence: real PostgreSQL tests — Requirement 021-018, Requirement 021-020.
- [ ] Task 021-014 [P] Settings validation against type-version schemas in `crates/infra-schema` — evidence: unit tests with bounded documents — Requirement 021-001, Requirement 021-002.
- [ ] Task 021-015 Extract session/poll/heartbeat/receipt/slot plumbing from `apps/database-runner/src/{runner,rpc,slots}.rs` into `crates/infra-managed` without behaviour change — evidence: `tests/integration/database-runner` and database-connections suites pass unchanged — Requirement 021-008 (Decision 1153). (2026-11-24: the database runner now has two profiles, SQL and lake (feature 035, `apps/database-runner/src/lake/`); the extraction takes the parts both share, `runner`, `rpc`, `lease` and `slots`, and the lake suites of 035 join the guard; Decision 021-007.)
- [ ] Task 021-016 Update `scripts/check-architecture.py` and `scripts/tests/`: add a per-crate client allowlist (`object_store` only in `crates/infra-blobstore`; SMTP, GraphQL and HTTP-provider clients only in `crates/infra-integrations`; broker, MQTT, WebSocket and cloud clients only in `crates/infra-connectors`; replication client only in `crates/infra-database`) and accept `crates/infra-integrations` and `crates/infra-managed` — evidence: architecture job passes and fails on each planted forbidden edge — Requirement 021-036 (Decision 1133).

- [ ] Task 021-081 Capabilities `integration-resources-v1`, `namespace-variables-v1`, `inbound-endpoints-v1`, `managed-streams-v1`, `connector-filters-v1` in `crates/application/src/instances.rs` (`Capability`), the three registry CHECKs widened `NOT VALID` with a separate validate migration and a down migration refusing while a value is recorded, announced by `apps/control-plane` and `apps/execution-engine`; every 021 write, publication and admission refused with `INTEGRATION_CAPABILITY_NOT_ACTIVATED` until its activation — evidence: registry tests (activation refused while a live instance lacks the capability), refusal tests per capability — Requirement 021-038; Success criterion 021-020 (Decision 021-011).
- [ ] Task 021-085 Type provenance extension point in `crates/domain/src/resources/catalog.rs` and `crates/infra-schema`: `provenance` (`platform`, `hub`) on every type version, the reserved key prefix `hub.`, a validator proving that a type version only narrows platform operations (fixed host and auth, bounded methods and paths; effect class, executor role, egress profile and probe inherited), and `RESOURCE_TYPE_NOT_AUTHORABLE` for any namespace-authored type; only the `platform` source is built here — evidence: unit tests with a widening specialisation refused and a narrowing one accepted, REST refusal test — Requirement 021-001; Success criterion 021-003 (Decision 021-004).
- [ ] Task 021-088 The resource-type listing reads `managedBy: connections` entries from the connection catalog's driver registry (`postgresql`, the lake drivers `iceberg`, `object_storage`, `clickhouse`, and the 024 drivers when present) instead of a copied list; the resource API refuses each — evidence: contract test that a driver added to the registry appears and is refused without a 021 change — Requirement 021-001, Requirement 021-005; Success criterion 021-003 (Decision 021-016).
- [ ] Task 021-075 021 cases in Architecture decision 0050's lock-order interleaving harness (Task 018-012): admissions pinning connections, resources and variables (and 024 assets when present) against concurrent resource, variable, secret-ACL and connection writers, in `tests/fault/integration-resources/lock_order.rs` — evidence: no deadlock or lock timeout over seeded interleavings — Requirement 021-004, Requirement 021-019 (Decision 1159).

**Checkpoint**: catalogs, variables and migrations exist; 017 behaviour unchanged.

## Phase 3: User story 021-01 — Register a resource and probe it (P1)

Independent test: Success criterion 021-001 against real OpenBao and local HTTP/OAuth2 servers.

- [ ] Task 021-017 [User story 021-01] REST for resource types and resources in `crates/api-http/src/routes/resources.rs` and `crates/api-http/src/dto_resources.rs` — evidence: contract tests against `contracts/resources.openapi.yaml`, no-store, current-role checks — Requirement 021-001..003, Requirement 021-031.
- [ ] Task 021-018 [User story 021-01] Fixed probes per type as durable runs with origin `RESOURCE_PROBE` and latest-probe metadata — evidence: integration tests incl. paused refusal and revision change — Requirement 021-006. (2026-11-24: a retained platform-built definition as 017's connection probe in `crates/application/src/runs/ad_hoc.rs`; its probe node is unwritable by authors, Decision 021-015.)
- [ ] Task 021-082 [User story 021-01] The resource probe as a `RunInputGate` creator: `Creator::ResourceProbe` in `crates/application/src/run_input.rs`, input `{}` checked before the admission transaction opens; the 021 pins (Requirement 021-004, Requirement 021-019) written in the transaction that every creator of design 043's table opens with its checked input; ask design 043's owner for the probe row (Gap 1148) — evidence: probe admission test; a triggered route, e-mail, CDC and MQTT event with an input the version refuses gives one delivery outcome and one `run.input_refused` audit; the existing architecture check refuses an `INSERT INTO runs` outside the gate's places — Requirement 021-006, Requirement 021-037; Success criterion 021-019 (Decision 021-010).
- [ ] Task 021-019 [User story 021-01] Security tests in `tests/security/integration-resources/`: cross-tenant/namespace, stale revision, revoked ACL, local-secret refusal, `MANAGED_BY_CONNECTIONS` for all seven driver types, a `secret:use`-only holder refused when changing a host-bearing setting, refused header names (`api_key_header.headerName`, captured `Set-Cookie`/`WWW-Authenticate`), five probe failure categories — evidence: suite passes — Requirement 021-003, Requirement 021-005, Requirement 021-006, Requirement 021-017, Requirement 021-031; Success criterion 021-001, Success criterion 021-003, Success criterion 021-016.
- [ ] Task 021-020 [User story 021-01] Studio Resources page in `frontend/apps/studio/src/features/resources/` (list, form with slot secret create/rotate/select reusing `features/secrets`, probe, revisions; connections listed with a link) — evidence: Vitest — Requirement 021-003, Requirement 021-035.

## Phase 4: User story 021-02 — HTTP and GraphQL operations (P1, MVP)

Independent test: Success criterion 021-004/005/007/008 with the recording HTTP server.

- [ ] Task 021-021 [User story 021-02] `resourceOperation` in `crates/infra-ir` codec and publication validation (capability, operation/type match, root-only, reserved prefix, compensate/reconcile) with fixture `tests/contract/integration-resources/resource-operation.workflow.json` — evidence: codec and schema tests — Requirement 021-007, Requirement 021-014.
- [ ] Task 021-022 [User story 021-02] Pin resource revisions in every admission path (API, trigger, child, rerun per Architecture decision 0039, receipt replay, probe) under Architecture decision 0050 decision 7 (slots 4a, 4b, 5, 6) — evidence: real PostgreSQL tests incl. crash before commit and 50 edit/retry interleavings — Requirement 021-004; Success criterion 021-002. (2026-11-24: "every admission path" is the thirteen creators of design 043's table plus the probe, among them uploaded-input starts, Signal- and Update-with-Start, batch rerun, reset and pending reset, schedule actions, backfill and trigger-now (feature 018, built), and continue-as-new.)
- [ ] Task 021-086 [User story 021-02] `ManagedKind::Integration` in `crates/domain/src/workflow.rs` and `crates/domain/src/database.rs`, decided at every site of `crates/application/tests/managed_kind_sites.rs`; integration admission beside `database_claim` in the claim transaction (`crates/application/src/worker.rs`, `crates/infra-postgres/src/execution.rs`), leased only to a session at 021's minor with role `integration-runner`, lease input `{}`; design 038's recorded claim budget moved in the same change — evidence: claim tests (ordinary worker, sandbox runner and database runner never leased an integration step; below-minor session refused), design 038 budget tests pass with the moved budget and a candidate with nothing to lease still costs at most one statement after the run lock — Requirement 021-008; Success criterion 021-005 (Decision 021-008).
- [ ] Task 021-087 [User story 021-02] Step-log appends (feature 041's `AppendStepLogs`, when built) refused for an `integration-runner` token like a database-runner one — evidence: gRPC refusal test — Requirement 021-008, Requirement 021-032 (Decision 021-012).
- [ ] Task 021-023 [User story 021-02] Protocol minor with `ResolveResource` (two phases), claim gating and `readable_blob_ids` in `crates/api-grpc/src/resources.rs` and `crates/application/src/worker/resources.rs` — evidence: gRPC tests incl. ordinary worker and database runner refusal, revocation between phases — Requirement 021-008, Requirement 021-031. (2026-11-24: the minor is the next free one after 1.8, provisionally 1.9; for an `oauth` slot, phase 1 and phase 2 bracket the broker request of Task 021-084; Decisions 021-001, 021-005.)
- [ ] Task 021-024 [User story 021-02] `crates/infra-integrations`: guarded HTTP over `crates/infra-egress`, auth schemes, OAuth2 client credentials per attempt, output canary scanner — evidence: unit tests and local OAuth2 server tests — Requirement 021-009, Requirement 021-010, Requirement 021-016. (2026-11-24: no OAuth token request in the runner; the schemes are `none`, `bearer`, `basic`, `api_key_header` and `oauth`, whose header the runner builds from the resolved access token; the scanner lives in `crates/output-scan`, shared with the server rescan; evidence without an OAuth server; Decision 021-001.)
- [ ] Task 021-084 [User story 021-02] The `oauth` scheme: slot shape `oauth_credential` naming a design 047 credential; resource writes and publications refused with `OAUTH_BROKER_UNAVAILABLE` while 047's broker capability is off; when it is on, `ResolveResource` obtains the current access token from the broker with no transaction open and returns it as the slot value; the binding of an `oauth` slot to a destination requires 047's manage permission on the credential — evidence: refusal tests now; with design 047 built, a resolve test proving the runner never receives a client secret or refresh token and a revoked credential ends in `RESOURCE_UNAVAILABLE` — Requirement 021-003, Requirement 021-008; Success criterion 021-020 (Decision 021-001, Gap 1144).
- [ ] Task 021-025 [User story 021-02] `http.request` and `graphql.execute` executors with result envelopes and status mapping (blob mode stays refused until Task 021-076) — evidence: recording-server tests (refused headers, path encoding, redirect refusal, kind mismatch, `GRAPHQL_ERRORS`) — Requirement 021-010, Requirement 021-014, Requirement 021-016, Requirement 021-017.
- [ ] Task 021-026 [User story 021-02] `apps/integration-runner` (config, sessions via `crates/infra-managed`, attempts, heartbeat/cancel, reports, metrics endpoint, SIGTERM) — evidence: process-level tests — Requirement 021-008, Requirement 021-032.
- [ ] Task 021-027 [User story 021-02] Effects: idempotency header, unknown-outcome transitions, declared reconcile/compensate as derived steps in `crates/domain/src/execution` and `crates/scheduler` — evidence: unit and integration tests; irreversible → `PARTIAL` — Requirement 021-015.
- [ ] Task 021-028 [User story 021-02] Fault suite `tests/fault/integration-resources/operations.rs`: crash before/after send, stale lease, duplicate report, lost NATS hint, deadline vs late completion, runner and engine restart, failed compensation under both policies — evidence: suite passes with journal consistency checks — Requirement 021-008, Requirement 021-015; Success criterion 021-005, Success criterion 021-006. (2026-11-24: the lost hint is tested on each configured transport, NATS JetStream and Redis Streams; Decision 021-013.)
- [ ] Task 021-083 [User story 021-02] Concurrency: namespace and tenant bounds through `activity_quota_limits` and `activity_concurrency` for the reserved `sagat.integration.*` activities (no new claim statement); the per-resource bound `limits.concurrency` as a concurrency key `resource:{resourceId}` of 022's gate (Architecture decisions 0056 and 0089), refused with `CONCURRENCY_GATE_UNAVAILABLE` until that gate is on; the quota values `integration_concurrency` and `tenant_integration_concurrency` are not added — evidence: refusal test now; with 022's gate, a step over the bound waits outside `READY` and no claim statement is added (design 038 budget unchanged by this task) — Requirement 021-033; Success criterion 021-017, Success criterion 021-020 (Decision 021-009, Gap 1147).
- [ ] Task 021-029 [User story 021-02] Egress and canary tests: loopback, link-local, metadata, platform endpoints, DNS rebinding, redirects, token request, echoed token, log/span/audit canaries — evidence: suite passes — Requirement 021-009, Requirement 021-016, Requirement 021-032; Success criterion 021-007, Success criterion 021-008.
- [ ] Task 021-076 [User story 021-02] Bounded cross-chunk streaming scanner for blob outputs in `crates/infra-integrations/src/scan.rs` (all encodings, three base64 alignments, pattern overlap across chunks) and server rescan before `COMMITTED`; then enable blob mode — evidence: canaries split across every chunk boundary and encoding are caught; Gap 1143 closed — Requirement 021-016.
- [ ] Task 021-030 [User story 021-02] Studio `resourceOperation` node in the shared editor and runtime graph (no URLs or values) — evidence: Vitest — Requirement 021-007, Requirement 021-035.

## Phase 5: User story 021-03 — Custom HTTP routes (P1)

Independent test: Success criterion 021-012.

- [ ] Task 021-031 [User story 021-03] Route kind, path grammar, shape conflicts and namespace prefix rotation in `crates/domain/src/events.rs` and `crates/infra-postgres/src/events.rs` — evidence: unit and store tests — Requirement 021-027.
- [ ] Task 021-032 [User story 021-03] Ingress `/v1/routes/{prefix}/{path}` in `crates/api-http/src/routes/http_routes.rs`: route-independent pre-authentication bounds only, then Architecture decision 0026 profile, `octopus-route-in-v1` string with captured headers, then pause/size/rate/idempotency-header answers; `generate` refused on HMAC/OIDC routes at creation; captures into `event.request`; `202` after commit — evidence: integration tests — Requirement 021-027, Requirement 021-031.
- [ ] Task 021-033 [User story 021-03] Route suites: contract, duplicate/conflict/generate on mTLS, `generate` refused on HMAC/OIDC, captured-header tampering on replay, identical `401` for unknown/paused/oversized/header-less unauthenticated calls, connections killed under load — evidence: suites pass — Success criterion 021-012.
- [ ] Task 021-034 [User story 021-03] Studio route form and prefix display/rotation in `frontend/apps/studio/src/features/integrations/` — evidence: Vitest — Requirement 021-035.

## Phase 6: User story 021-04 — PostgreSQL CDC (P2)

Independent test: Success criterion 021-010 with real logical replication.

- [ ] Task 021-035 [User story 021-04] CDC settings (`slot` `^[a-z0-9_]{1,63}$`, single-identifier `publication`), event mapping, LSN rules and data-derived correlation marking in `crates/domain/src/connectors.rs` — evidence: unit tests incl. injection attempts in identifiers — Requirement 021-022, Requirement 021-031.
- [ ] Task 021-036 [User story 021-04] Replication client in `crates/infra-database/src/replication.rs` (Gap 1121): choice with evidence, frame/aggregate budget, pgoutput decoding, standby updates — evidence: decision recorded in research, real PostgreSQL tests — Requirement 021-022.
- [ ] Task 021-037 [User story 021-04] Stream lease RPCs for every managed kind in `crates/api-grpc/src/connector_streams.rs`, `crates/application/src/connector_streams.rs`, `crates/infra-postgres/src/connector_streams.rs`: kind-to-role check (`database-runner` CDC, `integration-runner` the four others), generation fence, batch receipt, checkpoint CAS, revocation recheck on renewal and admission, no credential on renewal — evidence: integration tests incl. pause/ACL revocation mid-stream — Requirement 021-021, Requirement 021-022.
- [ ] Task 021-038 [User story 021-04] CDC consumer `apps/database-runner/src/cdc.rs` (prerequisites, batching, flush after commit, lag, backpressure) — evidence: process tests — Requirement 021-022.
- [ ] Task 021-039 [User story 021-04] Lag health, `connector.lagging` audit and `CONNECTOR_LAGGING` alert in `crates/scheduler/src/monitor.rs`; CDC section in `docs/runbooks/events.md` (customer SQL, `max_slot_wal_keep_size`, slot removal is the customer's decision) — evidence: monitor tests, runbook review — Requirement 021-022, Requirement 021-032, Requirement 021-036.
- [ ] Task 021-040 [User story 021-04] CDC suite: all ops, TOAST unchanged, `RELATION` change, crash between commit and flush (also with the restart after the dedupe window, proving the purge guard), stale holder, pause and ACL revocation ending the lease, missing prerequisites, lag threshold, wait timeout vs CDC event race, tenant isolation; no flush report before quorum durability in a `sync_quorum` cell (with 032); confirm `max_slot_wal_keep_size` semantics; runbook `pg_hba` guidance (database-specific line, never the `replication` keyword) — evidence: suite passes — Success criterion 021-010.

## Phase 7: User story 021-05 — S3, SMTP, Slack (P2)

Independent test: Success criterion 021-005/006 for these kinds.

- [ ] Task 021-041 [User story 021-05] S3 operations in `crates/infra-integrations/src/s3.rs` over the `CustomerBucket` factory added to `crates/infra-blobstore` (`object_store` with a guarded `HttpConnector`; fallback SigV4, Gap 1122), blob streaming through the Task 021-076 scanner, checksum reconciliation — evidence: MinIO tests incl. unknown put — Requirement 021-011, Requirement 021-015.
- [ ] Task 021-042 [User story 021-05] `smtp.send` in `crates/infra-integrations/src/smtp.rs` (TLS, allowed senders, header injection, `Message-ID`, blob attachments) — evidence: SMTP server tests incl. drop after end-of-data — Requirement 021-012, Requirement 021-015.
- [ ] Task 021-043 [User story 021-05] `slack.postMessage` in `crates/infra-integrations/src/slack.rs` — evidence: stub tests (`429`, `ok:false`, unknown after write) — Requirement 021-013, Requirement 021-015.
- [ ] Task 021-044 [User story 021-05] Compensation faults: failing `s3.deleteObject` compensation of `s3.putObject`; irreversible SMTP in a saga ends `PARTIAL` — evidence: fault suite — Success criterion 021-006.

## Phase 8: User story 021-06 — MQTT, Pub/Sub, Service Bus, WebSocket, connector filters (P2)

Independent test: Success criterion 021-011, Success criterion 021-014.

- [ ] Task 021-077 [User story 021-06] Managed stream host in `apps/integration-runner/src/streams.rs`: claims MQTT, Pub/Sub, Service Bus and WebSocket stream leases with `connector:stream`, renews, admits batches, stops on refusal; the engine supervisor skips `MANAGED` connectors — evidence: process tests incl. lease takeover between two runners — Requirement 021-021 (Decision 1156).
- [ ] Task 021-080 [User story 021-06] One cargo feature per connector kind in `crates/infra-connectors/Cargo.toml` (`mqtt`, `pubsub`, `servicebus`, `websocket`; existing kinds unchanged), enabled only by `apps/integration-runner`, and a CI step (with `scripts/check-architecture.py` tests) asserting that `cargo tree -e features -p sagat-execution-engine` enables none of them — evidence: the check fails on a planted feature edge in the engine and passes otherwise — Requirement 021-021 (Architecture decision 0055 Enforced by).
- [ ] Task 021-045 [User story 021-06] Connector filters for every kind and Kafka key exposure in `crates/infra-connectors/src/{filter,kafka}.rs` and `crates/application/src/connectors.rs`; `event.message` extension — evidence: real Kafka tests (key filter, position moves, `filter_error`) — Requirement 021-029; Success criterion 021-014. (2026-11-24: split between the lanes of the build slices: the adapter half, Kafka key read in `kafka.rs`, `filter.rs` and the supervisor skipping `MANAGED`, is lane B's; the `ConnectorRuntime` filter and `event.message` in the inbox and dispatcher are lane A's; the key is still dropped on `develop`.)
- [ ] Task 021-046 [P] [User story 021-06] MQTT consumer `crates/infra-connectors/src/mqtt.rs`, hosted by the integration runner (QoS 1 manual ack in PUBLISH order, persistent session, single stream holder, disconnect on blocked admission, QoS 0 opt-in, pre-connected TLS socket) — evidence: Mosquitto tests incl. ack order and redelivery after disconnect — Requirement 021-023.
- [ ] Task 021-047 [P] [User story 021-06] Pub/Sub consumer `crates/infra-connectors/src/pubsub.rs`, hosted by the integration runner (REST pull/acknowledge/modifyAckDeadline through the guarded client; token endpoint pinned) — evidence: emulator tests and confirmed API semantics in research — Requirement 021-024.
- [ ] Task 021-048 [P] [User story 021-06] Service Bus consumer `crates/infra-connectors/src/servicebus.rs`, hosted by the integration runner (REST peek-lock/complete/renew; SAS and Entra; host and tenant validation) — evidence: stub tests; semantics confirmed against Microsoft documentation in research — Requirement 021-025.
- [ ] Task 021-049 [P] [User story 021-06] WebSocket consumer `crates/infra-connectors/src/websocket.rs`, hosted by the integration runner (pre-checked socket, single stream holder, subscribe message, best-effort label) — evidence: server tests — Requirement 021-026.
- [ ] Task 021-050 [User story 021-06] Connector fault and security suite for every new kind: crash before/after commit, duplicates, lease takeover, backlog full, pause/ACL revocation at renewal, egress denial, DNS rebinding to metadata and private space (no handshake or credential leaves), credential rotation, tenant isolation — evidence: suite passes — Requirement 021-021; Success criterion 021-007, Success criterion 021-011.
- [ ] Task 021-051 [User story 021-06] Studio forms for the new kinds with guarantee label and filter field in `frontend/apps/studio/src/features/integrations/` — evidence: Vitest — Requirement 021-035.

## Phase 9: User story 021-07 — Variables (P2)

Independent test: Success criterion 021-009.

- [ ] Task 021-052 [User story 021-07] REST variables in `crates/api-http/src/routes/variables.rs` with disclosure by level — evidence: contract tests — Requirement 021-018, Requirement 021-020.
- [ ] Task 021-053 [User story 021-07] `vars` references: extraction at publication in `crates/infra-ir`, evaluator context in `crates/infra-expr`, admission pins, 031's `ENCODING_READ_BY_EXPRESSION` check for every 021 expression position — evidence: tests for pins across retries, deletion, chain successor, filters refusing `vars` — Requirement 021-019; Success criterion 021-009.
- [ ] Task 021-054 [User story 021-07] Studio Variables page in `frontend/apps/studio/src/features/variables/` and `vars` autocomplete — evidence: Vitest — Requirement 021-035.

## Phase 10: User story 021-08 — Inbound e-mail (P3)

Independent test: Success criterion 021-013.

- [ ] Task 021-055 [User story 021-08] `MAILGUN` profile in `crates/api-http/src/routes/events.rs` and `crates/application/src/signing.rs` (JSON forward, HMAC over timestamp and body, authentication before per-endpoint answers, `200`/`406`, form refusal); confirm the scheme with provider fixtures or a sandbox account and settle Gap 1140 before enabling — evidence: integration tests and recorded fixture provenance — Requirement 021-028.
- [ ] Task 021-056 [User story 021-08] `EMAIL` endpoint kind with `GENERIC_RELAY` (Architecture decision 0026 profiles, authentication first, document validation, event id = digest of the normalized document, no subject copy) — evidence: integration tests — Requirement 021-028.
- [ ] Task 021-057 [User story 021-08] E-mail suite with the fixture classes of Success criterion 021-013, including two messages sharing a `Message-ID` — evidence: suite passes — Success criterion 021-013.

## Phase 11: User story 021-09 — Filter preview (P3)

Independent test: Success criterion 021-015.

- [ ] Task 021-058 [User story 021-09] Preview in `crates/application/src/filter_preview.rs` and `crates/api-http/src/routes/filter_previews.rs` (sample/retained, reveal audit per event, per-principal rate, no echo) — evidence: integration and security tests — Requirement 021-030.
- [ ] Task 021-059 [User story 021-09] Studio preview panel for trigger and connector filters — evidence: Vitest proving no value beyond the user's sample is rendered — Requirement 021-030, Requirement 021-035; Success criterion 021-015.

## Phase 12: Polish and gates

- [ ] Task 021-078 029 folder placement for resources: `item_kind = resource` in `item_placements` (migration with whichever of 029/021 lands second), evaluator checks at publication, admission and capability use, resource operations in 029's opacity battery and `x-access` declarations — evidence: 029 battery passes for resources; unlisted publisher refused like a revoked permission — Requirement 021-031; Success criterion 021-016.
- [ ] Task 021-079 018 reset rules: `REMATERIALIZE` of `run_resource_bindings` and `run_variable_bindings` in 018's reset transaction (current-authority recheck, refusal reasons), no copy of credential pins; registry entries in 018's `contracts/journal-and-events.md` — evidence: reset cases in 018's replay-equals-projection corpus (Task 018-055) with resource and variable pins — Requirement 021-004, Requirement 021-019; Success criterion 021-002.
- [ ] Task 021-060 Merge contract fragments into `contracts/{openapi.yaml,workflow.schema.json,worker.proto,events.asyncapi.yaml}` and their baselines; regenerate the Studio client — evidence: contract jobs and compatibility tests pass — Requirement 021-036; Success criterion 021-014.
- [ ] Task 021-061 Spans, metrics with the closed label sets of the plan, audit actions; telemetry tests and OTLP canary checks — evidence: telemetry suite — Requirement 021-032; Success criterion 021-008.
- [ ] Task 021-062 [P] SDK builders TypeScript and Go (`sdks/typescript/src/resources.ts`, `sdks/go/workflow/resources.go`) and scenarios `tests/contract/sdk-conformance/scenarios/{integration-resources,variables}.json` — evidence: conformance passes for both — Requirement 021-034; Success criterion 021-004.
- [ ] Task 021-063 [P] SDK builders Python, C#, Java (`sdks/python/sagat_octopus_orchestrator/resources.py`, `sdks/dotnet/src/SagatOctopusOrchestrator.Sdk/Workflows/FlowResourceOperation.cs`, `sdks/java/sdk/src/main/java/dev/sagatoctopusorchestrator/sdk/workflow/ResourceOperationOptions.java`); all five pass the shared scenarios — evidence: `sdk_conformance` — Requirement 021-034; Success criterion 021-004.
- [ ] Task 021-064 Dependent documents in the same delivery: the Requirement 016-002 carrier amendment stated in spec "Amendment to feature 016" (one consolidated amendment with the other parity drafts, coordinator C6) in `docs/specs/016-payload-classification/spec.md`, notes in 004 and 017, `docs/architecture/{worker-runtime-protocol,storage-and-events,security-and-sandbox,overview}.md`, `docs/architecture/event-schema-evolution.md` — evidence: review — Requirement 021-016, Requirement 021-036.
- [ ] Task 021-065 Deployment: `infra/docker/Dockerfile` target, `infra/docker/compose.integrations.yaml` (development only), `infra/helm` role, service account, NetworkPolicy — evidence: built image, rendered chart checks — Requirement 021-036.
- [ ] Task 021-066 Runbooks `docs/runbooks/integration-resources.md`, `docs/runbooks/integration-runner.md`, new sources in `docs/runbooks/events.md`; run the quickstart and record outputs — evidence: recorded demo — Requirement 021-036; Success criterion 021-018.
- [ ] Task 021-067 Every ceiling of the plan at and beyond its bound, zero refusal, operator ceilings — evidence: quota suite — Requirement 021-033; Success criterion 021-017.
- [ ] Task 021-068 Extend `tests/contract/security-multitenancy/rest/battery.rs` to every new operation; `event.message`/`event.request` disclosure — evidence: battery passes — Requirement 021-031; Success criterion 021-016.
- [ ] Task 021-069 Runtime-role sweep (`SAGAT_TEST_AS_RUNTIME_ROLE=1`) and storage-classification check — evidence: suites pass — Non-functional requirement 021-001.
- [ ] Task 021-070 Studio E2E `frontend/e2e/tests/integration-resources.spec.ts` (happy/failure, accessibility) — evidence: Playwright run — Requirement 021-035; Success criterion 021-001.
- [ ] Task 021-071 Benchmarks in `tests/performance/integration-resources/` and report `tests/performance/reports/integration-resources.md` on a declared environment — evidence: report with hardware, load, failures — Non-functional requirement 021-005; Success criterion 021-018.
- [ ] Task 021-072 Restart and coordinated PostgreSQL/OpenBao restore drill covering pins, checkpoints and stream leases — evidence: drill record — Non-functional requirement 021-002.
- [ ] Task 021-073 Independent security, correctness and architecture reviews of the diff — evidence: findings closed or recorded as gaps — all FR.
- [ ] Task 021-074 Final gate (format, clippy, architecture, agent config, suites, contracts, five SDK lints) with actual results, skips and remaining gaps in `docs/specs/021-integration-resources-triggers/verification.md` — evidence: recorded results — all FR.

## Dependencies and order

- Phase 2 blocks every story. Task 021-004 precedes Task 021-009/012; Task 021-015 precedes Task 021-026, Task 021-038
  and Task 021-077; Task 021-075 precedes Task 021-022; Task 021-076 precedes enabling blob mode (Task 021-025, Task 021-041).
- User story 021-01 → User story 021-02 (operations need resources); User story 021-03 needs only Phase 2 and Task 021-011; User story 021-04 needs Task 021-015
  and Task 021-011; User story 021-05 needs User story 021-02's runner (Task 021-023..027); User story 021-06 needs Task 021-011; User story 021-07 needs Task 021-013;
  User story 021-08 needs User story 021-03's endpoint work (Task 021-031); User story 021-09 needs Task 021-045 for connector filters.
- Task 021-060 runs after the shapes stabilise but before release; Task 021-062/063 after Task 021-021 and
  Task 021-053; Task 021-073/074 last.
- Added 2026-11-24: Task 021-081 precedes the first user-visible 021 write (Task 021-017); Task 021-085 and
  Task 021-088 belong with Task 021-005 and Task 021-017; Task 021-086 precedes Task 021-023 and Task 021-026; Task 021-082
  follows Task 021-018 and Task 021-022; Task 021-084 follows Task 021-023 and is switched on by design 047;
  Task 021-083 waits for 022's gate; Task 021-087 waits for feature 041's `AppendStepLogs`.
- Design 047 depends on Task 021-005, Task 021-012, Task 021-017, Task 021-023 and Task 021-085 (Gap 1152); feature 026's
  synchronous routes depend on Task 021-031 and Task 021-032.
- The order and the split between two builders are those of the plan's
  [build slices](design.md#build-slices-2026-11-24).

## Parallel opportunities

Task 021-002/003; Task 021-005/006/007; Task 021-010/013/014; the four consumers Task 021-046..049; the SDK pairs
Task 021-062/063; Studio tasks of different features once their APIs exist.

## Traceability

| FR | Tasks |
|---|---|
| 001–003 | 005, 012, 014, 017, 019, 020 |
| 004–006 | 004, 009, 012, 018, 019, 022, 075 |
| 007–010, 014 | 021, 024, 025, 030 |
| 008 | 015, 023, 026, 028 |
| 009, 016 | 024, 029, 064, 076 |
| 011–013, 015 | 006, 027, 041–044 |
| 017 | 006, 019, 025 |
| 018–020 | 007, 010, 013, 052–054, 079 |
| 021–022 | 011, 035–040, 050, 077, 080 |
| 023–026 | 046–050 |
| 027 | 031–034 |
| 028 | 055–057 |
| 029–030 | 045, 058, 059 |
| 031–033 | 008, 012, 023, 061, 067, 068, 078 |
| 034 | 062, 063 |
| 035 | 020, 030, 034, 051, 054, 059, 070 |
| 036 | 002, 003, 016, 060, 064–066 |
| 001, 005 (2026-11-24) | 085, 088 |
| 003, 008 (2026-11-24) | 084, 086, 087 |
| 033 (2026-11-24) | 083 |
| 037 (2026-11-24) | 082 |
| 038 (2026-11-24) | 081 |
