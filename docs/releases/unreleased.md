# Unreleased integration changes

These changes are on the project completion feature branch. This is not a published release.
Final compatibility, fault, canary, performance and workspace gates remain in the feature tasks.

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

## Security: a tenant's broker connection can no longer be led to the platform's own services (G76)

- NATS connectors and NATS broker destinations now connect only to the addresses the egress check approved. The server
  name is resolved once, the addresses are checked, and the client dials those addresses; it no longer looks the name up
  a second time (where a changed DNS answer could point it at a private address nobody checked), and it no longer
  follows the other servers a NATS server advertises (`connect_urls`), so a tenant's server cannot send the client to
  the platform's broker. A server name that does not resolve is skipped when another one does; a refused one fails the
  connection.
- TLS to a tenant's NATS server is still verified against the configured host name, but **no SNI is sent** any more:
  the NATS library takes the TLS name from the address it dials and offers no setting to change it. A tenant NATS
  endpoint that routes connections by SNI no longer works.
- NATS over TLS now trusts the Mozilla root bundle compiled into the engine (as Kafka and Redis already did) instead of
  the operating system's store. A tenant NATS server with a certificate from a private authority added to the engine's
  image no longer verifies. The library still reads the operating system's store on every TLS connection and fails the
  connection if reading it reports an error, although it no longer trusts it.
- A running NATS consumer is checked again through the egress guard on its reconnections (at most once a second, however
  often it reconnects) and every minute. The addresses it is connected to are judged again as they are, without a DNS
  lookup, against the namespace's current policy and the platform's addresses; then its server names are resolved
  again. It stops, and the supervisor starts it again with its usual pause, when the policy no longer allows its server
  names or an address it dialled, or when a server now resolves elsewhere. A server name that stops resolving is not by
  itself a reason to stop, since the addresses in use are still judged. A consumer whose connection is lost and cannot be had again within ten attempts also stops: about
  a second against an address that refuses connections, up to about a minute against one that drops them (each attempt
  may wait the five-second connection timeout).
- The broker guard refuses the platform's own services whatever a namespace's egress policy allows: the database
  (including a host given as `?host=` or `?hostaddr=`), the internal NATS or Redis transport, the OpenBao secret store,
  the object store endpoint and the telemetry collector the engine is configured with. They are refused by host name,
  by literal address (also written inside an IPv6 address, as NAT64 or 6to4), and by every address their names last
  resolved to. The names are looked up every 30 seconds in the background, and each answer replaces the previous one; a
  slow lookup holds no delivery. This applies to NATS and Kafka connectors and to NATS, Kafka and Redis broker
  destinations. A refusal is audited as `egress.denied` with the code `NOT_ALLOWLISTED`.
- **Until every one of those names has resolved once** (up to three seconds at startup, and for as long as a name has
  never resolved), a broker connection to an address that is not public is refused as a retryable network failure,
  because it may be one of the platform's: deliveries are retried and consumers start again later. A name that resolved
  once and later fails keeps its last answer, which stays refused. A misconfigured platform host name that never
  resolves therefore stops every connection to private addresses: the engine logs the host and sets the gauge
  `connector_guard_platform_hosts_unresolved`; fix the configuration.
- A public endpoint the platform shares with other services (a hosted object store, a hosted telemetry collector)
  refuses every tenant broker that resolves to the same address, for as long as the platform is configured with it.
- The addresses of RFC 8215's local-use NAT64 prefix `64:ff9b:1::/48` are never reached, whatever a policy allows. An
  IPv6 policy rule written for an IPv4 range, such as `::ffff:10.0.0.0/104`, covers nothing: an IPv4 address carried in
  an IPv6 one is judged as IPv4, so write the IPv4 rule (`10.0.0.0/8`).
- What remains: addresses the engine is not configured with (the other members of the platform's NATS cluster, a pod
  address behind a service) are not known to the guard. A Kafka client still resolves its bootstrap names again and
  connects to the brokers the cluster advertises, which nobody checks. SQS destinations are checked by name only: the
  HTTP client then resolves the queue host again under the namespace policy, which does not know the platform's
  addresses, and SQS connectors and webhooks use that HTTP client alone. Restrict the network of the engine as well.

## Breaking (security): no read returns a digest of a payload (feature 016, bugfix T016-066, G665)

