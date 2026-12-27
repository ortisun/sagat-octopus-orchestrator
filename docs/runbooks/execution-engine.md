---
title: "Runbook: execution engine (feature 002)"
type: runbook
area: runbooks
date: 2026-10-08
summary: "Operational procedures for the execution-engine process: the worker gRPC API, the scheduler loop, the housekeeping and the selected NATS/Redis outbox dispatcher, over the same PostgreSQL database..."
---

# Runbook: execution engine (feature 002)

Operational procedures for the `execution-engine` process: the worker gRPC API, the scheduler loop,
the housekeeping and the selected NATS/Redis outbox dispatcher, over the same PostgreSQL database
as the control plane. The original feature-002 execution evidence and limitations are retained
below. The transport inventory also reflects the feature-033 configuration; this documentation
update is not a new runtime validation. Read `control-plane.md` first: the database roles, the
OIDC settings and the backup procedure are the same.

## 1. What runs

| Piece | Where | Notes |
|---|---|---|
| Worker API | `execution-engine serve`, `SAGAT_GRPC_ADDR`, default `127.0.0.1:9000` | gRPC over HTTP/2. TLS (and mTLS) can be terminated by the engine itself with `SAGAT_GRPC_TLS_*`, or by the ingress or mesh in front (then say so with `SAGAT_GRPC_ALLOW_PLAINTEXT_SECRETS=true` if secrets are configured). Authenticated like the REST API: bearer JWT, member of a tenant, role `worker` (or `admin`), **and bound** to the namespace and activities it serves (`docs/runbooks/security-governance.md`) |
| Scheduler loop | same process | Fires timers, wait deadlines and retries, reclaims lost leases, enforces run deadlines, renews lost wake-up hints, creates child runs, reports ended children to their parents, cancels children of stopped parents. **Each replica works only on the shards of the work it holds a lease on** (64 shards, divided between the replicas alive), shares each pass between the tenants by weight, and fences every action against its lease: [`scaling.md`](scaling.md) |
| Shard keeper | same process, every `SAGAT_SHARD_LEASE_SECS / 5` (3 s) | Announces the replica, renews its leases, gives back the shards beyond its share and takes the free ones; gives them back on `SIGTERM`. Sets `scheduler_shards_owned`, `scheduler_replicas` |
| Housekeeping | same process, every `SAGAT_HOUSEKEEPING_INTERVAL_SECS` (300) | Purges idempotency records (7 d), expired worker sessions (1 h after expiry), delivered outbox messages (24 h, 5000 per round) and, bounded (100 jobs and 5,000 rows a call, calls repeated while a call used its bounds, up to 100 calls or 20 seconds a pass), the batch jobs and items past their retention ([batch runbook](batch-operations.md#6-how-long-a-job-is-kept-and-how-it-goes)) |
| Outbox dispatcher | same process, selected by `SAGAT_EVENT_TRANSPORT` (absent: legacy optional NATS) | Publishes `task.ready` and `run.finished` hints through the selected NATS or Redis adapter, at-least-once. Explicit `none` leaves notifications pending in PostgreSQL; it is not delivery success. See [transport selection and cutover](events.md#redis-streams-v03). |
| Telemetry projector | same process, one at a time (a lease row in `engine_leases`) | Turns what is new in the journal of each run into spans and measurements and hands the spans to the OTLP collector; settings `SAGAT_TELEMETRY_*`, see [`observability.md`](observability.md) |
| Monitor | same process, one at a time, every `SAGAT_MONITOR_INTERVAL_SECS` (30) | Finds the conditions that need a person (outbox stuck, leases not taken back, steps nobody serves, reviews waiting, dead items), keeps the alerts in step and sets the gauges; see [`alerts.md`](alerts.md) |
| Admin listener | `SAGAT_ADMIN_ADDR`, default `127.0.0.1:9091` | `/metrics`, `/livez`, `/readyz`, **without authentication**: keep it on loopback or restrict it with a `NetworkPolicy`; the container health check uses it from inside |
| PostgreSQL 16 | `DATABASE_URL` | Source of truth. TLS required outside `SAGAT_ENV=dev`. The runtime role `sagat_app` (the engine refuses to start as a role that could rewrite the audit trail, exit code 2) |
| Selected internal broker | NATS: `SAGAT_NATS_URL`; Redis: explicit selector and `SAGAT_REDIS_URL` with bounded stream settings | **Hints only.** Workers still claim over gRPC and PostgreSQL retains obligations. Broker outage or disabled publishing can accumulate pending outbox work. Configure the selected broker, credentials, TLS and explicit egress; see [Redis/NATS selection](events.md#redis-streams-v03). |

```sh
execution-engine serve         # runtime role; environment variables listed by `execution-engine help`
execution-engine healthcheck   # exit 0 when /livez answers; used as the container HEALTHCHECK
```

The container image is `infra/docker/Dockerfile --target execution-engine`; `infra/docker/compose.yaml`
runs it next to PostgreSQL and NATS, and `scripts/smoke-compose.sh` checks it.

## 2. Start, stop, scale, upgrade

- **Start order:** `control-plane migrate` (owner role), then engines and API with the runtime role.
- **Stop:** `SIGTERM` broadcasts shutdown to the gRPC server and all loops, drains them for
  at most 30 seconds, then closes the pool. A task that outlasts that grace is aborted and the
  process exits nonzero. Workers whose call is cut off retry with the same idempotency key.
- **Scale:** run up to 64 replicas (a replica beyond the 64 shards holds none). The scheduler's work is
  divided between them by shard, so a second replica adds capacity, until the database is the limit;
  claims are `FOR UPDATE SKIP LOCKED` and the outbox is divided by shard as well. How many, how long a
  lease, what the autoscaler should watch and what each alert of the scheduler means:
  [`scaling.md`](scaling.md); what was measured: `tests/performance/reports/scalability-ha.md`.
- **Upgrade:** `migrate` first (additive migrations), then roll the engines. A run that is waiting
  for a timer, an event or a child during the roll continues with the new binary: its state is rows.
- **Upgrading from a build before feature 009:** after `migrate`, bind your worker identities (`PUT /namespaces/{id}/worker-bindings/{subject}`, see `security-governance.md`) before rolling the engines, or the workers are refused at registration.
- **Rolling back a migration** (`.down.sql`): back up first and follow [Rolling a migration back](control-plane.md#rolling-a-migration-back).
- **Sagas (feature 003).** `SAGAT_COMPENSATION_BREAKER_THRESHOLD` (5; `0` turns it off), `SAGAT_COMPENSATION_BREAKER_OPEN_SECS` (30) and `SAGAT_COMPENSATION_BREAKER_MAX_OPEN_SECS` (300) set when the compensations of an activity that keeps failing stop being handed out; see [`sagas.md`](sagas.md). Runs in flight when the migration is applied are unaffected.

## 3. Health and diagnosis

| Probe | Meaning |
|---|---|
| `GET /livez` | No critical task has failed, the shard keeper is alive, and the scheduler loop finished a tick within `max(10 x SAGAT_SCHEDULER_INTERVAL_MS, SAGAT_LIVENESS_GRACE_SECS)` (30 s). Failing means the loop is stuck: restart the process |
| `GET /readyz` | `/livez` and the database answers and every table of the execution schema exists. Failing before the first `migrate` is expected; it becomes ready by itself once the migration ran |

### Symptom table

| Symptom | Likely cause | What to do |
|---|---|---|
| Exit code 1 with a named critical task | A critical loop or server exited, panicked or failed to drain | Follow [Critical task failure](#critical-task-failure); restart and inspect the structured task name |
| Exit code 2 at start, message names a role | The database role can rewrite the audit trail | Use the runtime role `sagat_app` (the owner role is for `migrate`) |
| `/readyz` is `503` with `details.reason` `BINARY_CAPABILITY_MISSING` while `/livez` is `200`, no pass runs and workers are answered `UNAVAILABLE`, at start or after an activation | The platform records a requirement (a feature that every engine has to honour was activated) that this build lacks; the replica gave its shards to the others | Upgrade or stop the replica. [`instance-registry.md`](instance-registry.md) |
| Exit code 2: `SAGAT_ALLOW_INSECURE_JWKS_HTTP is only allowed when SAGAT_ENV=dev` | Plain-http key URL outside dev | Use an `https://` JWKS URL |
| Workers get `UNAUTHENTICATED` | Token invalid/expired, tenant claim unknown, subject not a member of the tenant, or the worker session expired (idle `SAGAT_SESSION_TTL_SECS`) | Check the token; re-register after a session expiry (`PollTasks` answers `UNAUTHENTICATED`) |
| Workers get `PERMISSION_DENIED` (`x-sagat-error: FORBIDDEN`) | The identity's role in the tenant is not `worker`/`admin` | Grant the `worker` role to the worker identity |
| Workers get `PERMISSION_DENIED` with `x-sagat-error: NOT_BOUND` | The identity holds the role but is not bound to the namespace and activities it asked to serve (or its binding was removed) | Bind it: `docs/runbooks/security-governance.md`. The audit action `worker.denied` names the activity |
| Workers get `RESOURCE_EXHAUSTED` with `retry-after-ms` | Per-identity or per-tenant budget (`SAGAT_SUBJECT_RATE_LIMIT_*`, `SAGAT_RATE_LIMIT_*`), or the engine is full (`grpc_shed_total`; `grpc_in_flight` close to `SAGAT_GRPC_MAX_IN_FLIGHT`) | Poll less often (use the `retry_after_ms` the server returns when idle); when the engine is full add replicas or raise `SAGAT_GRPC_MAX_IN_FLIGHT` after checking the database pool can serve it. Heartbeats and reports are shed last, so leases are not lost while polls are refused |
| New worker connections hang | `SAGAT_GRPC_MAX_CONNECTIONS` connections are open: the next one is accepted when one closes. Connections that send nothing are closed after `SAGAT_GRPC_FIRST_BYTE_TIMEOUT_SECS` (10), silent ones after `SAGAT_GRPC_IDLE_TIMEOUT_SECS` (300), and one address holds at most `SAGAT_GRPC_MAX_CONNECTIONS_PER_PEER` (256; workers behind one NAT or load balancer share an address) | Find the clients holding connections (one per process is enough: a gRPC channel multiplexes), then raise the limit or add replicas. `grpc_connections_refused_total` and `grpc_connections_closed_total` say which rule acted |
| Workers get `ABORTED` with `x-sagat-error: STALE_ATTEMPT` | The lease was reclaimed, the run was cancelled or finished, or the report is a duplicate with a new key | Stop working on that task; this is not an error to retry |
| Tasks sit `READY` and nobody claims them | No worker advertises that activity in that namespace, or workers are at `max_inflight` | `SELECT activity, count(*) FROM steps WHERE status = 'READY' GROUP BY 1`; check `grpc_requests_total{method="PollTasks"}` |
| Runs stay `WAITING` past their timer | The scheduler is not running, is stuck, or the database clock is wrong | `/livez`; `scheduler_actions_total`; compare `steps.due_at` with `clock_timestamp()` |
| `outbox_backlog` grows | The selected NATS/Redis publisher is unavailable or misconfigured, or publishing is disabled | Check `SAGAT_EVENT_TRANSPORT`, the selected backend's URL/credentials/TLS/egress, `outbox_publish_failed_total{code}` and `last_error_code`. Durable obligations remain in PostgreSQL; diagnose capacity before assuming the backlog will drain. Follow [transport cutover](events.md#redis-streams-v03) before changing selection. |
| `QUOTA_EXCEEDED` (REST 429) on a signal, a step failed with `RUN_DATA_LIMIT`, or an activity waits for review with `STORAGE_QUOTA_EXCEEDED` | The run would retain more than 4 MiB of outputs/signals, or its serialized worker context exceeds 8 MiB (compact numbers can expand during serialization; `worker_task_input_rejected_total`). Since feature 037, an activity that **reported success** but whose output cannot be retained is not failed: its effect may have happened, so it waits for review with `STORAGE_QUOTA_EXCEEDED` | Return less from the activities (references, not documents); this is a limit of the run, retrying will not help. Settle the reviewed step with `RESOLVE_STEP` |
| A run failed with `INSTANCE_LIMIT` or `ITERATION_LIMIT` | The next instance would pass the run's lifetime budget (`maxInstances`: the platform's 100000 or what the workflow author or tenant policy lowered it to; every activated node counts, the `end` node too, and a loop or collection iteration is charged its body's nodes), or a loop needed more bodies than `maxIterations`, or a collection was given more items than `maxItems`. The run records it as the stop code, with the completed iterations kept | Raise the workflow's `limits.maxInstances` / the node's `maxIterations` / `maxItems` in a new version, or send fewer items; `SELECT max_instances, admitted_instances, reserved_instances FROM run_instance_usage WHERE run_id = '...'` shows the budget. A tenant policy that lowers the budget below a running collection pauses its admission (`scheduler_admission_paused_total`) and never kills accepted work |
| A run failed with `BLOB_UNAVAILABLE` or `BLOB_CORRUPT` before its collection started | The `items` expression of a `forEach`/`map` is a blob reference (`{"$blob": …}`) and the blob cannot be used: it is missing, belongs to another tenant, namespace or run, was never committed, or its descriptor does not match the catalog (`BLOB_UNAVAILABLE`); or the stored bytes no longer match the recorded size or SHA-256 (`BLOB_CORRUPT`). Content that is not a JSON array fails with `EXPRESSION_ERROR`, one over a byte ceiling (blob 8 MiB, element 256 KiB, elements 4 MiB together) with `RUN_DATA_LIMIT`, more elements than `maxItems` with `ITERATION_LIMIT` | `SELECT stop_code FROM runs WHERE id = '...'`; check that the run's input was uploaded to its own namespace and bound at start, and that the object store still holds the bytes (`blob_lost_total`). A store outage is not a failure: the run waits and `scheduler_actions_total{kind="collection",outcome="failed"}` counts the retries. The failure counter is `scheduler_collection_source_failures_total{reason}` |
| A run failed with `COLLECTION_OPERATOR_BUDGET` before its collection started | Its `forEach` declares `operators` (design 042) and the chain crossed a running ceiling at entry: more than 1,000 input or stage elements, an element over 256 KiB, a stage over 4 MiB, or the 1-second wall time. A stage expression that fails is `EXPRESSION_ERROR` instead | `SELECT stop_code FROM runs WHERE id = '...'`; the `reason` of `scheduler_collection_source_failures_total` names the ceiling. See "Collection operators" in `workflow-primitives.md` |
| A step failed with `CHILD_LIMIT_EXCEEDED` | The tree of child runs reached 1024 runs, usually a workflow that starts itself without a base case | Fix the recursion; the tree has already stopped growing |
| `RegisterWorker` answers `RESOURCE_EXHAUSTED` | The identity already holds 32 sessions under other names, or its worker names change on every start | Use a stable worker name (a restart then replaces its own session), or one identity per fleet |
| A worker's token stops working right after another worker registered | Two workers use the same identity and the same worker name, so the second replaced the first's session | Give every process its own `worker_name` |
| `PollTasks` answers an error while other tenants' polls work | A run of this tenant cannot be leased (a failing statement on it); healthy runs are still served, the error appears only when nothing else is claimable | Find it in the engine log (`leasing the steps of a run failed`, with the run id) and cancel or repair that run |
| A child run never starts | The scheduler cannot create it (target workflow missing is reported to the parent as `CHILD_NOT_FOUND`; other failures are logged as `starting a child run failed`) | Look at `scheduler_actions_total{kind="child_start",outcome="failed"}` and the engine log |

Useful read-only queries (as the owner or `sagat_app`):

```sql
-- runs and what they wait for
SELECT status, count(*) FROM runs GROUP BY 1;
SELECT waiting_kind, count(*) FROM steps WHERE status = 'WAITING' GROUP BY 1;
-- leases about to be reclaimed, and retries backing off
SELECT count(*) FROM steps WHERE status IN ('LEASED','RUNNING') AND lease_expires_at < now();
SELECT count(*) FROM steps WHERE status = 'RETRY_WAIT';
-- the journal of one run
SELECT seq, event_type, node, attempt, actor, occurred_at FROM run_events WHERE run_id = '<uuid>' ORDER BY seq;
-- outbox
SELECT count(*) FILTER (WHERE delivered_at IS NULL) AS pending, max(attempt_count) FROM event_outbox;
```

### Critical task failure

Every enabled scheduler, keeper, housekeeping, event, outbox, connector, delivery,
telemetry and monitor loop, plus the admin and worker servers, is supervised. An
unexpected return, error or panic marks both probes unhealthy and broadcasts shutdown.
The engine exits **1**, allowing the container restart policy to recover it. A requested
shutdown exits successfully only when all tasks drain successfully.

Cleanup has a **30-second** deadline. Tasks still running afterwards are aborted;
uncommitted database transactions roll back and held shard leases expire so another
engine can take over. External effects remain at-least-once and need their stable keys.
The structured failure log names only the fixed internal task and this runbook, never a
payload, credential or panic value. `engine_critical_task_failures_total{task}` records
observed failures with a bounded label set; a process can exit before Prometheus scrapes
that increment, so use restart monitoring and logs as well.

## 4. Metrics (admin listener)

| Metric | Labels | Meaning |
|---|---|---|
| `engine_critical_task_failures_total` | `task` | Unexpected critical task exits or failed shutdown cleanup; fixed internal task names only |
| `grpc_requests_total` | `method`, `code` | Worker API calls by outcome (closed sets) |
| `grpc_request_duration_seconds` | `method` | Latency of each call |
| `grpc_in_flight` | | Calls running now, all connections (limit `SAGAT_GRPC_MAX_IN_FLIGHT`), log calls excepted |
| `grpc_log_calls_in_flight` | | `AppendStepLogs` calls running now, counted apart (limit `SAGAT_GRPC_MAX_LOG_CALLS`, half the database pool by default; [step logs](step-logs.md#4-log-admission-the-logs-class-and-the-tickets)) |
| `grpc_shed_total` | `class` | Calls refused because the engine was full: `discovery` (`RegisterWorker`, `PollTasks`, shed above 3/4 of the limit) or `lease` (`Heartbeat`, `CompleteStep`, `FailStep`, shed only when it is completely full), or `logs` (`AppendStepLogs`, shed at its own cap, which never moves the other thresholds), or `not_serving`, which is **not load shedding**: the replica may not serve because of the instance registry (a gate closed for want of a capability or of a registration), so it answers every call `UNAVAILABLE` before it authenticates; read the reason in [`instance-registry.md`](instance-registry.md) |
| `grpc_connections_total` | | Connections accepted (at most `SAGAT_GRPC_MAX_CONNECTIONS` are open at once) |
| `grpc_connections_refused_total` | `reason` | Connections turned away because the address already holds `SAGAT_GRPC_MAX_CONNECTIONS_PER_PEER` |
| `grpc_connections_closed_total` | `reason` | Connections closed because the peer was silent (`silent`: never sent a byte; `idle`: silent for `SAGAT_GRPC_IDLE_TIMEOUT_SECS`) |
| `scheduler_actions_total` | `kind`, `outcome` | What the loop did: `timer`, `wait_timeout`, `retry`, `lease`, `deadline`, `rehint`, `child_start`, `child_finish`, `child_cancel`; `done`, `skipped` (someone else got there first), `failed` |
| `child_runs_started_total` | | Child runs created |
| `scheduler_actions_total{outcome="fenced"}`, `scheduler_fenced_total` | `kind` | Actions refused because the replica no longer holds the run's shard at the generation it believed (feature 010) |
| `scheduler_shards_owned`, `scheduler_replicas` | | Shards this replica holds (their sum over the replicas is 64), and replicas alive |
| `serving_instances_live` | `kind` (`CONTROL_PLANE`, `EXECUTION_ENGINE`) | The processes seen in the last 30 seconds in the instance registry, as this replica's last beat saw them: every process reports the fleet's value, so read it with `max`, never `sum` ([`instance-registry.md`](instance-registry.md)) |
| `instance_registry_refusals_total` | `reason` (`BINARY_CAPABILITY_MISSING`, `REGISTRY_FULL`, `REGISTRY_UNREACHABLE`) | This replica was refused or could not be counted, at start, when it learned of a requirement it lacks, or when it failed closed (once per event) |
| `instance_registry_gate_open` | | `1` while this replica serves, `0` while its gate is closed (alert `SagatInstanceGateClosed`) |
| `instance_registry_last_beat_age_seconds` | | Seconds since the instance registry last answered this replica (alert `SagatInstanceRegistrySilent` above 30) |
| `scheduler_shards_acquired_total`, `scheduler_shards_released_total`, `scheduler_shards_lost_total`, `scheduler_keeper_failures_total` | | Handovers, leases lost while away, rounds of the keeper that failed |
| `scheduler_lag_seconds` | `pass` | Set by the monitor: how long the oldest overdue item of each pass (`timers`, `wait_deadlines`, `retries`, `leases`, `deadlines`, `schedules`, `batches`) has been overdue. An item the pass would not take yet is not overdue: a batch job held back by an older open transaction is not |
| `schedule_actions_total` | `kind` (`scheduled`, `triggered`, `backfill`), `outcome` (the closed set of decisions: `started`, `buffered`, `skipped_overlap`, `dropped_buffer_full`, `dropped_deleted`, `coalesced`, `missed_catchup_window`, `already_acted`, `authority_revoked`, `business_id_conflict`, plus `admission_retry` for a time the admission refused and left owed) | What the schedule pass and trigger-now decided, counted once the decision is committed (feature 018) |
| `schedule_action_lag_seconds` | `kind` | How long after its intended time a schedule's action was decided (histogram) |
| `batch_items_total` | `action` (the closed batch actions), `outcome` (`succeeded`, `skipped`, `failed`, `cancelled`, `deferred`) | What became of each run of a batch job, counted once the outcome is committed (feature 018) |
| `batch_item_duration_seconds` | `action` | How long applying the action to one run took (histogram) |
| `batch_selection_failures_total` | `outcome` (`retry`, `failed`) | Selection rounds of a batch job that failed, counted once the record is committed: `retry` (the job waits its backoff and tries again), `failed` (the eleventh in a row ended the job `SELECTION_FAILED`); no tenant, job or selector label ([batch runbook](batch-operations.md#51-a-selection-that-keeps-failing-selection_failed-g2093), feature 018) |
| `batch_jobs_active` | | Set by the monitor: batch jobs that are `SELECTING`, `RUNNING` or `CANCELLING` |
| `batch_purged_total` | `kind` (`job`, `item`) | Rows the housekeeping's purge of finished batch jobs removed, counted once each call has committed; both series at zero from the start of the engine ([batch runbook](batch-operations.md#6-how-long-a-job-is-kept-and-how-it-goes), feature 018) |
| `batch_purge_failures_total` | | Calls of that purge that failed (a warning with the SQLSTATE and the kind of the error and nothing else; the alert `SagatBatchPurgeFailing`, [batch runbook](batch-operations.md#61-when-the-purge-fails-g2323)); at zero from the start of the engine |
| `scheduler_fairness_limited_total`, `scheduler_fairness_exhausted_total` | `pass` | Tenants given less than they showed in a pass; passes that ran out of pages looking for tenants. The schedule pass (`pass="schedules"`) shares its batch (`SAGAT_SCHEDULES_BATCH`) between the tenants that have schedules due the same way as the passes of the runs, resting its search for others as `SAGAT_SCHEDULER_DISCOVERY_REST_MS` says |
| `pool_ready_steps`, `pool_queue_lag_seconds` | `pool` | Set by the monitor for the pools of workers the operator names in `SAGAT_WORKER_POOLS`: steps ready for their activities, across tenants, and how long the oldest has waited |
| `saga_transitions_total`, `saga_outcomes_total`, `compensation_attempts_total`, `reconciliations_total`, `operator_decisions_total`, `compensation_breaker_opened_total` | closed sets | Sagas (feature 003); meaning in [`sagas.md`](sagas.md) |
| `ready_steps`, `queue_lag_seconds`, `leases_active`, `leases_expired`, `outbox_backlog`, `outbox_oldest_age_seconds`, `inbox_pending_events`, `inbox_oldest_age_seconds`, `dead_items{kind}`, `runs_active{status}`, `compensating_runs`, `workers_registered`, `alerts_firing{kind}` | | Gauges set by the monitor (feature 008) |
| `step_attempts_total{outcome}`, `step_attempt_duration_seconds`, `step_schedule_latency_seconds`, `runs_terminal_total{status}`, `run_duration_seconds` | | Made by the projector from the journal; they lag the transitions by `telemetry_projection_lag_seconds` |
| `telemetry_projection_pending_runs`, `telemetry_projection_lag_seconds`, `telemetry_projector_active`, `telemetry_spans_exported_total{outcome}`, `telemetry_projection_errors_total{reason}` | | The projection and its collector |
| `worker_polls_drained_total` | | Polls answered with nothing because the identity is being drained |
| `worker_scoped_output_refused_total` | `reason` (`run_data_limit`, `content_quota`) | Scoped reports kept without their output: over the run's output budget, or refused by the tenant content quota (the run is then stopped for storage and its outcome kept; feature 037) |
| `worker_claim_skipped_total` | `reason` | Runs a poll skipped without failing: `definition_unreadable` is a run pinned to a workflow version this build cannot read (a rolled-back build meeting a newer run). The run is untouched; update the build, or expect the same skip on every poll until then (Gap 460). `consumer_gone` is a run whose transaction leased for a stream or a unary poll whose client went away before the commit: it is rolled back, the steps stay `READY` with no attempt spent (feature 006, Decision 006-092); a steady rate means clients that cancel their polls while claims wait on locks |
| `outbox_published_total` | `event` | Messages accepted by the selected NATS/Redis publisher (`task.ready`, `run.finished`, `other`) |
| `outbox_publish_failed_total` | `code` | `BROKER_UNAVAILABLE`, `REJECTED` |
| `outbox_backlog` | | Messages owed |
| `db_pool_connections`, `auth_failures_total`, `jwks_refresh_total`, `http_rate_limited_total{scope}` | | As in the control plane |

No label ever carries a tenant, run, node, subject or user-supplied text.

## 5. Logs and secrets

Logs are JSON (`SAGAT_LOG_FORMAT=text` for people), carry `trace_id` and `span_id` and, inside a span that has them, `run_id`; values are redacted on the way out by the name they are logged under and by the shape of a credential (a token, `Bearer …`, the password of a URL, a key with a well-known prefix), and a line is cut at 2048 characters. They never contain lease tokens, session tokens, bearer tokens, payloads, outputs
or the database/NATS/Redis URLs. Validation messages name the field, never its value. A worker's free-text
error message is dropped (decision D31); the journal holds a bounded failure code.

## 6. Failure behaviour (what to expect)

| Failure | Behaviour |
|---|---|
| Worker dies mid-step | Its lease expires (`SAGAT_LEASE_TTL_SECS`, 30 s without a heartbeat) and records `LEASE_EXPIRED`; the old report is stale. The uncertain Activity enters reconciliation/review and is not automatically released as a higher-generation retry |
| Engine dies mid-transaction | The transaction rolls back; nothing half-applied exists. The candidate is found again by the next tick of any replica |
| Engine dies between publishing and confirming an outbox message | The message becomes visible again after 30 s and is republished with the same application id. NATS can suppress duplicates inside its window; Redis may append another physical entry. Consumers must deduplicate using application identity, not Redis entry ids |
| Selected NATS/Redis backend down | Publishing fails and backs off; the outbox grows while workers can still claim by polling. Check backend-specific timeout/TLS/credentials/egress and pending-obligation capacity; no physical delivery is inferred from a failed acknowledgement. |
| PostgreSQL down | Calls fail with `UNAVAILABLE` and `retry-after-ms`; the loops log and retry; `/readyz` fails; nothing is acknowledged that was not committed |
| Timer, cancellation and signal race | The first commit wins under the run's lock; the loser is a benign no-op |
| An engine replica dies | Its shards have no owner until its lease runs out (`SAGAT_SHARD_LEASE_SECS`, 15 s) and another replica takes them; the timers, retries and deadlines of those runs fire late and once. A clean stop (`SIGTERM`) gives the shards back and costs one keeper round |
| An engine replica is paused or cut off past its lease | It stops selecting work by itself when its own clock says the lease ran out, and anything it had already chosen is refused by the fence (`scheduler_fenced_total`); it takes shards again with a new generation when it can |
| An engine replica is older than a requirement the platform recorded | At start, or if it was silent when the requirement was recorded and comes back: `/readyz` fails with `BINARY_CAPABILITY_MISSING`, every loop pauses, it holds no shard and its worker API answers `UNAVAILABLE`. It stays alive and serves by itself once the requirement is removed. [`instance-registry.md`](instance-registry.md) |
| The database fails over | The pools replace their connections; replicas whose leases are not the new primary's take them again (the fence names the owner as well as the generation, so a generation that repeats is harmless); [`disaster-recovery.md`](disaster-recovery.md) |

## 7. Not covered (read before relying on this)

- **Fairness between tenants is of the scheduler's passes and the outbox (feature 010, Architecture decision 0020).** The
  worker claim path reads the oldest ready steps of the tenant's own (a worker belongs to one tenant); a
  poll alone tries them oldest first, and polls of a namespace in flight together in one process start at
  different points of the same candidates, none of which is left out (design 038, Owner decision 2026-11-12-3),
  and the database pool is shared by everything in a process. Quotas per queue (per activity) do not
  exist (Gap 245).
- Certificate-bound tokens, that is, tying a client certificate to the worker identity in the token (G44 of feature 009).
- Run-input and worker-output blob transport is described below; five-SDK conformance is tracked by Task 002-040. `foreach` and `humanApproval` nodes (G20) retain their documented limits. A run's result is the value of the `outputExpr` of the `end` that finishes it (G21): at most 256 KiB, kept as that step's output, and the output of the parent's `child` step when the child succeeds; a parent without room in its 4 MiB of retained output fails that step with `RUN_DATA_LIMIT`. The API does not disclose results yet (Architecture decision 0033). **Before upgrading:** versions published earlier that declare `outputExpr` now evaluate it at `end`; one that fails or is too large ends the run `FAILED` instead of being ignored. List them with `SELECT w.name, v.version_number FROM workflow_versions v JOIN workflows w ON w.id = v.workflow_id WHERE convert_from(v.document, 'UTF8') LIKE '%"outputExpr"%'` and test them first.
- Partitioning and retention of `run_events` (G28) are not built: the journal grows with the runs
  (feature 010 measured the cost of a wait and of a transition, `tests/performance/reports/scalability-ha.md`,
  and left the partitioning for evidence, Gap 241).
- Outgoing NATS/Kafka/SQS/Redis producer paths exist in the current code; they were outside the original feature-002 validation scope. Consult the events runbook and feature-specific evidence for retry, recovery and rollout guarantees. A static inventory is not a new runtime validation.
- OTLP span export is OTLP/HTTP with JSON only (Gap 169); a backend that takes only protobuf needs a Collector in front. One projector and one monitor cap their own throughput (Gap 177): sharding is feature 010. The audit trail has no retention (Gap 182, G28).
- Failover of PostgreSQL itself, backup/retention of the selected internal NATS/Redis hint stream (customer callback streams have their own operator-owned retention) and capacity
  planning per tier (spec open question).

## 8. Large inputs and worker outputs (protocol 1.3)

Blob storage is opt-in: `SAGAT_BLOB_PROVIDER` accepts `s3`, `r2`, `fs`, `memory`, or `none`
(the default). The control plane and every engine replica must use the same durable backend and
prefix. The control plane refuses `memory`, which cannot share uploads across processes. Engine-only
`memory` is development-only; `fs` requires a shared durable volume across the processes.
S3 requires `SAGAT_BLOB_S3_BUCKET` and `SAGAT_BLOB_S3_REGION`; the optional endpoint must use TLS
outside development. R2 requires `SAGAT_BLOB_R2_ACCOUNT_ID`, `SAGAT_BLOB_R2_BUCKET`, and its access
key/secret configuration. Supply credentials through the deployment secret mechanism, never command
history or logs. Local S3-compatible tests do not establish live S3/R2 deployment evidence.

`WriteBlob` accepts a lease header followed by chunks of at most 256 KiB. `CompleteStep.output_blob_ref`
claims the resulting descriptor in the same transaction as output, journal and next-task scheduling.
`ReadBlob` requires a current lease and binding in the blob's tenant and namespace. Existing inline
protocol clients keep their 256 KiB payload limit and continue to work.

Defaults: 64 MiB per blob (`SAGAT_BLOB_MAX_BYTES`), 64 unused uploads per tenant
(`SAGAT_BLOB_MAX_PENDING`), 32 simultaneous transfers per process (`SAGAT_BLOB_MAX_TRANSFERS`),
and 600 seconds per transfer (`SAGAT_BLOB_TRANSFER_TIMEOUT_SECS`). Unfinished uploads expire after
3600 seconds; unused completed uploads after 86400 seconds (`SAGAT_BLOB_ABANDONED_AFTER_SECS`,
`SAGAT_BLOB_UPLOAD_TTL_SECS`). These are pending-upload limits, not retained-storage quotas.

Cleanup claims `DELETING` durably before deleting external bytes. A provider failure or process crash
retains the row and retries after five minutes. Confirmed deletion removes a finalized upload's row.
Never-confirmed uploads retain a tombstone and continue deletion reconciliation: a delayed PUT can
finish after an earlier delete. First deletion confirmation is audited and releases its active upload
slot; repeated cleanup adds no duplicate audit. Tombstones need a future compaction policy. Retention
of unused completed uploads starts when the upload finishes. Committed input or output blobs are never removed
by this sweep. Watch `blob_delete_failures_total`,
`blob_swept_total`, `blob_lost_total` and `blob_corrupt_total`. Corrupt downloads end with `DATA_LOSS`;
discard all received bytes and investigate storage integrity.

Until streaming secret-content scanning is implemented, blob uploads and completions from steps
that declare secrets are refused before upload. Blob output is for forward activities; compensation
and reconciliation responses retain their existing inline semantics. SDK conformance remains tracked
by Task 002-040 until all five language clients pass the common scenarios.

Blob downloads hold both global transfer and tenant concurrency slots until the producer ends.
An independent deadline cancels the producer even when HTTP/2 receive flow control stops polling;
a one-message channel bounds buffering. Unexpected producer termination is an error, never verified
EOF. `blob_transfers_total{direction,outcome}` and `blob_transfer_duration_seconds{direction,outcome}`
record completed/interrupted/timed-out read transfers separately from unary request acceptance.


Run inputs use two requests: stream raw bytes to `POST /v1/run-input-blobs` with the bearer token,
`X-Octopus-Namespace`, and optional `Content-Type`, `X-Octopus-Blob-Size` and
`X-Octopus-Blob-Sha256`; then send `POST /v1/runs` with `workflowId` and `inputBlobRef` using the
returned id and an `Idempotency-Key`. Omit `input` entirely. A different uploader or namespace cannot
bind the staging object; workers cannot read it until the run-start transaction commits. The run's
JSON input is a small `$blob` descriptor, and any workflow input schema must accept that descriptor.
The server never loads the external bytes as JSON. Workers use lease-scoped `ReadBlob` and verify
size/hash before treating EOF as success. An ordinary inline JSON object resembling the descriptor
does not create catalog provenance.

The upload endpoint retains the shared global/tenant request admission and body-idle protection,
with its own maximum body and total transfer deadline (also bounded by bearer expiration). A stalled
or interrupted upload leaves durable cleanup evidence; no caller should automatically retry a
consumed upload stream. Retry the run-start request with the same key after an uncertain response;
its exact result remains replayable after the staged blob was committed or the active version changed.

Reproduce the happy and failure cases with
`cargo test -p sagat-tests --test contract_grpc_durable_execution input_blobs` against Docker:
large REST upload to worker read, unused-object privacy, cross-scope refusal, schema rejection,
concurrent duplicate start, audit rollback, deadline/version-independent replay, rerun/child reuse,
inline body limits and expired staging cleanup.

### Wake idle task streams after a commit

Leave `SAGAT_WAKE=false` until the deployment has been measured with and
without this option. To test it, set `SAGAT_WAKE=true` and restart the
engine. An idle task stream can then claim again when a matching step
becomes ready in the same process. The worker needs no broker access.

For cross-process notifications, configure [the NATS wake channel](events.md)
and enable the option on the control plane as well. Use a separate
`SAGAT_NATS_WAKE_CREDENTIALS_FILE` for each role. Only the engine subscribes.
With Redis, without a broker or without wake credentials, notifications
stay in the process.

Compare `worker_wake_claims_total` for `leased` and `empty`. An empty
claim waits the normal idle interval before accepting another wake.
If `worker_wake_transport_total` reports `local_only` or `check_failed`,
check the credentials, TLS and rejection of anonymous access. The engine
retries with a delay capped at five minutes. Dropped notifications appear
in `worker_wake_messages_total` with outcome `dropped`.

To roll back, turn the option off and restart both processes. An older
worker can continue polling. No database change is needed.

### Measuring worker contention

Leave `SAGAT_POLL_BOUND=0` and `SAGAT_POLL_SPREAD=false` on normal deployments.
In a test deployment try `SAGAT_POLL_BOUND=8` alone, then reset it to zero before
trying `SAGAT_POLL_SPREAD=true`. The engine reads both settings on startup.
The spread needs a heartbeat and a contended poll before it can affect the next round.

Compare the rate of `worker_claim_candidates_total{stage="probed"}` with the rate
of `worker_claim_candidates_total{stage="leased"}` over the same interval.
An empty interval has no ratio. Check the number of scans and the time from ready
to lease as well. Roll back by restoring the defaults and restarting the engine.
Existing leases and versions stay valid. See [dispatch under contention](../architecture/execution-semantics.md#dispatch-under-contention).

#### Check progress behind locked runs

On a quiet machine with the repository's disposable PostgreSQL, run the latency check
separately from the parallel work-budget suite. It holds the first eight runs locked
and times one poll from entry to delivery of the ninth run. The limit is 100 ms.
The timer excludes fixture setup and includes both scans and the committed lease.
This checks progress for a static backlog. It does not estimate sustained throughput.
Also run `a_retry_reaches_the_ready_run_behind_two_contended_walks` and
`a_bounded_spread_poll_refetches_in_its_own_turn` in the same target.
The first keeps sixteen run locks held across the retry. The second checks
the second engine's offset with the bound on. A restart or a different engine
loses the retry hint. The tests make no fairness guarantee across an
unbounded set of held locks.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --locked -p sagat-tests --test integration_claim_transition_efficiency -- a_static_backlog_behind_eight_locked_runs_is_leased_within_one_hundred_milliseconds --ignored --nocapture --test-threads=1
```
