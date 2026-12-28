---
title: "Data model — feature 018"
type: record
area: specs
date: 2026-10-27
---

# Data model — feature 018

Proposed; nothing here exists. Every table is keyed by `tenant_id` first, carries `namespace_id`,
and references other tenant rows through composite foreign keys `(tenant_id, …)` as the existing
schema does (`crates/infra-postgres/migrations/20261009000100_execution.up.sql`). Times are
`timestamptz` written from the database clock. "Runtime role" is `sagat_app`. Variable-size columns
are classified in `crates/infra-postgres/storage-classification.json` (ADR-0027): `content`
(customer-controlled, charged to `tenant_content_bytes`), `protected_system` (bounded, closed shapes).

## 1. States and transitions

### Schedule

```text
            create                 pause(note)                  delete
   (none) ─────────▶ ACTIVE ◀──────────────────────▶ PAUSED ──────────────▶ DELETED (tombstone)
                       │  resume(note)                 ▲
                       │  authority revoked / failure  │
                       └───────────────────────────────┘  (system note, audit schedule.auto_paused)
   remainingActions = 0 ⇒ ACTIVE but no next action ("exhausted"); an update raising it re-arms.
```

`TRIGGER`-origin schedules are created and deleted by publication, never by the schedule API.

### Schedule action (one per tenant, schedule, nominal time)

| Outcome | Terminal | Run | Meaning |
| --- | --- | --- | --- |
| `STARTED` | yes | yes | Run admitted in the action's transaction. |
| `BUFFERED` | no → `STARTED`, `MISSED_CATCHUP_WINDOW`, `DROPPED_DELETED` | later | Waiting for tracked runs (BUFFER_ONE/ALL, CANCEL_OTHER). |
| `SKIPPED_OVERLAP` | yes | no | `SKIP` with an open run, or tracking limit. |
| `DROPPED_BUFFER_FULL`, `DROPPED_DELETED` | yes | no | Buffer full; schedule deleted while buffered. |
| `COALESCED` | yes | no | Catch-up mode `ONE` acted on an earlier missed time. |
| `MISSED_CATCHUP_WINDOW` | yes | no | Recorded once per recovery as a summary (count, first, last). |
| `ALREADY_ACTED` | yes | existing | A backfill or a replayed key found an existing action/run, or (D2173) the open run that holds the action's business id answered it under `USE_EXISTING` (reason `BUSINESS_ID_IN_USE`, `run_id` the holder). |
| `AUTHORITY_REVOKED` | yes | no | Authorizing subject lost `run:start`; schedule paused. |
| `BUSINESS_ID_CONFLICT` | yes | no | The business id of the action (`<prefix>-<nominal time>`) was held by an open execution under `FAIL` (reason `BUSINESS_ID_IN_USE`), or remembered by a closed one that the reuse policy refuses (reason `BUSINESS_ID_REUSE_REJECTED`) (D2173). The time is acted on: no retry, no remaining action used, no pause. |

An owed time whose admission was refused has **no** action row: the schedule keeps `next_action_at`
and sets `retry_at` (plan transaction 4).

### Backfill

`PENDING → RUNNING → COMPLETED | CANCELLED`; cursor = last nominal time processed.

### Business-id binding

```text
(absent) ──start──▶ bound(open holder) ──holder terminal (observed, not written)──▶ bound(closed)
bound(closed) ──start allowed by reuse policy──▶ bound(new holder)
bound(closed, finished_at + window < now) ──purge──▶ (absent)
```

A chain holder is open until its chain has a final outcome; the binding stores the chain's initial
run id (the chain id, `execution_chains_initial_run_fk`).

### Delayed run

`WAITING (startDelayedUntil set, no step released) ──release──▶ RUNNING`, or, with 022 run-level
concurrency, `──release──▶ WAITING/CONCURRENCY` when the release enqueues it (022 FR-022-018); `cancel` ⇒
`CANCELLED`, deadline ⇒ `TIMED_OUT`. Journal: `run.started`, `run.start_delayed{until}`,
`run.start_released`. Instants follow 028's time classes (`workflow_due` for `start_delayed_until`).

### Batch job and item

```text
job:  SELECTING ──▶ RUNNING ──▶ COMPLETED
         │             │──cancel──▶ CANCELLING ──▶ CANCELLED
         └────────────┴──authority revoked / invariant──▶ FAILED
item: PENDING ──▶ SUCCEEDED | SKIPPED(reason) | FAILED(code) | CANCELLED
      PENDING ⇄ DEFERRED (quota, rate, lock wait; bounded attempts, then FAILED)
```