Two reads returned the unsalted SHA-256 of a payload the platform keeps. A reader could hash guesses (`true`, a date, a
national identifier) and compare, offline, without a trace in the audit. That confirmed values of `pii` and `secret`
outputs and inputs they may not see (severity High, OD-2026-11-26-566). Both now return something that does not depend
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

## Security: a tenant's audit no longer tells whether an identifier exists in another tenant (gap G041-028)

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

## Workers: leases no host received are withdrawn (feature 006, ADR-0098)

- A lease the engine committed and never handed to a host goes back to `READY` with its attempt unspent, recorded as the new
  journal event `step.lease_withdrawn`, once the operator records the requirement `lease-withdrawal-v1` with the new
  generic command `control-plane capability-activate lease-withdrawal-v1 --operator NAME --expect-live N` (owner role).
  Until then nothing changes. The requirement cannot be removed once a journal holds the event; `SAGAT_LEASE_WITHDRAWAL=off`
  on an engine stops new withdrawals. `docs/runbooks/lease-withdrawal.md`.
- Migration `20270208000200_lease_withdrawal_floor` builds a partial index on `run_events` under a SHARE lock (journal
  writes wait for it); on a large journal build it `CONCURRENTLY` first (the recipe is in the runbook, "Before upgrading").
- The six SDKs hand a lease they will not run back with `TASK_NOT_STARTED` only on a session of worker protocol 1.8 or
  later; below it, as before, the lease lapses. A handler that raises `TASK_NOT_STARTED` is reported as `WORKER_ERROR`.
- A release that carries this without its follow-up (the requests of ADR-0099, decision D006-090) cannot be the build a
  protocol 1.8 build rolls back to (gap G006-032).

## Breaking: every run input is checked against its version's schema (design 043)

From 0.3.0 the input of every run is checked against the `inputSchema` of the version the run pins, before the run is
created (ADR-0090, OD-2026-11-14-2). An input the schema refuses is `422 VALIDATION_FAILED` with `details.reason`
`RUN_INPUT_INVALID`, `details.field` and `details.rule`, where it used to be accepted. The six SDKs expose `field` and
`rule` beside `reason`, and the CLI and the Studio show them.

