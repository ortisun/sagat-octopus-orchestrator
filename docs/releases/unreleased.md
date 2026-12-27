---
title: "Changes since 0.2.0, not released yet"
type: reference
area: releases
date: 2026-12-12
summary: "What develop holds that 0.2.0 does not, checked against the code; it becomes the notes of 0.3.0."
---

# Changes since 0.2.0, not released yet

This page lists what `develop` holds that the published 0.2.0 does not. It becomes the notes of 0.3.0 when that release
is cut. It is not a release: 0.3.0 leaves only once the items in
[what blocks the next release](../project/roadmap.md#what-blocks-the-next-release) are closed and the whole stack has
passed on the release commit. No release gate has run on the code described here.

Every statement below was checked against the code of `develop` at `66d051725` on 2026-12-12.

## At a glance

| Area | State | Switch and its default |
|---|---|---|
| Uncertain external effects wait for a person (feature 037) | on, **breaking** | none |
| Every run input is checked against its schema (design 043) | on, **breaking** | `SAGAT_RUN_INPUT_VALIDATION=enforce` |
| Every control plane and engine registers in the instance registry before it serves (feature 018) | on, **breaking** | none |
| Capability calls refused while the instance registry is silent (feature 006) | on, **breaking** | none |
| Tenant broker connections pinned to checked addresses (NATS, Kafka and Redis) | on, **breaking** for NATS SNI, private certificate authorities and Kafka advertised brokers | none |
| Schedules (feature 018) | on | `SAGAT_SCHEDULES_ENABLED=true` |
| Automatic handover of the cron triggers (feature 018) | on | `SAGAT_SCHEDULES_AUTO_HANDOVER=true`, Helm `schedules.autoHandover.enabled: true` |
| Business ids, start delay, signal-with-start and update-with-start (feature 018) | on | none |
| Reset of a run to a point (feature 018) | routes served | reapply `SAGAT_RESET_REAPPLY_ENABLED=false`, cancel of an open source `SAGAT_RESET_CANCEL_SOURCE_ENABLED=false` |
| Batch operations (feature 018) | off | `SAGAT_BATCHES_ENABLED=false` on the control plane (routes) and the engine (jobs) |
| Root collections and loops (feature 014) | on | none |
| Collection operators (design 042) | off | `SAGAT_COLLECTION_OPERATORS_ENABLED=false` |
| Redis Streams as the hint transport (feature 033) | opt-in | `SAGAT_EVENT_TRANSPORT` (NATS when unset and `SAGAT_NATS_URL` is set); Redis callbacks `SAGAT_REDIS_CALLBACKS_ENABLED=false` |
| Rust SDK (feature 034) | new package | none |
| Lake and Iceberg connections (feature 035) | off | `SAGAT_LAKE_ENABLED=false` |
| Step logs (design 041) | storage built, off; protocol 1.7 not offered | `SAGAT_STEP_LOGS_ENABLED=false` |
| Withdrawal of leases no host received (feature 006) | dormant until an operator activates it | `SAGAT_LEASE_WITHDRAWAL=on` |
| Claim and transition cost (design 038) | on, internal | none |

The server still offers worker protocol 1.6, as 0.2.0 did. The six SDKs offer 1.5 by default.

## Breaking changes

1. **Uncertain external effects wait for a person** (feature 037).
   [Details](#uncertain-external-effects-wait-for-a-person-feature-037).
2. **A run input the schema of its version refuses is `422`**, where it used to be accepted (design 043).
   [Details](#every-run-input-is-checked-against-its-schema-design-043).
3. **Every control plane and engine registers in an instance registry and serves only while it lets it**; secrets,
   database credentials and blobs are refused while an engine's heartbeats are late (features 018 and 006).
   [Details](#the-instance-registry-features-018-and-006).
4. **Schedules are on, and the cron triggers are handed over automatically.** `helm upgrade` with the values of 0.2
   fails at render until the handover job has its Secret or is switched off.
   [Details](#the-cron-triggers-are-handed-over-automatically-feature-018-architecture-decision-0091).
5. **NATS connections of a tenant send no SNI and trust only the Mozilla roots.**
   [Details](#security-a-tenants-broker-connection-can-no-longer-be-led-to-the-platforms-own-services).
6. **A namespace's egress policy must allow every broker its Kafka cluster advertises**, not only the bootstrap hosts,
   and a Kafka cluster can no longer be reached at an IPv6 literal.
   [Details](#security-a-tenants-broker-connection-can-no-longer-be-led-to-the-platforms-own-services).
7. **`helm upgrade` fails at render when `nats.url` is set without `nats.credentialsSecret`**: the platform's broker
   must take only clients with credentials. [Details](#security-a-tenants-broker-connection-can-no-longer-be-led-to-the-platforms-own-services).
8. **Croner 5.1.2 changes how stored cron expressions are evaluated.** `SUN-SUN` matches Sundays only.
   Review [cron expressions on upgrade](../runbooks/schedules.md#cron-expressions-on-upgrade) before deploying.

No REST path was removed. 26 were added; 5 of them are only planned in the contract and not served (the step-log
routes of design 041 and the catalog browse of feature 035).

## Breaking (security): no read returns a digest of a payload (feature 016, bugfix Task 016-066, Gap 665)

Two reads returned the unsalted SHA-256 of a payload the platform keeps. A reader could hash guesses (`true`, a date, a
national identifier) and compare, offline, without a trace in the audit. That confirmed values of `pii` and `secret`
outputs and inputs they may not see (severity High, Owner decision 2026-11-26-566). Both now return something that does not depend
on the payload:

- **`GET /runs/{runId}/events`**: `payloadRef` keeps its name and type. Its value is now `journal:<runId>:<seq>`, the
  place of the payload, where it used to be a 64-character hexadecimal digest. It is still `null` for an event that
  carries no payload. Two equal outputs now have different references.
- **Schedules** (every answer that carries a schedule): `action.inputDigest` is gone and `action.hasInput` (boolean)
  says whether the action has an input. The typed schedule action of the six SDKs changes the same way:
  `inputDigest`/`input_digest`/`InputDigest` becomes `hasInput`/`has_input`/`HasInput`. This is a compile-time break,
  made on purpose (see below).

There is no setting that restores the digest. What to do:

- *You tested `payloadRef !== null` to find the events with a payload, or showed it as an opaque label*: nothing
  changes.
- *You passed the event's `seq` to `payload-inspections` or `payload-disclosures`*: nothing changes. The reference now
  names that selector, `{"source": "journal", "sequence": <seq>}`.
- *You compared `payloadRef` values to tell whether two outputs are equal, or hashed an output to check it against
  `payloadRef`*: read the values through `POST /runs/{runId}/payload-disclosures` (with the audiences and the audit of
  feature 016) and compare those. An output you may not disclose is one the platform no longer lets you compare.
- *You compared `inputDigest` across schedule revisions to learn whether the input changed*: a change of input is a new
  revision. Read the input through `input-disclosures` if you may. The SDKs drop the field and do not leave it `null`,
  because `null == null` would silently answer "unchanged".
- *You keep a client of an older release*: it still parses both answers. An older Studio shows the reference where it
  showed a short digest. An older SDK's typed `inputDigest` is empty (`null`, or `""` in Go). **Code that compares it
  between two reads now always finds the two equal**, whatever the input: upgrade the SDK before you rely on such a
  comparison, or remove it. Against an older server, a new SDK and the new
  Studio report `hasInput: true` when the server still sends `inputDigest`, without keeping the value.

Inside the server nothing moves: the digest is still the content address of stored payloads, and no migration runs.

## Keep schedule input when editing a schedule

Upgrade the API before Studio. Editing timing or policies now keeps the saved input
by default. To replace it, select **Replace saved input** and enter the full object.
Entering `{}` deliberately clears the saved fields.

For an API update, send `action.keepInput: true` with `expectedRevision` and omit
`action.input`. Each SDK has an explicit retention option. If the revision is stale,
reopen the schedule. Changing workflow, version selection or nominal time field
requires a replacement. See the [schedule input guide](../runbooks/schedules.md#5-the-input).

## Security: a tenant's audit no longer tells whether an identifier exists in another tenant (Gap 041-028)

What a tenant's audit trail shows changes. A caller who names a run, workflow, namespace, workspace, publication request
or approval request that is not in its tenant (an HTTP read or admission, a worker report, a step-log batch) used to leave
`access.denied.cross_tenant` in its own tenant's trail, with the identifier, only when the identifier existed in another
tenant. `GET /audit` never returned that record, but it was stored in the tenant's part of the trail.

- The caller's tenant now gets `access.denied.not_found` for a missing and a foreign identifier alike: the kind of
  resource, no identifier, a fixed reason, once per actor and kind in five minutes. `GET /audit` returns it, so an
  administrator sees a credential that keeps naming things it cannot reach.
- The detail (the caller's tenant and actor, the identifier, the tenant that owns it) goes to a new platform-scope table,
  `security_audit_records` (migration `20270219000000_platform_security_audit`), which no API reads; operators query it
  with SQL (`docs/runbooks/security-governance.md`). It is bounded: in five minutes at most 100 records per caller and owning tenant, and 1000 per caller's tenant and owning tenant.
- New metrics `cross_tenant_probes_total{resource_type}` and `security_audit_writes_total{outcome}`, and the alert
  `SagatCrossTenantProbing`.
- Records `access.denied.cross_tenant` written before the upgrade stay in `audit_records` and stay hidden from tenants.
  A query or a SIEM rule that looked for that action in `audit_records` should look in `security_audit_records`.

## Editing scripts in the workflow inspector

- Authors can create scripts, edit shared drafts and copy a selected build. Testing and publication
  accept an optional positive `expectedRevision`. A stale revision now returns a conflict. A script
  test reports `draftRevision` when known. Older tests do not establish that a draft was tested.
- Every SDK can replace one root script digest in a local copy, checking its previous digest.
  Builders now refuse node ids outside the workflow schema, including reserved compensation suffixes.
- Apply migrations through `20270221000000` before upgrading the control plane. Drain old grant
  writers before relying on the concurrent demotion fix. Deploy the Studio after the server.
  Keep the additive schema on rollback. The test revision column cannot be dropped while it
  contains evidence. Restore a verified backup if the schema must be reverted.
- Candidate discovery now applies the 1.5 path gate before every limit. No change to negotiated
  protocol versions, worker retry policy or scheduling order.

## Uncertain external effects wait for a person (feature 037)

New decisions follow principle III. Journals written by 0.1 and 0.2 still replay unchanged, and in-flight runs continue
after an in-place upgrade. Only what the engine decides from now on changes:

- An attempt whose outcome is unknown (lost lease, `ATTEMPT_TIMEOUT`, `OUTCOME_UNKNOWN`) waits for review in **any**
  activity. `highRisk` no longer changes this.
- A lookup that answers `not_applied` no longer retries the original. The step waits with `RECONCILIATION_NOT_FINAL`
  until a person settles it.
- `RETRY_STEP` on a step whose outcome is unknown returns `409` with `details.reason` `OUTCOME_UNRESOLVED` for every
  role, administrators included. Use `RESOLVE_STEP` after checking with the provider.
- A compensation is planned only for an effect that succeeded. Defensive compensation of an unknown effect is gone.
- Cancellation and deadlines keep a pending review instead of giving it up. `COMPENSATION_FAILED` waits for independent
  compensations to settle.
- A successful scoped report whose output cannot be stored is kept as `STORAGE_QUOTA_EXCEEDED` instead of
  `RUN_DATA_LIMIT`.

A worker stopped before its in-flight activities end now creates review items. Drain workers before a restart
([scaling runbook](../runbooks/scaling.md#draining-workers-before-a-restart)). Provider qualification for uncertain
effects is not built. See [sagas](../runbooks/sagas.md) and
[Architecture decision 0076](../adr/ADR-0076-compensation-failure-and-uncertain-effects.md).

## Every run input is checked against its schema (design 043)

The input of every run is checked against the `inputSchema` of the version the run pins, before the run is created
([Architecture decision 0090](../adr/ADR-0090-every-run-input-is-checked-against-its-pinned-version-schema-before-the-run-is-created.md),
Owner decision 2026-11-14-2). An input the schema refuses is `422 VALIDATION_FAILED` with `details.reason`
`RUN_INPUT_INVALID`, `details.field` and `details.rule`. The six SDKs expose `field` and `rule` beside `reason`, and the
CLI and the Studio show them.

- An `inputSchema` must stay within a documented subset of JSON Schema. A schema outside it refuses every start of its
  version (`RUN_INPUT_SCHEMA_UNUSABLE`), and publication refuses a new one in `enforce` mode. Run
  `control-plane input-schema-inventory` before the upgrade to list the versions at risk; a superseded version that
  nothing starts any more is only counted, and `--all` lists it too. A document whose schema cannot be checked in time
  (the validator's four permits busy for 5 s) is answered a retryable `503`.
- **Runs in progress can fail** at the step that creates a child (`CHILD_INPUT_INVALID`) or continues
  (`CONTINUATION_INPUT_INVALID`) when that new run's input does not match its version's schema (Owner decision
  2026-11-14-9, an accepted deviation from principle IV).
- Triggers on a version whose schema describes a manual input rather than the event envelope `{event, data}` stop
  starting runs: each refused event is a delivery without a run and an audit record `run.input_refused`.
- Schedule actions whose input the target version refuses are recorded `INPUT_INVALID`, are not retried, and pause the
  schedule when `pauseOnFailure` is set; trigger-now answers `422`.
- `SAGAT_RUN_INPUT_VALIDATION=report` admits refused inputs while callers are fixed. Set it in every manifest **before
  migrating**, then go back to `enforce`. A control plane or engine lists the capability `run-input-validation-v1` only
  in `enforce`. Once every one does, record the requirement with
  `control-plane capability-activate run-input-validation-v1 --operator NAME --expect-live N`: from then on a process
  started in `report` keeps its gate closed. A 0.2.x binary does not register and is not stopped by it, so stop every
  one first. The [runbook](../runbooks/run-input-validation.md) has the steps.

## The instance registry (features 018 and 006)

Every control plane and engine now registers in the instance registry (migration `20270113000000_instance_registry`)
before it serves, announces what its binary can do, and beats every 10 seconds. It serves only while its gate is open:

- If the registry cannot be reached at start, or refuses the process, the process does not serve and asks again every
  second.
- While the gate is closed, every REST call but the liveness probe is `503`, with `details.reason`
  `BINARY_CAPABILITY_MISSING` when the platform requires a capability this binary lacks. `/ready` fails while the gate
  is closed, and also when the last successful beat is more than 30 seconds old. Point readiness alerts at this.
- A heartbeat that fails because the database cannot be reached keeps the process serving. Any other failure that
  lasts longer than 30 seconds (a lock or statement timeout, a permission or function error) closes the gate until a
  beat succeeds.

See [the instance registry runbook](../runbooks/instance-registry.md).

### Capability calls stop while the registry is silent (feature 006)

An engine now serves `ResolveSecrets`, `ResolveDatabase`, `ReadBlob` and `WriteBlob` only while its last successful
heartbeat to the instance registry, or its registration, started at most 25 seconds ago. Past that, and from the start
of the process until its first beat is decided, those calls are answered gRPC `UNAVAILABLE` with
`x-sagat-error: REGISTRY_SILENT` and `retry-after-ms: 1000`; claims, heartbeats and reports keep flowing while the
gate is open. A beat made while an operator's change of requirements is in progress does not renew the window. The refusals
are counted in `worker_capability_calls_refused_total{method, reason="REGISTRY_SILENT"}`.

There is no switch. A worker whose first task needs a secret right after an engine starts can meet the refusal. None
of the six SDKs names this reason, so it reaches the handler as an ordinary `UNAVAILABLE`. See
[the instance registry runbook](../runbooks/instance-registry.md#3-while-it-runs).

## Security: a tenant's broker connection can no longer be led to the platform's own services

This closes Gap 76 of feature 004 for NATS and Kafka (see "What remains" below for what it does not cover).

- NATS connectors and NATS broker destinations now connect only to the addresses the egress check approved. The server
  name is resolved once, the addresses are checked, and the client dials those addresses. It no longer looks the name
  up a second time, where a changed DNS answer could point it at an address nobody checked. It no longer follows the
  other servers a NATS server advertises (`connect_urls`), so a tenant's server cannot send the client to the
  platform's broker. A server name that does not resolve is skipped when another one does; a refused one fails the
  connection.
- TLS to a tenant's NATS server is still verified against the configured host name, but **no SNI is sent**: the NATS
  library takes the TLS name from the address it dials and offers no setting to change it. A tenant NATS endpoint that
  routes connections by SNI no longer works.
- NATS over TLS now trusts the Mozilla root bundle compiled into the engine, as Kafka and Redis already did, instead of
  the operating system's store. A tenant NATS server with a certificate from a private authority added to the engine's
  image no longer verifies. The library still reads the operating system's store on every TLS connection and fails the
  connection if reading it reports an error, although it no longer trusts it.
- A running NATS consumer is checked again on its reconnections (at most once a second) and every minute. The addresses
  it is connected to are judged again, without a DNS lookup, against the namespace's current policy and the platform's
  addresses; then its server names are resolved again. It stops, and the supervisor starts it again with its usual
  pause, when the policy no longer allows its server names or an address it dialled, or when a server now resolves
  elsewhere. A consumer whose connection is lost and cannot be had again within ten attempts also stops.
- The broker guard refuses the platform's own services whatever a namespace's egress policy allows: the database
  (including a host given as `?host=` or `?hostaddr=`), the internal NATS or Redis transport, the OpenBao secret store,
  the object store endpoint and the telemetry collector the engine is configured with. They are refused by host name,
  by literal address (also written inside an IPv6 address, as NAT64 or 6to4), and by every address their names last
  resolved to. The names are looked up every 30 seconds in the background. This applies to NATS and Kafka connectors
  and to NATS, Kafka and Redis broker destinations. A refusal is audited as `egress.denied` with the code
  `NOT_ALLOWLISTED`.
- **Until every one of those names has resolved once**, a broker connection to an address that is not public is
  refused as a retryable network failure, because it may be one of the platform's. A misconfigured platform host name
  that never resolves therefore stops every connection to private addresses: the engine logs the host and sets the
  gauge `connector_guard_platform_hosts_unresolved`.
- A public endpoint the platform shares with other services (a hosted object store, a hosted telemetry collector)
  refuses every tenant broker that resolves to the same address.
- The addresses of the local-use NAT64 prefix `64:ff9b:1::/48` (RFC 8215) are never reached. An IPv6 policy rule
  written for an IPv4 range, such as `::ffff:10.0.0.0/104`, covers nothing: write the IPv4 rule (`10.0.0.0/8`).
- **Every Kafka connection is judged** (Architecture decision 0157). Kafka connectors and Kafka broker destinations
  connect through a relay inside the engine. It judges each broker the client asks for, the bootstrap servers and every
  broker the cluster advertises, and dials only the addresses the guard approved, with no second lookup.
  - **The policy must allow every advertised broker.** A namespace's egress policy must now allow every broker the
    cluster advertises, by name or by address, and not only the bootstrap hosts. A cluster that advertises a host
    outside the policy stops working after the upgrade.
  - **A refusal stops the client.** A consumer stops with "the egress policy of the namespace does not allow a broker
    the Kafka cluster advertises", and a publish fails as denied.
  - **Open connections are judged again every minute.** A policy that narrows takes effect within a minute, and a
    connection idle for five minutes is closed.
  - **No IPv6 literals.** A Kafka cluster can no longer be reached at an IPv6 literal, whether bootstrap or advertised:
    use names.
  - **A new counter.** Refusals are counted by `connector_relay_refusals_total{kind="KAFKA", when}`.
- **DNS lookups of broker names are bounded.** For every broker kind, a DNS answer for a broker's name that takes
  longer than 10 seconds is a retryable network failure.
- **The chart requires NATS credentials.** It refuses to render when `nats.url` is set without
  `nats.credentialsSecret` (a Secret with the key `nats.creds`), because the platform's own broker must take only
  clients with credentials. Create the Secret and set the value before `helm upgrade`; a deployment without NATS
  (`nats.url` empty) is not affected.
- What remains:
  - Addresses the engine is not configured with (the other members of the platform's NATS cluster, a pod behind a
    service) are not known to the guard.
  - SQS destinations are checked by name only.
  - A Kafka broker that never answers is retried with no end, as before.

  Restrict the network of the engine as well. See [the events runbook](../runbooks/events.md).

## Schedules are on by default (feature 018, Owner decision 2026-11-13-8)

Schedules are namespace resources. They can be created, revised, deleted, paused, resumed, triggered on demand and
backfilled under overlap and catch-up policies, and runs record which schedule started them.

`SAGAT_SCHEDULES_ENABLED` defaults to `true` in the control plane and the engine, in the development stack and in the
Helm chart (value `schedules.enabled`). A deployment that sets nothing serves the schedule routes and runs the schedule
pass. **An explicit `SAGAT_SCHEDULES_ENABLED=false` keeps schedules off**, and after the handover of the cron triggers
such an engine is refused at registration: remove the line, or keep it on purpose
([schedules runbook](../runbooks/schedules.md#2-turning-it-on-and-off)).

## The cron triggers are handed over automatically (feature 018, Architecture decision 0091)

The handover of the cron triggers from the legacy cron pass to the schedule pass is automatic
([Architecture decision 0091](../adr/ADR-0091-a-one-shot-job-hands-the-cron-triggers-over-after-a-deployment.md),
Decision 2248). A one-shot job of the deployment (the compose service `schedule-trigger-handover`, the Helm Job named
`<release>-schedule-trigger-handover-<revision>` cut to 52 characters and followed by `-` and 10 hexadecimal digits) runs `control-plane schedule-trigger-handover --auto` as the narrow
role `sagat_handover`. It hands over once the database finds, in three rounds 15 s apart and no sooner than ten minutes
after the job began, that:

- every engine seen in the last ten minutes lists `schedules-v1`;
- the live engines hold still, and there are at least `--min-live` of them;
- no engine below 0.3.0 is seen in the scheduler memberships;
- the reconciliation made no trigger schedule in the last ten minutes;
- a control plane is live;
- no cron trigger lacks its schedule.

The steps are in [the schedules runbook](../runbooks/schedules.md#62-the-handover-step-by-step).

- **How to see that it happened:** `trigger_schedule_handover_mode{mode="AUTOMATIC"}` is 1 in every engine; the log
  line `the cron triggers were handed over to the schedule pass`; `SELECT state, changed_mode, changed_at FROM
  schedule_trigger_handover`; every tenant that had a cron trigger has the audit record `schedule.trigger_handover`.
  While it waits, `trigger_schedule_handover_blocked{reason}` says why
  ([6.3](../runbooks/schedules.md#63-why-a-handover-is-blocked)).
- **It is one-way:** there is no command back, the schema `down` refuses once it happened, and no engine below 0.3.0
  may run after it, because it would ignore a pause.
- **What to do:** give `migrate` `SAGAT_HANDOVER_PASSWORD` (it creates and grants `sagat_handover` at every run and sets
  its login from a SCRAM verifier while the state is `LEGACY`), or create the login once. In Helm put `DATABASE_URL`
  (without the password) and `SAGAT_HANDOVER_PASSWORD` in the Secret `schedules.autoHandover.databaseSecret`. Give
  `migrate` `SAGAT_HANDOVER_MIN_LIVE` (the engine's replicas or the autoscaler's minimum). After the handover, retire
  the role (`--retire-role`, `schedules.autoHandover.retireRole`, `SAGAT_HANDOVER_RETIRE_ROLE`, or
  `ALTER ROLE sagat_handover NOLOGIN PASSWORD NULL`), **then switch the job off**, and only then delete the Secret: a
  later release would otherwise run a job that cannot log in.
- **`helm upgrade` with the values of 0.2 fails at render** with `schedules.autoHandover.databaseSecret is required
  while the automatic handover is on` until that value names the Secret or the job is switched off. A role that may
  create in a schema is refused its grants and its login: on a database first made before PostgreSQL 15 run
  `REVOKE CREATE ON SCHEMA public FROM PUBLIC` first. The schema `down` leaves the role's login to you (Decision 2306).
- **To keep it manual:** `schedules.autoHandover.enabled: false` in Helm, `SAGAT_SCHEDULES_AUTO_HANDOVER=false` in
  compose; then hand over with `--apply`.
- **What is accepted:** an engine binary below the registry release that never registers keeps its legacy pass and
  ignores a pause (Gap 2005). A control plane below 0.3.0 that publishes after the handover loses that trigger's first
  ticks until the reconciliation plans it (Gap 2020). A backfill over ticks the legacy pass started more than seven days
  ago starts a second run (Gap 2021). **An engine with `SAGAT_SCHEDULES_ENABLED=false` holds the handover**, because it
  lists no `schedules-v1`.

## Schedules: the business-id prefix of an action (feature 018)

An action of a schedule may name a business-id prefix with a conflict and a reuse policy. Each run it starts is bound
to `<prefix>-<nominal time>`, and a held id is the recorded decision of the time (`BUSINESS_ID_CONFLICT`, or
`ALREADY_ACTED` naming the holder). A policy with no prefix is `422 SCHEDULE_SPEC_INVALID`. A batch selector by
`businessIdPrefix` selects runs
([schedules runbook](../runbooks/schedules.md#11-the-business-id-of-the-runs-of-a-schedule-fr-018-016)).

## Business ids, start delay and the with-start calls (feature 018)

A run may carry a business id with a conflict and a reuse policy, and
`GET /namespaces/{namespaceId}/business-ids/{businessId}` reads who holds one. `POST /runs/signal-with-start` and
`POST /runs/update-with-start` start a run or reach the one that holds the id. A start may be delayed. These routes are
served with no switch ([business-ids runbook](../runbooks/business-ids.md)).

A start refused `409` because its business id is held (`BUSINESS_ID_IN_USE`, `BUSINESS_ID_REUSE_REJECTED`), and the
decision of a schedule that finds its id held, write the audit action `business_id.conflict` with that closed reason
and never the id ([reading the refusals](../runbooks/business-ids.md#5-reading-the-refusals)).

## Issuers trusted for one tenant each (feature 013, Architecture decision 0158)

`SAGAT_OIDC_TENANT_ISSUERS`, Helm `oidc.tenantIssuers`, lists issuers beside the deployment issuer, each bound to one
tenant. The tenant of their tokens comes from the list, never from a claim. Unset, nothing changes. The API and the engine
need the same list; a 0.2.x process ignores it and refuses those tokens. See
[the control plane runbook](../runbooks/control-plane.md#trust-an-issuer-for-one-tenant).

## Audit: new actions

A consumer of the audit trail that lists the actions it knows meets these new ones: `run.input_refused`,
`business_id.conflict`, `run.reset`, `run.reset_requested`, `run.collection_chain_failed`; the schedule actions
`schedule.created`, `schedule.updated`, `schedule.deleted`, `schedule.paused`, `schedule.resumed`,
`schedule.auto_paused`, `schedule.triggered`, `schedule.backfill_requested`, `schedule.backfill_cancelled` and
`schedule.input_disclosed`; `schedule.trigger_handover`, which the database writes; and, while batch operations are on,
`batch.created`, `batch.cancelled` and `batch.finished`. `crates/domain/src/audit.rs` also names actions of features that
are off or not served (the lake, step logs, capacity).

## Reset of a run to a point (feature 018)

The routes `GET /runs/{runId}/reset-points`, `POST /runs/{runId}/reset-previews`, `GET|POST /runs/{runId}/resets` and
`GET /runs/{runId}/resets/{resetId}` are served with no switch. A reset starts a new run from a point of the source's
journal.

- Points exist only at the root of a run: `run.started` and the completions of root steps, children, collections and
  loops. An event below the root, an unfinished collection or loop, and a set of event kinds such as compensation and
  chain events block every later point, which is refused `422 VALIDATION_FAILED` with `details.reason`
  `RESET_POINT_NOT_ELIGIBLE`. A child run, a run with an origin and a run with chain events cannot be reset
  (`RESET_NOT_SUPPORTED_FOR_SOURCE`).
- Delivering signals and updates again is off (`SAGAT_RESET_REAPPLY_ENABLED=false`; a request for it is
  `RESET_REAPPLY_NOT_AVAILABLE`). Resetting a run that has not ended is off (`SAGAT_RESET_CANCEL_SOURCE_ENABLED=false`;
  `RESET_CANCEL_SOURCE_NOT_AVAILABLE`); without it, such a source is `409` `RESET_SOURCE_NOT_TERMINAL`.

See [the run reset runbook](../runbooks/run-reset.md).

## Batch operations, built and off (feature 018)

Batch jobs that act on a selection of runs (cancel, signal, update, rerun, retry a step, pause, resume, mark for manual
review, repin) are built and off. The routes are mounted when the control plane has `SAGAT_BATCHES_ENABLED=true`; jobs run only on
engines that have it too, so set it on the engines first. When they are on:

- Each item records its outcome in the run's own transaction, after the effect (Owner question 1951, Owner decision
  2026-11-13-2). A crash leaves the effect and the record both or neither, and a cancel of the job or a lease lost after
  the engine looked rolls the effect back
  ([batch runbook](../runbooks/batch-operations.md#1-what-a-job-is-and-what-it-promises)).
- A job whose selection keeps failing waits 5 s, doubling to 5 min, between rounds, survives ten failed rounds in a row,
  and **the eleventh ends it `FAILED` with `failureReason: SELECTION_FAILED`**, about 25 minutes after the first failure.
  Watch `batch_selection_failures_total{outcome}` and the alert `SagatBatchSelectionFailed`
  ([5.1](../runbooks/batch-operations.md#51-a-selection-that-keeps-failing-selection_failed-g2093)).
- A job that has finished, whose `expiresAt` has passed and which ended at least 14 days ago is purged with its items
  by the housekeeping of every engine. The window is at least 14 days (default 30, ceiling 90). `expiresAt` means "not
  removed before", not "removed at" (Owner question 1958 is open). The payload of a `SIGNAL` or `UPDATE` job stays in
  `payloads`, charged to the tenant, until feature 020's registry collects it (Gap 2325). A purge that fails at every
  pass blocks the purge of every other tenant's jobs until it is fixed (Gap 2323); the alert is
  `SagatBatchPurgeFailing` ([6](../runbooks/batch-operations.md#6-how-long-a-job-is-kept-and-how-it-goes)).

## Root collections and loops (feature 014)

`forEach` collections, loops, approval, `switch`, declared Query and Update, and the restricted continue-as-new are
released for root, unnested use. A collection body may start at, or route to, a condition, switch, timer or `waitEvent`
node; such an entry runs in the scheduler and takes no worker lease. A scoped event wait reads the captured `item`,
`index` and local outputs, may use `lookbackMs`, and drains and compensates the collection on an unhandled timeout. An
`iteration_concurrency` policy of zero stops new admission and lets accepted work finish.

| Limit | Value | Source |
|---|---|---|
| `maxItems` of a collection | published 1,000; validation accepts 1 to 10,000 | Owner decisions 2026-11-04-5 and 2026-11-13-1 |
| `maxIterations` of a loop | published 1,000; validation accepts 1 to 10,000 | the same |
| `maxConcurrency` of a collection | 1 to 256, bounded by the tenant's `iteration_concurrency` quota | `crates/domain/src/workflow.rs` |
| Nesting of collections | refused | feature 039 |

The 1,000 values ship without the acceptance run on a separate database host (Task 014-042). Nesting, triggers inside
collection bodies, and children and approvals inside them are not in this release. The ChildRoot capacity guard is
built and has no caller in the binaries. See [workflow primitives](../runbooks/workflow-primitives.md).

## Collection operators, built and off (design 042)

The collection operators are built and stay off until `SAGAT_COLLECTION_OPERATORS_ENABLED=true`. The stream operators of
design 042 are not built.

## Redis Streams (feature 033)

To send the internal `task.ready` and `run.finished` hints through Redis instead of NATS, set
`SAGAT_EVENT_TRANSPORT=redis` and `SAGAT_REDIS_URL`. Optional settings are `SAGAT_REDIS_STREAM` (default
`sagat:v1:events`), `SAGAT_REDIS_STREAM_MAXLEN` (default 100,000) and `SAGAT_REDIS_TIMEOUT_SECS` (default 5). TLS is
required outside development. If `SAGAT_EVENT_TRANSPORT` is unset, the NATS configuration applies as in 0.2, and
setting `SAGAT_REDIS_URL` as well is refused at start; with `nats` or `none` the Redis URL is ignored, and `none`
publishes no hints. PostgreSQL stays the authority and workers
still claim over gRPC. Redis may append a duplicate entry, so deduplicate by `message-id`. Changing the transport is a
cold cutover; mixed NATS and Redis dispatchers are not supported.

Redis callback destinations (`kind: "REDIS"` on broker subscriptions) are off until
`SAGAT_REDIS_CALLBACKS_ENABLED=true` (Helm `redis.callbacksEnabled`). Set it only after every old control plane and
engine is upgraded or stopped. See [events](../runbooks/events.md#redis-streams-v03) and
[Architecture decision 0069](../adr/ADR-0069-redis-streams-share-outbox-and-delivery-authority.md).

## Rust SDK (feature 034)

The Rust SDK is an official SDK: typed REST clients, a Tokio worker host, workflow builders that emit the canonical IR,
and secret, blob, scoped and compensation capabilities. It runs the shared conformance and fault suites with the other
five. See [SDK packaging](../runbooks/sdk-packaging.md) and
[Architecture decision 0070](../adr/ADR-0070-rust-sdk-shares-the-canonical-sdk-contract.md).

## Lake and Iceberg connections, built and off (feature 035)

The lake is off unless `SAGAT_LAKE_ENABLED=true` is set on the control plane and on the process that serves the worker
gRPC. While it is off, publishing a workflow that holds an Iceberg write is refused with `LAKE_DISABLED`. While it is
on, an administrator can save an Iceberg connection (REST catalog over S3-compatible storage), create its OpenBao
secrets in the Studio, and probe it with `sagat.database.lake.probe` on a database runner configured with a `lake`
section.

Writing to a table from a workflow is not usable. The six SDKs nevertheless expose `IcebergWrite` builders; treat them
as experimental. Catalog browsing is in the contract as planned and has no route. See
[the Iceberg connection guide](../guides/iceberg-connections.md) and
[the database runner](../runbooks/database-runner.md).

## Step logs, built and not offered (design 041)

The storage of step logs is in this release, switched off. The server offers worker protocol 1.6 at most. Protocol
1.7, which carries the lines a step writes, is not offered until the server reads the logs a worker sends with its
final report and the routes that read, tail and delete them exist. `SAGAT_STEP_LOGS_ENABLED` is false by default, and
turning it on stores nothing while no session speaks 1.7. The step-log tables and quotas are created and stay empty.
No cost figure is given for capture: the measurement of the built path (Task 041-9) has not run. See
[the step-logs runbook](../runbooks/step-logs.md#9-the-deployment-switch-and-protocol-17).

## Leases no host received can be withdrawn (feature 006, Architecture decision 0098)

- A lease the engine committed and never handed to a host can go back to `READY` with its attempt unspent, recorded as
  the journal event `step.lease_withdrawn`. Nothing changes until the operator records the requirement
  `lease-withdrawal-v1` with `control-plane capability-activate lease-withdrawal-v1 --operator NAME --expect-live N`
  (owner role). The requirement cannot be removed once a journal holds the event. `SAGAT_LEASE_WITHDRAWAL=off` on an
  engine stops new withdrawals by that engine; its leases lapse as before. See
  [the lease withdrawal runbook](../runbooks/lease-withdrawal.md).
- In this release a lease is withdrawn only when the engine never sent it. A host hands a lease back with
  `TASK_NOT_STARTED` only on a session of protocol 1.8, which this server does not offer; below it, a handler that
  raises `TASK_NOT_STARTED` is reported as `WORKER_ERROR`.
- Migrations `20270208000200_lease_withdrawal_floor` and `20270211000150_lease_withdrawal_v2_floor` build partial
  indexes on `run_events` under a `SHARE` lock, so journal writes wait for them. On a large journal build them
  `CONCURRENTLY` first; both migrations use `IF NOT EXISTS` (the recipe is in the runbook, "Before upgrading").
- A release that carries withdrawal without the protocol 1.8 follow-up of
  [Architecture decision 0099](../adr/ADR-0099-a-lease-of-protocol-1-8-is-provisional-until-its-host-acknowledges-it-and-a-provisional-lease-that-expires-is-withdrawn.md)
  cannot be the build that a protocol 1.8 build rolls back to (Gap 006-032).

## Claim and transition cost (design 038)

Worker reports and claims no longer serialise on advisory-lock mutexes. A poll stops at the first candidate the session
cannot take, skips projection loads and rewrites that change nothing, and tries the shared window from a per-session
offset. A test counts the statements, transactions and rows a lease and a completion cost, so that a change cannot
raise them unnoticed. No throughput figure is claimed for this release.

## Dependencies

Advisories in the Rust and npm dependencies were taken or assessed again on 2026-12-12 (Gap 710 of feature 001).
`serde_json` is at 1.0.157, which fixes three of them, in the platform and in the Rust SDK. CI now audits the four lock
files of the Rust SDK. One crate was added: `async-socks5` 0.6.0, the SOCKS5 client the Kafka library uses to reach the
relay (Architecture decision 0157).

## Worker protocol and SDK versions

- The server offers worker protocol **1.6**, as 0.2.0 did. Root work needs at least 1.4, scoped work 1.5, and database
  runners 1.6. `GET /v1/version` reports `workerProtocol.maximum` as `1.6`.
- The six SDKs offer 1.5 by default. Their code for the hand-back of protocol 1.8 is present and never runs against
  this server.
- Workers and clients built with the 0.2.0 SDKs go on working against this server and can be upgraded later. CI plays
  the 60 conformance scenarios of 0.2.0 with its five SDKs. They do not return the new `failureCode` of a run, and their
  builders have no `reapplyOnReset`. They meet the breaking changes above like any client, above all runs in
  `MANUAL_REVIEW` where 0.2.0 retried. See
  [SDK compatibility](../reference/sdk-compatibility.md#the-sdks-of-the-last-release-against-the-server-being-released).
- Package versions on `develop` today: the Rust SDK is 0.3.0; the workspace, the TypeScript, Go, Python, .NET and Java
  SDKs, the Studio and the Helm chart are 0.2.0. They move together to 0.3.0 at the release cut.

## Upgrade

Follow the stopped upgrade of 0.2.0:

1. Back up, and test the upgrade on a restored copy.
2. Stop admissions and every writer.
3. Run the migrations once, as the database owner.
4. Start the execution engines, then the control planes (Owner decision 2026-11-14-3), then workers, readers and the
   Studio.
5. Resume admissions.

Do not run 0.2 and 0.3 engines side by side, and drain workers first. The cases above that name an older engine or
control plane (Gaps 2005 and 2020) describe what goes wrong if one is left running.

### Migrations

46 migrations were added, from `20261221000000` to `20270221000000`, each with a down file. Each runs in one
transaction, none builds an index `CONCURRENTLY`, and none sets `lock_timeout` for its own statements. On a large
database, schedule the migration in the stopped window and time it on the restored copy first. These take locks on the
busiest tables:

| Migration | Table | What it does |
|---|---|---|
| `20261221000000_collection_control_entry` | `collection_iterations` | adds checks validated at once, a full scan |
| `20261223000000_event_lookback_cursor` | `steps` | builds a partial index |
| `20261226000000_capacity_transfer_receipts` | `steps` | builds an index |
| `20261230000200_schedule_run_provenance` | `runs` | adds four columns, three checks, an index and a trigger |
| `20270103000000_business_ids` | `runs` | creates `business_ids`; adds a column, a check, an index and a trigger; recreates the quota trigger |
| `20270104000000_start_delay` | `runs` | adds a column, a check, an index and a trigger |
| `20270106000000_run_reset_sequence` | `runs` | adds a column, a check and a trigger |
| `20270208000200_lease_withdrawal_floor` | `run_events` | builds a partial index (`IF NOT EXISTS`) |
| `20270211000150_lease_withdrawal_v2_floor` | `run_events` | builds a partial index (`IF NOT EXISTS`) |

The four migrations on `runs` hold `ACCESS EXCLUSIVE` on `runs`, which blocks reads as well as writes, from their first
`ADD COLUMN` to their commit, through the validation scans and the index builds. They add each check `NOT VALID` and
validate it in the same transaction, so the scan does not shorten the lock. The comment in `20261230000200` says the check never
takes the long lock of a full scan under an exclusive lock; that is wrong as the migration runs, and merged migrations
are not edited. Two more migrations do the same on `schedules` and on
`operation_update_receipts`. `20270110000000_step_credential_roles` drops and rebuilds the primary key of
`step_database_credentials`.

29 of the 43 down files refuse while data depends on them. The runbooks give the order to follow. A rollback to
0.2.0 loses four things with no refusal: the count of failed selection rounds of a batch job, the least number of
live engines a schedule handover needs, the record that a step log expired or was deleted, and the switch that
turns the step-log limit off. ["What a rollback loses"](../runbooks/control-plane.md#what-a-rollback-loses) says what
to note before you roll back (Owner decision 2026-12-19-1).

`migrate` now refuses a pending migration whose version is below the newest one the database holds. It fails with
`migration <version> is older than the latest applied migration <newest>` and applies nothing. Before, it applied the
older migration after the newer one. An upgrade from 0.2.0 never meets this: every migration of this release sorts
above those of 0.2.0. A database that a branch build migrated can meet it; the
[control plane runbook](../runbooks/control-plane.md) gives the remedy. The one exception is a hotfix migration merged
forward from a release branch: its first line, or its second after `-- no-transaction`, is `-- hotfix: X.Y.Z`, and CI
checks that it is identical to the file at tag `vX.Y.Z` (design 053, Requirement 053-009).

## Not in this release

- Nested collections and the capacity program they need (feature 039).
- The raised ceilings of 10,000 items and iterations, and their acceptance run.
- Flow control (feature 022), elastic scaling (036), the OCSF event standard (040) and workflow as code (044): their
  documents are merged, their code is not.
- Worker protocol 1.7 (step logs) and 1.8 (delivery acknowledgement).
- Iceberg writes, catalog browsing and lake destinations.
- Provider qualification for uncertain effects (feature 037).