### Reset

```text
REQUIRE_TERMINAL:  (request) ──one transaction──▶ CREATED(new run)
CANCEL_SOURCE:     (request) ──cancel source + row──▶ PENDING_SOURCE ──source terminal, still eligible──▶ CREATED
                                                                     └──not eligible / no free 022 permit / purged──▶ FAILED(reason)
```

The source run never changes state because of a reset other than the ordinary cancellation that
`CANCEL_SOURCE` requests.

## 2. Tables

### `schedules`

| Column | Type | Notes |
| --- | --- | --- |
| `tenant_id`, `namespace_id`, `id` | uuid | PK `(tenant_id, id)`; `id` UUIDv7; FK namespace. |
| `name` | text | 1..128 `[a-z0-9][a-z0-9-]*`; unique `(tenant_id, namespace_id, name)` where `state <> 'DELETED'`. Content (customer text). |
| `origin` | text | `API` or `TRIGGER`. |
| `trigger_id` | uuid null | `TRIGGER` only; unique; FK `workflow_triggers(id)` with `ON DELETE` handled by publication in the same transaction. |
| `state` | text | `ACTIVE`, `PAUSED`, `DELETED`. |
| `head_revision` | int | FK `(tenant_id, id, head_revision)` → `schedule_revisions`, deferred. |
| `state_version` | bigint | CAS for every mutation. |
| `note` | text null | ≤ 512 chars; content. `note_by`, `note_at`. |
| `authorized_by` | text | Subject (≤ 255); protected (bounded identity). |
| `remaining_actions` | int null | 0..1,000,000. |
| `next_action_at`, `next_actual_at`, `retry_at`, `next_wake_at` | timestamptz null | `next_wake_at = least(next_actual_at, retry_at, recheck_at)`. |
| `tracked_runs` | uuid[] | ≤ 1,000 entries; protected (UUIDs). |
| `buffered` | int | Count of `BUFFERED` actions. |
| `counters` | jsonb | Closed object of non-negative integers per outcome; protected (generated schema). |
| `shard` | smallint | Generated `run_shard(id)` (ADR-0020 function). |
| `created_at`, `updated_at`, `deleted_at` | timestamptz | |
| `reconciled_at` | timestamptz null | *As built (T018-082, ADR-0091).* Set by the reconciliation pass when it makes, revives, respecifies, resumes or removes a `TRIGGER` schedule, never by a publication (D2243, D2258); the automatic handover is blocked (`RECONCILIATION_RECENT`) while a row has it within the horizon. Partial index `schedules_reconciled_at_idx (reconciled_at) WHERE reconciled_at IS NOT NULL`. |

Indexes: `(shard, next_wake_at) WHERE state = 'ACTIVE'` (the pass's due scan, bounded by `now()` per
ADR-0020 decision 4); `(tenant_id, namespace_id, name)`.

### `schedule_revisions` (immutable)

`(tenant_id, schedule_id, revision)` PK; `spec jsonb` (closed schema of
`contracts/schedule-spec.schema.json`, content), `policies jsonb` (closed, protected), `action jsonb`
(workflow id, version policy, business-id prefix and policies, `nominalTimeField`, run timeout;
content because of the prefix), `input_digest bytea` → `payloads (tenant_id, digest)` (the input is a
content-addressed payload charged once per stored row), `actor`, `request_id`, `created_at`. ALWAYS
trigger refuses `UPDATE`/`DELETE` except retention purge of revisions no action references.

### `schedule_actions`

`(tenant_id, schedule_id, origin, nominal_at)` PK; `origin` (`SPEC` for scheduled and backfill
actions, which share the spec's nominal times; `MANUAL` for trigger-now, nominal time from
`clock_timestamp()` in microseconds, D1035); `kind` (`SCHEDULED`, `TRIGGERED`, `BACKFILL`),
`revision`, `outcome`, `reason` (closed code), `actual_at`, `decided_at`, `run_id uuid null` (FK runs),
`backfill_id uuid null`, `summary_count int null`, `summary_last_at timestamptz null` (for
`MISSED_CATCHUP_WINDOW`/`COALESCED` summaries). Protected (closed codes, ids, times). Index
`(tenant_id, schedule_id, decided_at DESC)` for recent actions; `(tenant_id, schedule_id) WHERE outcome
= 'BUFFERED'` ordered by `nominal_at`. Retention: keep the last 1,000 per schedule or 30 days (hard
10,000); `BUFFERED` rows are never purged.

### `schedule_backfills`