- An `inputSchema` must stay within a documented subset of JSON Schema. A schema outside it refuses every start of its
  version (`RUN_INPUT_SCHEMA_UNUSABLE`), and publication refuses a new one in `enforce` mode. Run
  `control-plane input-schema-inventory` before the upgrade to list the versions at risk; a superseded version that
  nothing starts any more is only counted, and `--all` lists it too. A document whose schema cannot be pre-checked now
  (the validator's four permits busy for 5 s) is answered a retryable `503`.
- **Runs in progress can fail** at the step that creates a child (`CHILD_INPUT_INVALID`) or continues
  (`CONTINUATION_INPUT_INVALID`) when that new run's input does not match its version's schema (OD-2026-11-14-9, an
  accepted deviation from constitution principle IV).
- Triggers on a version whose schema describes a manual input rather than the event envelope `{event, data}` stop
  starting runs: each refused event is a delivery without a run and an audit record `run.input_refused`.
- Schedule actions whose input the target version refuses are recorded `INPUT_INVALID`, are not retried, and pause the
  schedule when `pauseOnFailure` is set; trigger-now answers `422`.
- `SAGAT_RUN_INPUT_VALIDATION=report` admits refused inputs while callers are fixed; set it in every manifest **before
  migrating**, then go back to `enforce` and record the requirement `run-input-validation-v1`. The
  [runbook](../runbooks/run-input-validation.md) has the steps.

## Breaking: uncertain external effects wait for a person (feature 037)

New decisions follow Constitution 2.0.0, principle III. Journals written by v0.1 and v0.2 still
replay unchanged, and in-flight runs continue after an in-place upgrade. Only what the engine
decides from now on changes:

- An attempt whose outcome is unknown (lost lease, `ATTEMPT_TIMEOUT`, `OUTCOME_UNKNOWN`) waits for
  review in **any** activity. `highRisk` no longer changes this behavior.
- A lookup that answers `not_applied` no longer retries the original. The step waits with
  `RECONCILIATION_NOT_FINAL` until a person settles it.
- `RETRY_STEP` on a step whose outcome is unknown returns 409 with `details.reason`
  `OUTCOME_UNRESOLVED` for every role, administrators included. Use `RESOLVE_STEP` after checking
  with the provider.
- A compensation is planned only for an effect that succeeded. Defensive compensation of an
  unknown effect is gone; provider qualification for it is future work (US04).
- Cancellation and deadlines keep a pending review instead of giving it up.
  `COMPENSATION_FAILED` waits for independent compensations to settle.
- A successful scoped report whose output cannot be stored is kept as `STORAGE_QUOTA_EXCEEDED`
  instead of `RUN_DATA_LIMIT`.

Workers that are stopped before their in-flight activities end now create review items. Drain
workers before a restart ([scaling runbook](../runbooks/scaling.md#draining-workers-before-a-restart)).

## Schedules are on by default (feature 018, OD-2026-11-13-8)

`SAGAT_SCHEDULES_ENABLED` now defaults to `true` in the control plane and the engine (and in the development stack and the Helm chart, value
`schedules.enabled`): a deployment that sets nothing serves the schedule routes and runs the schedule pass. Upgrade in this order: migrate, then
the execution engines, then the control planes (OD-2026-11-14-3). **An explicit `SAGAT_SCHEDULES_ENABLED=false` kept from 0.2 keeps schedules off**,
and after the handover of the cron triggers such an engine is refused at registration: remove the line, or keep it on purpose
([schedules runbook](../runbooks/schedules.md#2-turning-it-on-and-off)). Batch operations and the two reset switches stay off by default.

## The cron triggers are handed over automatically after a deployment (feature 018, ADR-0091, D2248)

**The handover of the cron triggers from the legacy cron pass to the schedule pass is automatic.** A one-shot job of the deployment (the compose
service `schedule-trigger-handover`, the Helm Job `<release>-schedule-trigger-handover-<revision>`) runs `control-plane schedule-trigger-handover
--auto` as the narrow role `sagat_handover` and hands over once the database finds, in three rounds 15 s apart and no sooner than ten minutes after
the job began, that every engine seen in the last ten minutes lists `schedules-v1`, the live engines hold still (at least `--min-live`), no engine
below 0.3.0 is seen in the scheduler memberships, the reconciliation made no trigger schedule in the last ten minutes, a control plane is live and no
cron trigger lacks its schedule ([schedules runbook](../runbooks/schedules.md#62-the-handover-step-by-step)).

- **How to see that it happened:** `trigger_schedule_handover_mode{mode="AUTOMATIC"}` is 1 in every engine; the log line `the cron triggers were
  handed over to the schedule pass` (mode, epoch, engines, the count of tenants); `SELECT state, changed_mode, changed_at FROM
  schedule_trigger_handover`; every tenant that had a cron trigger has the audit record `schedule.trigger_handover`. While it waits,
  `trigger_schedule_handover_blocked{reason}` says why ([6.3](../runbooks/schedules.md#63-why-a-handover-is-blocked)).
- **It is one-way:** there is no command back, the schema `down` refuses once it happened, and no engine below 0.3.0 may run after it (it would
  ignore a pause).
- **What to do:** give `migrate` `SAGAT_HANDOVER_PASSWORD` (it creates and grants `sagat_handover` at every run and sets its login from a SCRAM
  verifier while the state is `LEGACY`), or create the login once; in Helm put `DATABASE_URL` (without the password) and `SAGAT_HANDOVER_PASSWORD`
  in the Secret `schedules.autoHandover.databaseSecret`. After the handover retire the role (`--retire-role`, `schedules.autoHandover.retireRole`,
  `SAGAT_HANDOVER_RETIRE_ROLE`, or `ALTER ROLE sagat_handover NOLOGIN PASSWORD NULL`), **then switch the job off
  (`schedules.autoHandover.enabled: false`, `SAGAT_SCHEDULES_AUTO_HANDOVER=false`)**, and only then delete the Secret: a later release would
  otherwise run a job that cannot log in. Give `migrate` `SAGAT_HANDOVER_MIN_LIVE` (the engine's replicas or the autoscaler's minimum), the
  floor the job counts live engines with.
- **`helm upgrade` with the values of 0.2 fails at render** until `schedules.autoHandover.databaseSecret` names the Secret or the job is
  switched off: the job is on by default and the chart requires its Secret (fail-closed; architecture review of 2026-11-15, m6). A role
  that may create in a schema is refused its grants and its login: on a database first made before PostgreSQL 15 run
  `REVOKE CREATE ON SCHEMA public FROM PUBLIC` first (security review of 2026-11-15). The schema `down` of the release leaves the role's
  login to you (`ALTER ROLE sagat_handover NOLOGIN PASSWORD NULL`, D2306).
- **To keep it manual:** `schedules.autoHandover.enabled: false` (or `schedules.autoHandover: false`) in Helm, `SAGAT_SCHEDULES_AUTO_HANDOVER=false`
  in compose; then hand over with `--apply` as before.
- **What is accepted:** an engine binary below the registry release that never registers keeps its legacy pass and ignores a pause (G2005); a
  control plane below 0.3.0 that publishes after the handover loses that trigger's first ticks until the reconciliation plans it (G2020); a backfill
  over ticks the legacy pass started more than seven days ago starts a second run (G2021). **An engine with `SAGAT_SCHEDULES_ENABLED=false` holds the
  handover** (it lists no `schedules-v1`).

## Schedules: the business-id prefix of an action (feature 018)

An action of a schedule may name a business-id prefix with a conflict and a reuse policy; each run it starts is bound to `<prefix>-<nominal time>`, and a
held id is the recorded decision of the time (`BUSINESS_ID_CONFLICT`, or `ALREADY_ACTED` naming the holder). A batch selector by `businessIdPrefix` selects runs.
Two things change for an operator: **upgrade the execution engines before the first schedule with a prefix is written** (an older engine fires it with no
business id and says nothing: [schedules runbook](../runbooks/schedules.md#11-the-business-id-of-the-runs-of-a-schedule-fr-018-016)), and **a policy with no prefix is now
a `422 SCHEDULE_SPEC_INVALID`** where it was accepted and dropped. Schedules that waited under a `remainingActions` limit for a manual action and were left with no next
time by an older build are not repaired by the upgrade: pause and resume them (G2092).

## Audit: business-id conflicts (feature 018)

A start refused `409` because its business id is held (`BUSINESS_ID_IN_USE`, `BUSINESS_ID_REUSE_REJECTED`), and the decision of a schedule
that finds its id held, now write the audit action `business_id.conflict` with that closed reason and never the id
([business-ids runbook](../runbooks/business-ids.md#5-reading-the-refusals)). A consumer of the audit trail that lists the actions it knows
meets one more.

## Batch operations: the effect on a run and the record of its item are one transaction (feature 018)

Each item of a batch job now records its outcome in the run's own transaction, after the effect (O1951, OD-2026-11-13-2): a crash
leaves the effect and the record both or neither, and a cancel of the job or a lease lost after the engine looked rolls the
effect back instead of letting one more through ([batch runbook](../runbooks/batch-operations.md#1-what-a-job-is-and-what-it-promises)).
An engine of this version still records an effect that an older engine applied without its record. Upgrade every engine before a
cancel of a job is relied on to stop an item in flight: an older engine keeps the two transactions.

## Batch operations: a selection that keeps failing ends the job (feature 018)

A batch job whose selection round fails (a statement over its ten-second timeout on a selector that reaches most of a namespace, a deadlock, a
persistent database error) used to be tried again at every poll, for ever, with nothing to tell the person who made it. The failure is now counted
in the job (`batch_jobs.selection_failures`, migration `20270116000000_batch_selection_failures`): the job waits 5 s, doubling to 5 min, between rounds,
survives ten failed rounds in a row, and **the eleventh ends it `FAILED` with `failureReason: SELECTION_FAILED`**, about 25 minutes after the first
failure. A round that picks resets the count. Nothing changes in the API (the reason was in the contract), and the read of a job gains no field. For an
operator: **apply the migration before the engines that count** (an older engine keeps retrying as before; during a rolling deploy a job that is still selecting can
fail up to ten rounds early, because an older engine does not reset the count), watch `batch_selection_failures_total{outcome}` and the new alert
`SagatBatchSelectionFailed`, which fires when a job ended this way and is not silenced by other jobs running (a burst of them means the database, not the selectors;
[batch runbook](../runbooks/batch-operations.md#51-a-selection-that-keeps-failing-selection_failed-g2093)), and know that the `down` of the migration refuses only while a job
that is still selecting has failed rounds on record. A cancel now brings the slot of the job back to the database's clock (a service whose clock ran ahead made a cancel wait),
and the error of a selection round is logged as its SQLSTATE and not as text.

## Batch operations: finished jobs and their items are purged after their retention (feature 018)

Until now nothing removed a batch job or its items: the plan, the migration and the runbook said they were kept for 30 days (at most 90), `expiresAt` was
stamped on every job and nothing acted on it, so `batch_jobs` and `batch_items` only grew (G2317). The migration `20270119000000_batch_purge` adds one bounded
database function, `batch_jobs_purge`, which the housekeeping of every engine now calls: a job that has **finished** (`COMPLETED`, `CANCELLED`, `FAILED`), whose
`expiresAt` has passed and which ended **at least 14 days ago** goes with its items; a job that has not finished, or is inside its window, never does. The service
now stamps a window of at least 14 days (it was one day, and nothing used it; the default stays 30 and the ceiling 90). A purged job answers `404` like an id that never
existed. `expiresAt` means "not removed before", not "removed at": a job that ended after its own window is kept for 14 days after it ended, so it outlives its window and, for a
90-day job that ends late, the 90 days (an owner question, O1958, is pending). **What a purge does not remove is the payload of a `SIGNAL` or `UPDATE` job**: it stays in `payloads`
and stays charged to the tenant, until feature 020's registry collects it (G2325); the job's own selector and reason are given back. There is no new route, setting, SDK surface or OpenAPI change. For an operator: **apply the migration before the engines that purge** (an engine with the
purge against an older schema warns `could not purge batch jobs` with `sqlstate=42883` and counts `batch_purge_failures_total`, and nothing else is affected);
**the first housekeeping pass after the upgrade removes the whole backlog** of jobs that ended more than their window ago (up to about 100,000 rows a pass, in calls
of at most 5,000 rows), so expect `batch_purged_total{kind}` to climb and `batch_items` to shrink over several passes (a pass calls the function again while a call used its bounds, up to 100 calls or 20 seconds);
the new alert `SagatBatchPurgeFailing` fires when a call failed in the last hour, and a failure at every pass means the job with the oldest window cannot be removed and **blocks the purge of every other
tenant's jobs** until it is fixed (runbook section 6.1, G2323); the index the function reads takes a short `SHARE`
lock on `batch_jobs` while it is built (build it `CONCURRENTLY` first on a large table: the migration finds it, the runbook has the recipe); the rollback drops the function and the index and loses no job
([batch runbook](../runbooks/batch-operations.md#6-how-long-a-job-is-kept-and-how-it-goes)).

## Breaking: event detail values require an explicit reveal

`getInboxEvent` omits `data` by default. `getConnectorDeadLetter` omits `body` and `headers` by
default. Their structural metadata remains available to authorized event readers.
`listConnectorDeadLetters` never returns body or header values.

Detail values require `reveal=pii`, `event:read`, current `payload:read-internal`, and a payload
reveal grant in that namespace. Admin also needs an explicit grant. Every successful reveal is
audited before values are returned; responses are private and non-cacheable. Clients must handle
the absent value fields and must not treat a saved grant as a broader role permission.

See [the events runbook](../runbooks/events.md) and
[payload classification](../runbooks/payload-classification.md).

## Classified workflow values

New workflow versions pin classification interpretation rules 1. Existing versions remain at
rules 0 and disclose no values through the new endpoint. Values use the pinned carrier's schema;
`secret` is never disclosed. Workflow input, workflow result and eligible journal outputs use the
explicit payload disclosure operation; existing structural inspection retains its purpose.

## Combined worker protocol

The integrated protocol is 1.6: scoped identity was introduced in 1.5 and managed database
capabilities in 1.6. Ordinary workers retain the documented feature gates. Do not reuse the
standalone unreleased 017 migration numbering against an existing integration database; preserve
backups and follow ADR-0036's checksum refusal policy.

## Step logs: built, and not offered yet

The storage of step logs (design 041) is in this release, switched off. The server offers worker protocol 1.6 at most:
1.7, which carries the lines a step writes, is not offered until the server reads the logs a worker sends with its final
report and the routes that read, tail and delete them exist. `SAGAT_STEP_LOGS_ENABLED` is false by default, and turning
it on stores nothing while no session speaks 1.7. `GET /v1/version` reports `workerProtocol.maximum` as `1.6`. The step-log
tables and quotas are created and stay empty. No cost figure is given for capture: the measurement of the built path
(task T041-9) has not run.