`(tenant_id, schedule_id, id)` PK; `range_start`, `range_end`, `cursor_at`, `overlap`, `state`,
`requested_by`, `request_id`, counters (closed jsonb), `created_at`, `finished_at`. Protected.
Unique open backfill count enforced by the namespace and per-schedule ceilings.

### `schedule_obligations`

`(tenant_id, schedule_id, nominal_at, run_id)` PK; `kind` (`CANCEL_RUN`), `state` (`PENDING`, `DONE`),
`idempotency_key`, `created_at`, `done_at`. Protected. Index `(tenant_id) WHERE state = 'PENDING'`.

### `business_ids`

| Column | Type | Notes |
| --- | --- | --- |
| `tenant_id`, `namespace_id`, `business_id` | uuid, uuid, text | PK `(tenant_id, namespace_id, business_id)`; `business_id` 1..200 visible ASCII (`CHECK`); **content** (caller text). |
| `execution_id` | uuid | Holder run id, or chain id (= initial run id); FK runs. |
| `workflow_id` | uuid | For display; FK workflows. |
| `bound_at` | timestamptz | |
| `reuse_window_s` | integer | Effective window frozen at binding (≤ 31,622,400). |

The holder's status and `finished_at` are read from `runs` / `execution_chains`, never copied, so no
run-driven transition writes this table. Purge (bounded batches, maintenance): rows whose holder is
terminal and `finished_at + reuse_window_s < now()`. Erasure (feature 020) of a holder deletes its
binding rows in the erasure transaction; the id then becomes free early, and the erasure report says so.

### Additive `runs` columns (all nullable)

`business_id text` (copy for listing and filter; index `(tenant_id, namespace_id, business_id
text_pattern_ops)`), `start_delayed_until timestamptz` (partial index `(run_shard(id),
start_delayed_until) WHERE start_delayed_until IS NOT NULL AND status = 'WAITING'`), `schedule_id uuid`,
`schedule_nominal_at timestamptz`, `schedule_action_kind text`, `schedule_revision int` (index
`(tenant_id, schedule_id, created_at)`), `reset_sequence bigint` (non-null only with `rerun_of`;
`CHECK (reset_sequence IS NULL OR rerun_of IS NOT NULL)`). `business_id` is content (customer text,
subject to 020 erasure); the others are protected. Existing rows keep nulls; no backfill. The
immutability trigger refuses every change of these columns after insert except `business_id → NULL`
in the statement that sets `archive_state = 'ERASED'` (feature 020's erasure path).

### `schedule_trigger_handover` (singleton)

One row: `state` (`LEGACY`, `HANDED_OVER`), `changed_by`, `changed_at`; protected; changed only by the
audited operator command, which is an activation of the instance-capability registry below: it requires
`schedules-v1` from every live `EXECUTION_ENGINE` instance and records that requirement in the same
transaction.

*As built (T018-060, T018-061, migration `20270114000000_trigger_handover`; D2033 to D2045).* The row also holds `changed_db_role` (the `session_user` of the
operator's session). It changes only through `schedule_trigger_handover_complete(actor)`, a definer function the runtime role cannot execute, which refuses unless
`schedules-v1` is recorded for the engines and never moves a handed-over row back (a guard, `ENABLE ALWAYS`); `schedule_trigger_handover_census()` is the owner's read
of the live engines. There is no tenant audit record (the registry's `platform_requirement_history` row of the same transaction is the evidence, D2042). A
`TRIGGER` schedule is named `trigger-<hex of the trigger id>`, authorised by `system:engine`, and is not counted by the `schedules` quota (D2034).

*As built (T018-082, migration `20270117000000_trigger_handover_automatic`; ADR-0091, D2286 to D2294).* The handover is made by a one-shot job of the
deployment (`schedule-trigger-handover --auto`, as the role `sagat_handover`) or by the operator's command. The row gains `changed_mode` (`OPERATOR` or
`AUTOMATIC`; CHECK `schedule_trigger_handover_mode_valid`; the migration backfills `OPERATOR` on a row already handed over) and `changed_epoch bigint` (the
requirement epoch of the handover, which keys the census copy and the tenant set). Both are null exactly while the state is `LEGACY`
(`schedule_trigger_handover_mode_consistent`, `schedule_trigger_handover_epoch_consistent`). The job's actor is `system:handover-job:<run id>`. Both
paths write the row, the census copy and the tenant set through one internal function, `schedule_trigger_handover_record`, in the activation's
transaction. Deployment-level, no tenant column (the tenant set names tenants). Unlike the first build (D2042 above), a handover now has one
tenant audit record (`schedule.trigger_handover`) per tenant of the set, written after the commit by `schedule_trigger_handover_audit`, which sets
`audited_at` (OD-2026-11-14-7).

| Table | Columns | Notes |
| --- | --- | --- |
| `schedule_trigger_handover_census` | `epoch bigint`, `instance_id uuid` (PK `(epoch, instance_id)`), `kind` (`CONTROL_PLANE`, `EXECUTION_ENGINE`), `binary_version text` (1..64), `started_at`, `last_seen` | Every serving instance seen within the horizon when the handover was made, copied whole (more than 1,000 is refused). Append-only: `UPDATE`, `DELETE` and `TRUNCATE` refused by `ENABLE ALWAYS` triggers. Owner-only. |
| `schedule_trigger_handover_tenants` | `epoch bigint`, `tenant_id uuid` (PK `(epoch, tenant_id)`), `audit_id uuid` unique, `audited_at timestamptz null` | One row per tenant with a cron trigger when the handover was made, with a random audit id drawn there (D2253). A row changes once, when its audit record is written (`audited_at` set); `DELETE` and `TRUNCATE` refused. Owner-only, so the runtime role cannot read an audit id. |
| `schedule_trigger_handover_attempts` | `run_id uuid` PK (the Job's UID in Helm, drawn at start in compose), `first_round_at`, `deadline`, `horizon interval`, `stable_wanted int`, `min_live int`, `stable_count int` (default 0), `stable_set uuid[] null`, `last_stable_at null`, `last_round_at`, `last_reason text null`, `reason_count int` (default 0), `rounds bigint` (default 0) | One row per run of the job. CHECKs: horizon 10 min to 1 h, `stable_wanted` 3..1000, `min_live` 1..1000, `deadline` at most 24 h after `first_round_at`, `stable_set` at most 1,000 ids, `last_reason` in the closed set `schedule_trigger_handover_reasons()` (twelve codes). Index `(last_round_at DESC)`. Written only by the round and note functions (`SECURITY DEFINER`); rows of runs a week old are deleted by a round, sixteen at a time (D2287); a new run is refused while sixteen others are before their deadline and not stopped (D2292). The engines read it for their gauges. |
| `schedule_trigger_handover_floor` | singleton (`only_row boolean` PK, `CHECK (only_row)`), `min_live int` (1..1000), `set_by text` (1..128), `set_at` | The owner's floor of the live engines, written by `migrate` from `SAGAT_HANDOVER_MIN_LIVE` through `schedule_trigger_handover_set_floor`; the round and the wrapper count with the greater of the run's `min_live` and this (D2291). Owner-only. |
| `schedule_trigger_handover_retirement` | singleton (`only_row boolean` PK), `retired_by text` (1..128), `retired_at` | Who retired the role `sagat_handover`, and when; `migrate` logs the role in only while it is empty (D2269). Final: `UPDATE`, `DELETE`, `TRUNCATE` refused. Owner-only. |

The view `schedule_trigger_handover_audit_pending` (one column, `tenants`: null before the handover, otherwise the count of rows of the tenant set of
`changed_epoch` with no `audited_at`) has its owner's rights: its reader sees a count, never the tenant set or an audit id (D2294). The engines export it as
`trigger_schedule_handover_audit_pending`.

### Instance-capability registry (owned by 018; used by 029 and 031)

One deployment-level registry (not tenant-scoped) through which every serving process — each control-plane
and each execution-engine replica; the one-shot commands (`migrate`, `provision-tenant`, `cleanup-secrets`)
do not register — announces what its binary can do and what its configuration runs, and through which a
feature is activated only when every live process can honour it. Runners and
SDK workers hold no database credentials and keep the worker-protocol minor negotiation (ADR-0015).

| Table | Columns | Notes |
| --- | --- | --- |
| `serving_instances` | `instance_id uuid` PK (random per process start), `kind` (`CONTROL_PLANE`, `EXECUTION_ENGINE`; grows only), `scheduler_owner text null` (an engine's `scheduler_members.owner`, for correlation only), `binary_version text` (≤ 64), `capabilities text[]` (closed values, ≤ 32), `started_at`, `last_seen`, `token_hash bytea` (the SHA-256 of a random per-start token that only the registering process holds; the runtime role cannot read it) | at most 1,000 rows; protected |
| `platform_requirements` | `capability text` PK, `kinds text[]` (the instance kinds that must hold it), `required_since`, `recorded_by` | protected |
| `platform_requirement_epoch` | singleton `epoch bigint` | incremented in every transaction that inserts or deletes a requirement |

Rules (D1034, G1607):

1. **Register before serving.** A process starts serving (first API request, first scheduler pass) only
   after one transaction that locks `platform_requirement_epoch` `FOR SHARE`, upserts its own row and
   reads the requirements; if a requirement for its kind names a capability it lacks, it does not serve
   (readiness false, `BINARY_CAPABILITY_MISSING` in its log). Taking the epoch row closes the race with a
   concurrent activation, which locks it `FOR UPDATE`.
2. **Heartbeat and liveness.** Every 10 s each process sets `last_seen = clock_timestamp()` (database
   clock); an instance is **live** when `last_seen` is within the last 30 s; a clean stop deletes its row;
   rows silent for more than one day are deleted by any heartbeat; a table of 1,000 **live** rows refuses
   to count a new process (a registration at the limit evicts the rows no longer live first, oldest first),
   and a process that finds it still serves, loudly, and is not counted. A row is touched only for the token
   that registered it.
3. **Re-check while serving.** The heartbeat returns the epoch and compares it with the one the process's
   gate was decided under; when it moved, the process re-reads the requirements and, lacking one, closes its
   gate: every API admission and stream re-evaluation (control plane) answers `503 UNAVAILABLE` /
   `BINARY_CAPABILITY_MISSING`, and every pass, connector and the worker API of an engine stops and readiness
   fails. **A process learns of a requirement within one heartbeat period: about 12 s (10 s jittered by 20 %)
   plus the time of the call**, and only a process that was not live (silent for 30 s) at the activation can
   be in that window, because an activation is refused while a live process of the required kinds lacks the
   capability. A heartbeat that fails for longer than 30 s closes the gate unless the failure is a lost
   connection; readiness fails when the registry has not answered for 30 s.
4. **Activation (operator only).** A requirement is recorded **only** by an audited operator activation
   command, never inside a tenant or user transaction. A feature that needs every process is activated in
   one transaction: lock `platform_requirement_epoch` `FOR UPDATE` → verify that every live instance of the
   required kinds lists the capability → insert the requirement and bump the epoch → write the feature's
   own activation row → audit. Removing a requirement is the same command in reverse and only after the
   feature verifies that nothing depends on it. Until its operator activation, a feature refuses its own
   feature use with its own reason (018 `SCHEDULE_TRIGGER_HANDOVER_PENDING`, 029
   `ACCESS_CAPABILITY_DISABLED`, 031's equivalent).
5. **Capability values** are listed by a process when the **process** will honour them, that is, the
   binary's, narrowed by the passes its configuration turns on. They are owned by the feature that
   introduces them: `schedules-v1` (018,
   `EXECUTION_ENGINE`), `access-narrowing-v1` (029, `CONTROL_PLANE`; activated by the operator before the
   first restricted folder or operation list can be created), `payload-encoding-v1` (031, `CONTROL_PLANE`
   and `EXECUTION_ENGINE`), `run-input-validation-v1` (043, `CONTROL_PLANE` and `EXECUTION_ENGINE`; listed only by a
   process in `enforce` mode, `SAGAT_RUN_INPUT_VALIDATION`, so once it is required a process in `report` or a 0.2.x
   binary is refused), `lease-withdrawal-v1` (006, `CONTROL_PLANE` and `EXECUTION_ENGINE`; listed unconditionally by
   every process of a build that replays `step.lease_withdrawn`; an engine withdraws an undelivered lease only once it is
   required of both kinds: `docs/specs/006-sdk-multilanguage/research.md` D006-004, ADR-0098), `lease-withdrawal-v2` (006,
   `CONTROL_PLANE` and `EXECUTION_ENGINE`; listed unconditionally by every process of a build that replays every cause of
   `step.lease_withdrawn`, `NOT_ACKNOWLEDGED` of protocol 1.8 included, and whose engine serves no capability call while its
   registry is silent; activated only after `lease-withdrawal-v1` is recorded for both kinds, and a replay floor once a
   journal holds a `NOT_ACKNOWLEDGED` withdrawal: D006-059 request (9), D006-096, ADR-0099).
   `caller-scoped-receipts-v1` (016, `CONTROL_PLANE` and `EXECUTION_ENGINE`) is listed unconditionally by a process that can
   read both the legacy and caller-scoped receipt formats and can switch its writes to caller-scoped receipts. Its activation
   requires a live process of each kind and every live writer compatible; the database write fence makes the format switch in
   the requirement transaction. Removal is refused while any caller-scoped receipt survives (Architecture decision 0162).

`scheduler_members` is unchanged (shard membership and the replica count for shard shares); adding
control-plane rows or capabilities to it would distort the shard-share computation of ADR-0020.
Grants: the runtime role reads the three tables (the instances without the hash of the token) and writes
only through three `SECURITY DEFINER` functions, each of which touches a row only for the token that
registered it (D2024); requirement and epoch rows change only through the operator command's definer
functions, which the runtime role cannot execute (D2014). The registry ships in a release before any feature
that activates through it (029's prerequisite release, T029-003); whichever of 018, 029, 031 is
implemented first ships it.

**As built (T018-080, migration `20270113000000_instance_registry`; decisions D2013 to D2032, ADR-0082).** The process functions are
`instance_register`, `instance_heartbeat` and `instance_deregister` (executable by the runtime role); the operator functions are
`platform_requirement_lock`, `platform_requirement_activate` and `platform_requirement_remove` (not executable by it, D2014).
Differences from the text above, each with its reason in `research.md`: a fourth table, `platform_requirement_history` (the
audit of an activation, with the database role that did it; `audit_records` is tenant-scoped, D2013); `platform_requirement_epoch.changed_xact`, which the
deferred guard compares with the committing transaction (D2015); at the limit of 1,000 rows the rows no longer live give way to a
registration, so the table is "full" only of live rows (D2016); the epoch check is carried by the heartbeat (D2017). The adapter's
`activate`/`remove` take the feature's own step as a closure that runs in the same transaction (D2019). The runbook is
[`docs/runbooks/instance-registry.md`](../../runbooks/instance-registry.md).

### `batch_jobs`

| Column | Type | Notes |
| --- | --- | --- |
| `tenant_id`, `namespace_id`, `id` | uuid | PK `(tenant_id, id)`; `id` UUIDv7. |
| `action` | text | Closed set (D1021). |
| `params` | jsonb | Closed per action (step id, instance path, operation name, update key); protected. |
| `payload_digest` | bytea null | Signal payload or the new state of an Update → `payloads`; content via payload row. The retained arguments of an Update are on its receipt, not here (D1975). |
| `selector` | jsonb | Closed structured filter or run-id list (≤ 1,000 UUIDs); content (`businessIdPrefix`). |
| `reason` | text | 8..2000 chars; content. |
| `created_by` | text | Subject; protected. |
| `state` | text | `SELECTING`, `RUNNING`, `CANCELLING`, `COMPLETED`, `CANCELLED`, `FAILED`. |
| `failure_reason` | text null | Closed code. |
| `max_items`, `rate_milli` | int | Items per second × 1,000. |
| `selected`, `succeeded`, `skipped`, `failed`, `cancelled`, `deferred` | int | Counters updated in item transactions. |
| `select_cursor` | uuid null | Keyset cursor. |
| `selection_bound_at` | timestamptz | = creation instant (database clock). Bounds the selection of a filter selector (`created_at <= selection_bound_at`); a selector of run ids is not bounded by it (Decision 2405). |
| `selection_horizon` | xid8 | `pg_current_xact_id()` of the creating transaction; selection starts when `pg_snapshot_xmin(pg_current_snapshot()) > selection_horizon` (Decision 1033, corrected by Decision 1958). |
| `next_slot_at` | timestamptz | Durable rate slot: the earliest instant the next step of the job may be taken. For a running job the next item's; for a selecting job whose round failed, the end of its backoff (database clock, D2198). |
| `selection_failures` | smallint, default 0 | Selection rounds that failed in a row (G2093, D2197, migration `20270116000000`): up by one in the transaction that records a failed round, back to 0 in the transaction of a round that picks, 11 on a job that failed `SELECTION_FAILED` (the evidence). `CHECK (>= 0)`; no rule ties it to the state (D2201). A job that runs has 0 unless an older engine picked its page. Never read by the API. |
| `shard` | smallint | Generated `run_shard(id)`. |
| `created_at`, `started_at`, `finished_at`, `expires_at` | timestamptz | |

Index `(shard, next_slot_at) WHERE state IN ('SELECTING','RUNNING','CANCELLING')`.

### `batch_items`

`(tenant_id, job_id, ordinal)` PK; `run_id` (unique `(tenant_id, job_id, run_id)`), `state`,
`reason` (closed code), `error_code` (closed `Error.code`), `attempts smallint`, `next_attempt_at`,
`new_run_id uuid null` (rerun), `updated_at`. Protected. Index `(tenant_id, job_id, state, ordinal)`.
Items do not reference `runs` by foreign key, so a run purged by a future retention policy does not
block item retention; the item keeps the identifier only.

**Retention (T018-051, the purge half; G2317, D2324 to D2327, migration `20270119000000_batch_purge`).** The runtime role has no `DELETE` on either table;
`batch_jobs_purge(p_jobs integer, p_rows integer) RETURNS TABLE (jobs_removed bigint, items_removed bigint)` is a `SECURITY DEFINER` function it may run. It takes
one job at a time, the oldest `expires_at` first (`batch_jobs_purge_idx (expires_at, tenant_id, id) WHERE state IN ('COMPLETED','CANCELLED','FAILED')`), with
`FOR UPDATE SKIP LOCKED`, among the jobs that have finished, whose `expires_at` has passed and whose `finished_at` is more than 14 days old (the database's `now()`,
never a service clock). The items of the job go first, by `(tenant_id, job_id, ordinal)`, in a chunk of at most the rows the call has left; the row of the job goes
last, in the call that has a row left for it, so a call that the bound cuts short leaves a finished job with the items it has left and the next call goes on with it.
The function holds its own ceilings (1,000 jobs and 100,000 rows a call), and the pass calls it again while a call used a bound, up to 100 calls or 20 seconds. A call is one transaction: a crash leaves the tables as the call before it left them. **The payload of a `SIGNAL` or `UPDATE` job (`payload_digest`, `batch_jobs_payload_fk`) is not removed** with the job: `payloads` is content-addressed and collected by feature 020's registry (G2316, G2325), so the row stays and stays charged; `batch_items` hold no payload. The charge of the selector and the reason is given back by the
`batch_jobs_quota_delta` trigger in the same transaction (ADR-0027). The quota of active jobs counts only the jobs that are active, so a purge never moves it.

### `run_resets`

`(tenant_id, id)` PK; `namespace_id`, `source_run_id` (FK runs), `source_sequence bigint`,
`prefix_digest bytea(32)`, `reapply` (closed), `business_id_policy` (`KEEP`, `DROP`), `source_policy`,
`state` (`PENDING_SOURCE`, `CREATED`, `FAILED`), `failure_reason` (`BOUNDARY_NO_LONGER_ELIGIBLE`, `ADMISSION_REFUSED`, `BUSINESS_ID_IN_USE`, `CONCURRENCY_PERMIT_UNAVAILABLE`, `RUN_PURGED` and, added by D1998, `AUTHORITY_REVOKED`, `REEXECUTION_NOT_ACKNOWLEDGED`, `REAPPLY_TOO_MANY` and, added by D2059 (migration `20270115000000_reset_expiry`), `SOURCE_DID_NOT_END`: the entry waited a whole window for a source that did not end), `acknowledged_reexecution boolean` (what the request acknowledged, immutable, D1999), `new_run_id uuid null` (FK runs),
`actor`, `reason text` (8..2000, content), `reapply_report jsonb` (closed list ≤ 256 of
`{sequence, kind: SIGNAL|UPDATE, name|operation, outcome, reason?}`, D1985: a name, never a payload, an argument or a digest;
protected), `shard` generated, `created_at`, `completed_at`.
Index `(shard, created_at) WHERE state = 'PENDING_SOURCE'` for the pass, and `(tenant_id, namespace_id) WHERE state = 'PENDING_SOURCE'` for the count that judges the limit of the namespace (D2001, review J); the scan of the entries past their window (D2061) reads through one of them. An entry expires when `created_at` is at or before the clock of the pass minus the window (24 hours, the engine's setting from 1 hour to 7 days) and its source has not ended (D2059); `created_at` is the database's `clock_timestamp()` of the transaction of the source, never a process clock (D2079, which closed G2014). `source_policy` and `acknowledged_reexecution` keep what the request said, also for a source that had ended and was reset at once (D2011).

### Journal

New event types in `run_events` (closed `detail` shapes in `contracts/journal-and-events.md`):
`run.start_delayed`, `run.start_released`, `run.reset`. The re-emitted prefix of a reset run uses the
existing event types; `runs.reset_sequence = N` marks sequences `1..N` as restored, every re-emitted
row carries `detail.restored = true` and the re-emitted `run.started` carries
`reset_of {source_run_id, source_sequence}`, so a journal reader (telemetry, 020 analytics, ADR-0056's
holder count) can skip restored history without reading another table. `wait.satisfied` gains an
optional `via` (`signal`, `event`, `signal_with_start`) in `detail` for new writes; old rows decode
unchanged. A `state.updated` row already sets `payload_digest` to the new state, so the arguments of an
Update declared `reapplyOnReset: true` are referenced from its receipt instead: the new nullable column
`operation_update_receipts.arguments_digest` (migration `20270105000000`, a foreign key to `payloads`, set only
on an `APPLIED` receipt) points at the canonical arguments (a `payloads` row, content class), and the row
says `retained: true` in its `detail`. Other Updates retain nothing: `arguments_digest` is null and the row
says `retained: false`; a row written before says nothing (D1975).

### Payload references (entries of 020's content-store registry)

`schedule_revisions.input_digest`, `batch_jobs.payload_digest` and the retained-argument
`operation_update_receipts.arguments_digest` reference `payloads (tenant_id, digest)` by foreign key
and are registered as payload references in `storage-classification.json` and as entries of 020's
content-store registry (`crates/infra-postgres/run-content-references.json`, owned by 020, see
`docs/specs/020-visibility-analytics-archival/data-model.md`): retained Update arguments go with the
journal; schedule input and batch payloads keep their payload (not run content).
`run.started` detail gains optional schedule provenance and `businessId` is **not** journaled (it is
on the run row only).

## 3. Grants for the runtime role

| Table | Grants | Guard |
| --- | --- | --- |
| `schedules`, `schedule_backfills`, `schedule_obligations`, `batch_jobs`, `batch_items`, `run_resets` | `SELECT, INSERT, UPDATE` | `DELETE` only through bounded purge functions (`SECURITY DEFINER`, fixed `search_path`, tenant-filtered) |
| `schedule_revisions` | `SELECT, INSERT` | ALWAYS trigger refuses `UPDATE`/`DELETE` outside the purge function |
| `schedule_actions` | `SELECT, INSERT, UPDATE` | `UPDATE` only `BUFFERED → terminal`; trigger enforces |
| `business_ids` | `SELECT, INSERT, UPDATE, DELETE` | `DELETE` only rows past their window or of an erased holder (trigger check) |
| `runs` new columns | existing grants | immutable after insert (trigger) except `business_id → NULL` on erasure; `start_delayed_until` cleared only by release |
| `schedule_trigger_handover` | `SELECT` | changed only through a `SECURITY DEFINER` function used by the operator command |
| `schedule_trigger_handover_attempts`, `schedule_trigger_handover_audit_pending` (view) | `SELECT` | the attempt rows are written only by the round and note functions, which only `sagat_handover` may execute; the view gives a count |
| `schedule_trigger_handover_census`, `schedule_trigger_handover_tenants`, `schedule_trigger_handover_floor`, `schedule_trigger_handover_retirement` | none | owner-only (revoked from PUBLIC and the runtime role) |
| `serving_instances`, `platform_requirements`, `platform_requirement_epoch` | `SELECT`; own-row upsert/delete through a definer function | requirement and epoch rows only through the operator command's definer function |

**The handover role** `sagat_handover` (ADR-0091, D2252, D2264, D2289): ensured and granted by every `migrate` run, not by the migration. It may
`EXECUTE` five functions (`schedule_trigger_handover_round`, `_note`, `_auto`, `_audit`, `_retire`), `SELECT` `schedule_trigger_handover` and
`schedule_trigger_handover_attempts`, and `SELECT (changed_xact)` on `platform_requirement_epoch`; nothing else, and no table write.

`T018-009` adds every new statement to the runtime-privilege test
(`tests/integration/platform-foundation/runtime_privileges`).

## 4. Retention summary

| Data | Kept | Purged by |
| --- | --- | --- |
| Schedule revisions | while referenced by the head or any retained action/run | maintenance, bounded |
| Schedule actions | last 1,000 or 30 days per schedule; `BUFFERED` always | maintenance, bounded |
| Deleted schedule tombstone | 30 days after the last action purge | maintenance |
| Business-id bindings | until `finished_at + window` of a terminal holder | maintenance, bounded |
| Batch jobs and items | a job that has finished (`COMPLETED`, `CANCELLED`, `FAILED`) is kept until `expires_at` (stamped at creation: 30 d default, 14 d at least, 90 d at most) and for at least 14 d after it ended; a job that has not finished is never purged; the items go with their job (D2324 to D2327) | maintenance: `batch_jobs_purge(p_jobs, p_rows)` (migration `20270119000000`), bounded: at most 100 jobs and 5,000 rows a call, the items first in chunks and the job row last, oldest window first, `FOR UPDATE SKIP LOCKED` |
| Run resets | with the new run (no separate purge in this feature) | — (G42/G69 decide run retention) |
| Handover attempt rows | 7 days after a run's last round | the round function, sixteen rows at a time |
| Handover census copy and tenant set | for good (append-only) | — |

Purges release charged content bytes in the same transaction (ADR-0027).
