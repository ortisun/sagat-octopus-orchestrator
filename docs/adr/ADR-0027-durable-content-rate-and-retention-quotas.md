---
title: "Architecture decision 0027: Durable content, log, rate and retention quotas"
type: decision
area: architecture
number: 0027
status: accepted
date: 2026-10-12
---

# Architecture decision 0027: Durable content, log, rate and retention quotas

**Status:** Accepted; engineering baseline implemented and verified. On 2026-10-16 the owner ratified the values below as the single default tier (G42); payload classification is decided separately in Architecture decision 0033. Its Amendment of 2026-11-15 is partly superseded by [Architecture decision 0095](ADR-0095-the-last-step-log-records-of-an-attempt-ride-on-its-report.md) and [Architecture decision 0097](ADR-0097-the-step-log-quota-is-charged-to-exact-per-tenant-leases-never-to-the-usage-row-at-commit.md) (accepted 2026-11-20, Owner decision 2026-11-20-15) and amended by the Amendment of the Amendment of 2026-11-20 (Owner decision 2026-11-20-16).

**Traces:** Requirement 009-006, NFR-009-PERF, Requirement 004-008; G37, G80, Gap 117. G42 remains a product decision about tier values and customer/regulatory retention classification.

## Context

Count quotas do not bound retained content. The API's subject/tenant request budgets and the webhook gateway's token buckets are local to a replica. The database is already the authority for event admission, durable state, and administrative limits. New limits must use that authority without preventing completion, audit, or delivery of obligations already committed.

This decision adds conservative engineering admission bounds. It does not authorize deletion of customer data, change existing retention of stored records, select commercial tiers, or claim a quota on physical database/object-store disk usage, indexes, WAL, replication or backups.

## Resource contracts

| Resource | Scope | Unit and behavior |
|---|---|---|
| `tenant_content_bytes` | Tenant aggregate | Retained tenant content plus outstanding content reservations; hard admission limit |
| `tenant_log_bytes` | Tenant aggregate | Retained redacted build/test/execution log bytes; storage beyond the limit is truncated, while terminal state commits |
| `api_requests_per_second` | Namespace | Durable token bucket for authenticated, namespace-scoped public API calls |
| `events_per_second` | Namespace | Durable token bucket for new inbox events from API, webhooks and connectors |
| `event_retention_seconds` | Namespace | Maximum TTL that a newly admitted event or newly configured endpoint may select |
| `script_retention_days` | Namespace | Maximum retention that a new/changed script, publication, test or execution record may select |

Namespace policy resolves namespace setting, then tenant default, then the operator ceiling. Tenant aggregate resources have no namespace override. Effective values are always clamped to the current ceiling. Existing operator-only ceiling administration and transactional audits are reused. New byte resources need a resource-specific maximum that fits PostgreSQL `bigint`; do not raise all count resources' `MAX_LIMIT` to accommodate bytes. Initial values are explicitly provisional. Existing rows above an initial/lowered limit remain readable and removable; positive growth is refused, while release/decrease remains possible.

## Retained-content classification

The implementation maintains a checked manifest, `crates/infra-postgres/storage-classification.json`, covering **every variable-size column** in the migrated tenant-owned schema. Each entry names its class, measuring expression or protected bound, and owner/write paths. A migration integration test compares this manifest with `pg_catalog`: a new or renamed `text`, `bytea`, JSON, array or other variable-size column cannot silently escape classification.

Classes are `content`, `log`, and `protected_system`. No column is exempt merely because its name looks like metadata. A protected classification requires a bounded value object, a closed generated schema or an explicit size check, plus the test that establishes that bound. The manifest is engineering accounting, not a privacy or regulatory classification.

Mandatory content coverage includes:

- Workflow draft JSON, immutable workflow documents and release notes; publication request/decision prose and user-entered activation reasons.
- Script drafts, immutable versions and test snapshots: source, lockfile, input/output schemas, test input/result and inferred schemas. Signed artifact content and SBOM bytes are included; content-addressed artifact rows count once per tenant, not once per referencing version.
- Runtime `payloads.content` (input, output, signals and manual resolutions) and separately retained `steps.child_input`. A content-addressed payload counts once per stored row, while a second physical logical copy in another table counts again.
- `inbox_events.payload`, retained source/event/subject/correlation values, and connector dead-letter body/headers/position. A duplicate event does not add a second content charge.
- Secret ciphertext and tenant-authored configuration: connector settings, subscription destinations, egress rules, endpoint identity configuration and any other variable-size customer-controlled configuration identified by the manifest. Secret accounting measures ciphertext without decrypting or logging it.
- External blobs: measured object bytes plus still-outstanding upload reservations, counted independently of their small catalog descriptor. The existing tenant/namespace blob transfer and upload-count limits remain additional bounds.

The log class includes `script_versions.build_log`, `script_test_runs.log`, and `script_executions.log`. Other arbitrary diagnostic text must join this class or the content class; it cannot become protected merely by being called an error. Closed failure codes, hashes, UUID representations and bounded protocol identities can be protected.

Immutable audit records, journal control facts, lease/fence metadata and scheduling/delivery obligations are protected system records. Their current builders must remain bounded and payload-free. Specifically, `event_outbox.payload` and `webhook_deliveries.payload` currently contain generated IDs/status/trace/alert metadata, not run input/output (`execution.rs::outbox_run_finished`, `operations.rs::alert_body`). Classify and test those closed schemas explicitly; adding arbitrary event bodies requires a new content reservation design. This preserves terminal state plus outbox atomicity at a full tenant content quota.

Measure bytes deterministically: `octet_length` for UTF-8 text and `bytea`; canonical PostgreSQL JSON text for `jsonb`; a documented canonical representation for arrays. Null measures zero. Never use `pg_total_relation_size` or compressed/TOAST size for admission. Counters represent retained logical content, not a bill for physical storage.

## Exact byte accounting and transactions

Maintain durable usage/reservation rows per tenant and class. Backfill their exact values from the manifest in the additive migration, with writes excluded during backfill. Counter rows are updated in the same transaction as the corresponding data insert/update/delete; crashes and audit failures roll back both. Content-addressed `ON CONFLICT DO NOTHING` charges only actual insertion. Purges release only the rows actually deleted, including the existing count-based test-run purge. Reconciliation is a diagnostic assertion/repair tool, never the security decision.

Generate column measurement triggers from the reviewed manifest rather than hand-wiring every content writer. Immediate row triggers accumulate **net deltas only** into a private `(pg_current_xact_id(), tenant_id)` transaction-delta table. They do not lock the shared usage row. An `INITIALLY DEFERRED` constraint trigger flushes all remaining deltas for its transaction in sorted tenant order at commit, applies policy and usage checks, and removes its accumulator rows; later queued invocations find nothing to do. Check the final net change, not each historical row event: insert-then-purge and shrinking replacement must not be refused for transient intermediate growth. Commit-time quota failures map to typed store errors and roll back the complete mutation.

Trigger helpers use `SECURITY DEFINER` only with a fixed safe `search_path`, a trusted owner, explicit runtime grants, and no runtime ability to write counters/accumulators, call a privileged mutation helper directly, disable triggers or substitute a helper through a writable schema. Enable the accounting triggers `ALWAYS`. Test the actual runtime role against each bypass, as well as ordinary writes. No caller-controlled session flag authorizes accounting bypass. Log allocation remains an explicit finalization helper before durable log writes; the deferred manifest delta validates what was actually retained, and must not attempt to trim a now-immutable script version from inside a deferred trigger.

All authoritative limit reads occur **after** the corresponding policy fence is acquired in the mutation transaction. Do not reuse application-pre-read limits as authority. Administrative changes acquire the conflicting policy fence and do not revoke already committed reservations. A decrease below usage disables positive unreserved growth; it does not make cleanup or consumption of an existing reservation fail.

Use one documented lock order. Entity mutations precede the final aggregate usage update; after taking the usage row lock, perform no additional lock acquisition on existing workflow/run/script/endpoint rows. Charge only at the final mutation/commit boundary, or reserve before durable work begins. Batch maintenance handles tenants in stable UUID order or one tenant per transaction. Policy editors must never hold a usage lock while waiting for an entity lock. Prove this with an interleaved writer/purge/policy test, not just a single-counter race.

For normal author/API admission, lack of content capacity returns typed `QUOTA_EXCEEDED`, without values or payloads, and rolls back data, audit and command idempotency together. Exact idempotent replay is checked before new quota consumption. Deletions and shrinking edits still work at or above the limit.

For asynchronous work, insufficient capacity for inline output, test result or a new build artifact becomes a fenced, non-retryable terminal `STORAGE_QUOTA_EXCEEDED` result without storing the rejected content. Roll back the tentative content/success transaction completely; reopen the attempt under its original fence, check replay first, and commit the terminal failure with its journal, next scheduling, outbox and original completion idempotency fingerprint. If timeout/reclamation won meanwhile, return the existing stale-attempt verdict rather than failing a newer attempt. A duplicate of the rejected completion replays the terminal acknowledgement. Build/test completion uses the equivalent existing job token/fence and terminal failure path. An adapter error repeatedly retrying the same successful completion is not an implementation, and no version may remain permanently BUILDING after quota exhaustion. A later reservation optimization would require separate evidence; the baseline uses this explicit failure behavior.

For a workflow attempt, this storage failure is unrecoverable for the run: initiate the existing failed-run stop before settling the original fenced attempt. A normal `on_error` route can itself create charged child input or correlation data, so routing this failure as an ordinary activity failure would allow the terminal fallback to fail for the same exhausted resource. Use a domain command that preserves existing stop decisions, cancels remaining forward work and drains existing saga compensations/reconciliation obligations; it must not invent successful compensation or directly manufacture journal records. Protected scheduling, journal, audit and outbox effects remain in the same terminal transaction. Prove the fallback with an `on_error` route to a child and with a saga that still has compensation to perform. Catch only the tagged content-quota refusal; a transport error or uncertain commit is not evidence that the successful completion rolled back.

Preserve what is known about the external effect. A worker success whose output cannot be retained still obligates compensation, including when a prior cancellation already requested that attempt to stop; its storage failure cannot erase evidence that the effect may have happened. A worker failure keeps its original failure code and certainty under the original `fail` idempotency fingerprint, while the run's new stop records the storage refusal. A rejected reconciliation result terminates the lookup through the existing reconciliation failure/review semantics instead of leaving the originating step waiting on a completed lookup. Existing cancellation, timeout and failure stop reasons remain authoritative.

The automatic reducer boundary is the scheduler's `apply_if`: timers, wait deadlines, retry release, lease expiry, run deadlines, child completion/cancellation and rehinting pass through it. If the exact content refusal occurs during persistence or commit, roll back the whole attempt, reopen the same tenant/run, and recheck the original shard hold, candidate condition and **unchanged pre-command run version**. A changed version or lost shard skips recovery. Otherwise commit a failed-run storage stop, or settle the already established stop without replacing its reason/code. Do not replay an arbitrary consumed reducer closure. The next maintenance pass drains outstanding leases/children under that stop; it cannot release new forward child input or event-correlation data. Quota-stop telemetry must not claim that the original timer or expiry transition committed. Pending-child creation separately treats quota refusal from creation, initial reduction or commit as an atomic child-admission failure; reporting that failure to the parent uses the same protected scheduler boundary.

This is a finite admission policy, not a universal forced-stop rule. Synchronous API start, signal, resume and review operations may return typed `QUOTA_EXCEEDED` with their entire mutation and idempotency record rolled back. A worker poll is also new-lease admission until its transaction commits and any task is exposed: if the oversized-input preflight failure would allocate charged data through `on_error`, a quota refusal rolls back every tentative claim in that transaction, leaves the existing `READY` work durable and returns backpressure. No attempt/token is exposed and no external completion is lost; terminalizing this preflight rejection may wait for capacity. Event/cron starts and event wake-ups remain retryable durable admissions: no delivery acknowledgement or source advancement may claim a rejected transaction succeeded, and the inbox/schedule retains the pending work. These admission paths do not promise progress while capacity remains exhausted. Do not take an aggregate usage lock before expression materialization: later blob/entity locks would invert the entity → policy → usage order. Exact accounting remains at final persistence/commit, with the bounded recovery paths above.

Blob upload reserves its bounded allowed bytes before any backend PUT. Successful finalization replaces reservation with measured size; committing the descriptor does not charge again. Finalized garbage releases only after confirmed deletion. An upload with an unknown PUT outcome retains its reservation/tombstone until backend reconciliation proves it safe to release; a late PUT cannot restore unaccounted retained bytes. This refines Architecture decision 0023 cleanup accounting rather than weakening it.

A provider-acknowledged PUT records its measurement even when size/hash preconditions reject the upload or garbage collection already marked it `DELETING`; it never revives a deleting object. Cleanup carries an immutable deletion-attempt token from claim through provider response to catalogue finalization. An older DELETE response cannot borrow a newer claim's timestamp to release a late upload. Release requires a matching acknowledged deletion attempt that began after the PUT was finalized; unresolved PUT outcomes keep their reservation.

## Logs cannot obstruct terminal state

After redaction, store only the UTF-8 prefix that fits the remaining log allowance under the same exact tenant usage lock. Set persisted truncation evidence even when the entire log is omitted. Build versions need additive truncation evidence equivalent to the existing test/execution fields. Do not store an uncharged arbitrary truncation message. Retrying the same terminal report must not charge again or replace its first stored result.

The quota is for retained application log bytes. Platform structured logs and immutable audit are protected operational records, with the existing bounded/sensitive-data rules. A full log quota must still permit failed/successful job state, execution evidence, journal, audit and outbox commit. Deleting expired records releases their stored log bytes atomically.

## Durable rate admission

Implement token buckets using PostgreSQL time and durable state keyed by `(tenant_id, namespace_id, resource)`, plus source key when enforcing an endpoint/connector-specific sublimit. Store integer token units (or exact fixed-point units), cap the refill interval/arithmetic, and bound burst to the documented two-second capacity. Zero refuses new admissions; a lowered policy clamps available tokens immediately. Multiple replicas share one decision. Local subject/tenant/unauthenticated gates remain defense-in-depth, not authoritative namespace quotas.

API rate consumption happens once per request after authentication, RBAC and canonical namespace resolution in the application boundary. A namespace chosen only from an arbitrary URL/header is not authority. Named namespace routes, resource-ID routes, run operations and streaming upload admission all need an explicit inventory. Cross-tenant/forbidden calls do not debit the victim namespace. Health/readiness, authentication, public webhooks, and worker lease/completion protocols use their own controls. Tenant-wide management calls retain existing tenant limits and must not be assigned a fabricated namespace. A successful API bucket decision is committed independently before the operation: subsequent validation/conflict still consumed an authenticated API request. API retries consume API capacity; this is separate from event dedupe.

Event capacity is consumed inside `events.rs::admit_within`, **after** event-id duplicate/reuse detection and **before** inserting a new inbox row. Namespace and source-specific rates are judged atomically with admission. A duplicate consumes no event token or retained bytes; a rolled-back admission consumes neither. Replace the verified webhook gate's authoritative role with this shared decision, keeping its pre-authentication flood protection. Connectors neither advance offsets nor acknowledge on rate refusal. Rate refusal carries a typed retryable `429` and a bounded `Retry-After`; exhausted retained-byte capacity is the existing hard quota error. No HTTP-URL middleware substitutes for this event insertion boundary.

## Retention policy

Apply the current operator ceiling and effective namespace limit when creating or changing a TTL choice, and recheck it at authoritative event/job admission. Endpoint dedupe remains at least twice its allowed clock skew plus the existing safety margin. Reject incompatible choices instead of silently shortening a requested dedupe window. Zero may disable new retention-bearing admissions; it cannot manufacture an invalid zero-second domain TTL.

Lowering policy does not rewrite stored expiry, mutate immutable versions or authorize retroactive deletion. New executions may use `min(version retention, current effective retention)` where the API explicitly defines this as an execution-record policy, while existing records retain their stored expiry. Pending events remain protected from expiry-based purge until dispatch, as today. Customer/regulatory minima, legal holds, long-term audit retention and destructive purge policy remain G42 decisions; this ADR claims only conservative new-admission ceilings.

Production script execution is admitted when its workflow step receives a durable lease, not when its eventual execution report arrives. Resolve the script-retention policy under its shared transaction fence before granting a new forward lease, and persist the selected positive day count as the bounded numeric `scriptRetentionDays` field of that attempt's immutable `step.leased` journal detail. The current workflow reference pins an artifact digest, not a script-version ID: preserve the existing selection of the maximum retention among the tenant's READY versions of that digest, then clamp it to the effective namespace policy and freeze the result for this attempt. A zero policy withholds new forward script leases without consuming an attempt. Policy changes must not prevent completion or compensation/reconciliation of work already admitted; their retained evidence follows the policy admitted with the originating work, rather than reopening a new forward admission decision.

The forward admission also inspects its immutable compensation and reconciliation activities. If either is a script, select and freeze its own digest's retention before admitting the forward effect, even when the forward activity is external. Store at most three positive day counts: `scriptRetentionDays`, `compensationScriptRetentionDays` and `reconciliationScriptRetentionDays`, with `scriptRetentionPolicyVersion: 1`. Zero withholds any new forward lease that would create one of these script obligations. A subsequent compensation/reconciliation lease inherits the matching field from its originating forward attempt and stamps that value as its own `scriptRetentionDays`; it does not consult a later ceiling. A missing version marker identifies a legacy admission. A version-1 record missing a required pin is an invariant failure, not permission to fall back to legacy behavior. These bounded journal fields describe the admission decision and add no executable content or secret value.

An execution report resolves its tenant, namespace, run, node, attempt and digest against that durable lease before reading the pinned retention. The first stored report assigns its expiry using that pinned duration; replay preserves the first record and expiry, regardless of a later policy decrease. Existing immutable lease events without the field are explicitly grandfathered under the prior retention-selection semantics, and existing execution rows are unchanged. New writers must always stamp the field; enforcement rollout must not claim that older writers enforce the new admission rule. An execution report with no workflow-attempt tuple is a separate record admission subject to current policy; a partial tuple is invalid. Tests must include lowering the ceiling to zero between lease and report, a subsequent forward lease being withheld, old lease compatibility, and completion/compensation at the lowered ceiling.

## Amendment (2026-11-15), accepted 2026-11-15 (Owner decision 2026-11-15-16)

Amendment accepted 2026-11-15, Owner decision 2026-11-15-16. The owner chose to keep it as a section of this ADR ("Emenda no
Architecture decision 0027"), an exception to rule 2 of `docs/adr/README.md`, which would have put it in a new ADR. The owner decided what it
builds on 2026-11-15: step logs get a quota of their own ("Quota separada", Owner decision 2026-11-15-5) and every stored step-log
row is charged 128 bytes ("Cobrar 128 bytes/linha", Owner decision 2026-11-15-6). It serves design 041 (step logs) and Architecture decision 0084;
nothing above this section changes for the resources it already covers.

1. **A resource.** `tenant_step_log_bytes`: tenant aggregate; the retained bytes of step-log rows (design 041); kind
   storage, unit bytes, maximum the byte maximum of `tenant_log_bytes`, default and default ceiling 1 GiB (the value of
   `tenant_log_bytes`, until the owner sets another). A write over it stores no step-log line and is counted where the
   reader of the run sees it (on the attempt's stream for worker lines; on a metric for a skipped script-output marker);
   it never truncates text to fit (the prefix rule of "Logs cannot obstruct terminal state"
   is for terminal reports, and a step log is lossy by Architecture decision 0084). It never blocks a terminal state: no terminal report
   writes a step-log row except the script-output marker, which is skipped when it does not fit.
2. **A class.** `step_log`, beside `content`, `log` and `protected_system`: the text columns of `step_log_lines` and its
   per-row charge. `tenant_log_bytes` keeps the build, test and execution logs and the other diagnostic text it covers
   today.
3. **Accounting.** `tenant_retained_usage` gains `step_log_bytes` and `quota_transaction_deltas` gains `step_log_delta`.
   `sagat_quota_row_delta` routes the class `step_log` to the new delta (today every class but `content` goes to the log
   delta, `20261024000000_durable_quotas.up.sql:231-238`) and raises on a class it does not know; `sagat_quota_add_delta`
   gains the step-log delta as a new last argument with a default of 0, so that its present callers, the blob trigger
   included (`:268, :273`), keep working; the finalizer's loop also picks rows whose only non-zero delta is the step-log
   one (`OR step_log_delta <> 0`, beside `:305-308`). The finalizer gains a branch: when the step-log delta is positive,
   it takes the shared fence `quota-policy:tenant_step_log_bytes:<tenant>` and works out the limit as it does for logs;
   a transaction that charges several classes takes their fences in the order content, log, step-log, then the usage row;
   past the limit it raises `tenant_step_log_quota_exceeded`, which the store maps to a typed refusal beside the
   existing ones. `quota_accounting_control` gains `step_log_enforcement_enabled`, true from the migration that adds it:
   a step log has no terminal fallback to wire first. The runtime role reads none of these tables directly; two
   `SECURITY DEFINER` functions of the existing pattern (fixed `search_path`, trusted owner, `EXECUTE` to `sagat_app`)
   give it what it needs: `sagat_quota_step_log_allowance(tenant)` (usage, limit and whether it is enforced, without a
   lock, for the ingest's early check) and `sagat_quota_lock_step_log_usage(tenant)` (the same under the usage row's lock,
   after the step-log fence, for the script-output marker, through `take_log_prefix`).
4. **A measurement kind.** `fixed_octets`, a constant charge per row whatever the value, allowed only on a `NOT NULL`
   variable-size column so that the manifest test compares it; `step_log_lines.level` carries 128. A row is charged its
   text plus 128, so every row costs at least 128 bytes. `sagat_quota_measure` gains the branch and the manifest test
   learns the kind and the class.
5. **Retention.** Unchanged: a step-log stream keeps the retention it was created with (Architecture decision 0084 decision 8).

Considered options. (1) A separate resource and class, as above: chosen by the owner (Owner decision 2026-11-15-5). (2) Step logs
inside `tenant_log_bytes`, stopping at 90% of it: not chosen; approximate under concurrency, and the other log writers
lose part of their allowance. (3) Sharing `tenant_log_bytes` as it is: not chosen; steps that log a lot leave script,
dispatch and connector errors stored empty for the retention period. For the row charge, (1) a fixed 128 bytes per row:
chosen (Owner decision 2026-11-15-6); (2) no charge with a written bound: not chosen, a quota bypass is release-blocking
(constitution V); (3) one row per batch: not chosen for 0.3.0 (Owner question 041-004).

Consequences. A tenant's default allowance for retained diagnostic text grows from 1 GiB to 2 GiB (1 GiB of
`tenant_log_bytes` and 1 GiB of `tenant_step_log_bytes`); every classified write's finalizer has one more branch and its
loop one more condition; a step-log row costs at least 128 bytes of the tenant quota, so it holds fewer short lines (the
attempt and run byte ceilings of design 041 measure the text only). This section amends in place an ADR that is accepted
and implemented, as the owner asked (Owner decision 2026-11-15-16, an exception to `docs/adr/README.md` rule 2).

Built by design 041: Task 041-4 (the resource), Task 041-5 (the column, the delta, the class, the kind, the routing, the finalizer
branch, the control flag, the two functions, the typed refusal, the manifest and its test), Task 041-6 (the ingest's early
check), Task 041-13 (the step-log fence and lock in `take_log_prefix` for the script-output marker). Enforced by the manifest test with the new kind and
class, a finalizer test of the new branch, and the runtime-role bypass tests of this ADR extended to the new column.

Note (2026-11-16, Owner decision 2026-11-16-7): design 041 writes the script-output marker in a transaction of its own, right after
the script report commits, through the unlocked `sagat_quota_step_log_allowance` and the finalizer like any step-log
row; a marker refused at the limit is skipped and counted. So `sagat_quota_lock_step_log_usage` of item 3 is not built,
`take_log_prefix` keeps its present form, and item 1's "the script-output marker, which is skipped when it does not fit"
holds without a lock.

Note (2026-11-19, Owner decision 2026-11-19-1): [Architecture decision 0095](ADR-0095-the-last-step-log-records-of-an-attempt-ride-on-its-report.md),
Proposed, would let a report store its attempt's last step-log rows in its own transaction; item 1's rule that a step-log
charge never blocks a terminal state would then hold by one re-run of the report without those rows. Item 1 is unchanged
until that ADR is accepted.

Note (2026-11-20, Owner decision 2026-11-20-15): the owner accepted Architecture decision 0095 and Architecture decision 0097 ("Accept both"). Item 1's clause "no
terminal report writes a step-log row except the script-output marker" is superseded by Architecture decision 0095: a report may store its
attempt's last step-log rows in its own transaction, and item 1's rule that a step-log charge never blocks a terminal
state holds by Architecture decision 0095 decision 5 (a carry that fails its report is dropped by one re-run of the report without it).
For the class `step_log`, the charge half of item 3 (a charge to `quota_transaction_deltas.step_log_delta` and the
finalizer at commit) and the rule that the usage counters never go below zero are superseded by Architecture decision 0097: the folded
usage may go below zero while the usage (the folded usage plus what the leases hold) never does.

### Amendment of the Amendment (2026-11-20), accepted 2026-11-20 (Owner decision 2026-11-20-16)

Amendment accepted 2026-11-20, Owner decision 2026-11-20-16 ("Amend Architecture decision 0027", design 041's Owner question 041-040, option (a)). The owner
chose its direction on 2026-11-20 ("Cortar custo, depois limite absoluto", Owner decision 2026-11-20-1, design 041's Owner question 041-039 (a)) and
kept it as a section of this ADR, an exception to rule 2 of `docs/adr/README.md`, as Owner decision 2026-11-15-16 granted for the
first Amendment. It replaces item 3's sentence "`sagat_quota_row_delta` routes the class `step_log` to the new delta"
and item 4's per-row reading of the 128-byte charge as follows; items 1, 2 and 5 and the rest of items 3 and 4 are
unchanged except as the Note above says.

- **Step-log rows are charged once per insert statement, not once per row.** `step_log_lines` has no per-row
  measurement trigger and no per-row flush trigger on `INSERT`. A statement-level `AFTER INSERT` trigger over the
  statement's transition table (`REFERENCING NEW TABLE`), `SECURITY DEFINER` with a pinned `search_path` like the other
  quota trigger functions and enabled `ALWAYS`, sums for each tenant what `sagat_quota_measure` measures for each row's
  `message`, `exception` and `fields` (`octet_length_utf8`) and `level` (`fixed_octets`, 128), the same measurement the
  per-row release applies, and charges that sum once per tenant to the inserting writer's own step-log quota lease, as
  [Architecture decision 0097](ADR-0097-the-step-log-quota-is-charged-to-exact-per-tenant-leases-never-to-the-usage-row-at-commit.md)
  states it (decisions 1 to 4: the lease of the tenant and the server backend, refilled from the usage row only when it
  is short). The charge is measured by the database from the rows stored, never passed by a caller, so no writer can
  under-charge or skip it. No step-log delta is written to `quota_transaction_deltas` on insert.
- **No deferred flush on insert.** The deferred flush that a step-log delta would have queued at commit is replaced by
  Architecture decision 0097: an insert of step-log rows queues no flush and does not take the tenant's `tenant_retained_usage` row at
  commit; the usage row is locked for the class `step_log` only by a refill (the top-up after a report included, which
  replaced the ensure before it: Owner decision 2026-11-20-18), a release, an idle reclaim or a limit change (Architecture decision 0097).
- **Release stays per row.** The purge's `DELETE` keeps the per-row `AFTER DELETE` delta and flush triggers, so what is
  released equals what is deleted; the purge is off the hot path. The finalizer's step-log branch, reached then only by a
  release, lowers the folded usage under the usage row without taking any lease (Architecture decision 0097 decision 5).
- **Enforced by** the manifest test, taught that the class `step_log` is measured by this shape; a test that an insert of
  ten lines charges the writer's lease their text plus 1,280 bytes and queues no flush, and that their purge releases the
  same; a property test that the charge of any inserted lines equals the release of their delete; and the runtime-role
  bypass tests of this ADR extended to the statement trigger and the lease table (design 041, Task 041-5 and Task 041-36).

Why: design 041's carry stores an attempt's last lines in the report transaction, under the run lock; the first carry
spike (Task 041-35, `docs/specs/041-step-logs/validation-report.md`, 2026-11-20) measured the per-row trigger and per-row deferred
call as part of a carry that added +40.6% and +23.7% to the completion p99, and the second diagnosis (Decision 041-106) measured
the queue on the usage row at commit. Consequence: the step-log class is the one class measured per statement and
charged to leases; the generator does not write its triggers (the migration of design 041's Task 041-5 does).

Considered options (Owner question 041-040): (a) this text, a section of Architecture decision 0027: chosen by the owner (Owner decision 2026-11-20-16); (b) the same
moved into Architecture decision 0097: not chosen, the measurement belongs with the resource and class it amends; (c) accept with changes:
not chosen.

## Amendment (2026-11-26): the `workflow_stream` class, accepted 2026-11-26 (delegate, Owner decision 2026-11-24-4)

Amendment accepted 2026-11-26 under Owner decision 2026-11-24-4, at the coordinating session's request, as a section of
this ADR like the two before it (the exception to rule 2 of `docs/adr/README.md` that Owner decision 2026-11-15-16 first granted). It
serves feature 026's Workflow Streams (its Decision 026-007, Task 026-071) and Architecture decision 0068 decision 4; nothing above changes
for the resources it already covers.

1. **A resource.** `tenant_stream_bytes`: tenant aggregate; the retained bytes of Workflow Stream events
   (`run_stream_events.data`); kind storage, unit bytes, maximum the byte maximum of `tenant_log_bytes`, default and
   default ceiling 1 GiB (the value of `tenant_step_log_bytes`, until an operator sets another). A batch that does not fit
   is refused whole with the stream's typed refusal and stores nothing; it never truncates an event, never blocks a
   terminal state (no terminal report writes a stream event), and never consumes `tenant_content_bytes`, so a runaway
   stream cannot fail unrelated run completions.
2. **A class.** `workflow_stream`, beside `content`, `log`, `step_log` and `protected_system`: the column
   `run_stream_events.data`, measured as `octet_length_utf8` of its canonical text, plus a fixed 128 bytes per row (the
   `fixed_octets` kind of the first Amendment, on `run_stream_events.channel`), so that a flood of tiny events is charged
   for what each row costs.
3. **Accounting, as the step-log class after the Amendment of the Amendment.** A statement-level `AFTER INSERT` trigger
   over the transition table sums the measurement per tenant and charges it once per statement to the inserting writer's
   own stream lease, under Architecture decision 0097's lease rules (decisions 1 to 5) applied to the resource `tenant_stream_bytes`; no
   delta is queued on insert and the tenant usage row is not taken at commit. The purge's `DELETE` releases per row with
   the per-row delta and flush triggers. `quota_transaction_deltas` gains `stream_delta` and the finalizer a branch for
   it, reached only by a release; `sagat_quota_row_delta` routes the class `workflow_stream` to it; a transaction that
   charges several classes takes their fences in the order content, log, step-log, stream, then the usage row.
4. **Retention.** A stream keeps the retention of its namespace's `stream_retention_seconds` from the time the purge pass
   first sees the run terminal (feature 026, Decision 026-008).
5. **Enforced by** the manifest test, taught the class and its statement-level shape; a test that an append of ten events
   charges the writer's lease their bytes plus 1,280 and queues no flush, and that their purge releases the same; the
   property test that a charge equals its release; the runtime-role bypass tests extended to the stream trigger and lease
   (feature 026, Task 026-071).

Considered options: (a) a class and resource of their own on the step-log model, chosen: a runaway stream cannot exhaust
the content quota, and the hot-row cost that design 041 measured on the usage row is avoided; (b) charging
`tenant_content_bytes`, as the first draft of feature 026 did: rejected, one agent's token stream could fail other runs'
completions with `STORAGE_QUOTA_EXCEEDED`; (c) sharing the step-log resource: rejected, a stream and the step logs of the
same run would compete for one allowance with different readers and retention.

## Implementation slices and ownership contract

1. **Shared policy and manifest:** domain resource names/units/ranges; application ports and typed rate result; migration, durable usage/rate state, exhaustive classification manifest and backfill tests; existing quota REST/CLI/OpenAPI views. Own `domain/quota.rs`, `application/quotas.rs`, `infra-postgres/quotas.rs`, new `infra-postgres/content_usage.rs` and migration. Preserve Task 010-040 activity lock hierarchy and broker resource arms.
2. **Event rate and retention:** `application/events.rs`, `infra-postgres/events.rs::admit_within`, connector ingestion/checkpoint paths, script author/publication/test/execution retention checks. Coordinate with the Architecture decision 0026 endpoint snapshot lock owner. Start with a real two-store last-token race, duplicate non-charge and connector no-ack regression.
3. **Content and logs:** wire every manifest content/log owner, including `definitions.rs`, `versioning.rs`, `scripts.rs`, `execution.rs`, `signals.rs`, `events.rs`, `connectors.rs`, `secrets.rs`, `blobs.rs` and `maintenance.rs`; quota-safe asynchronous terminal results/reservations; all purge decrements. Do not enable the content resource after implementing only inbox/scripts.
4. **API admission:** add one shared application admission port and an exhaustive use-case/route inventory; wire authenticated canonical namespace entry points once per request. Contract tests cover an ID route and a named namespace route that target the same bucket across two server instances.

Public metrics use closed resource/outcome labels (`quota_exceeded_total`, rate admitted/refused, log truncation). Do not label metrics with tenant, namespace, activity, object ID or payload. Policy changes remain transactionally audited; denials retain bounded audit behavior. Quota responses may expose authorized tenant usage and effective limit, never content.

## Completion evidence required

- Schema manifest coverage and exact migration backfill, including existing tenants already above the default; forward/rollback safeguards.
- Two independent store/server instances racing the last byte/token, concurrent ceiling decrease, rollback/audit failure, and cross-tenant isolation.
- Content-addressed reuse, duplicate events/commands/completions, shrinking edits, expired-record/count-based purge, and external late-PUT cleanup accounting.
- Full log quota still allows build/test/step terminal state, audit and outbox; UTF-8 truncation and retry non-charge.
- Content quota exhaustion has a proved terminal/reservation path for asynchronous outputs/artifacts, including timeout races; no silently stuck lease or BUILDING job.
- Namespace API rate uses canonical authorized scope and does not debit another tenant. Event rate refusal leaves broker checkpoint/ack unchanged.
- Retention ceiling, minimum replay window, policy lowering and preservation of already stored expiry/pending inbox records.
- A bounded hot-tenant/multiple-tenant benchmark for the new usage/rate locks. Publish measured behavior rather than carrying forward the old quota benchmark as proof.

Task 009-037..T009-040 complete these slices and Requirement 009-006's engineering baseline. Evidence includes
the exhaustive manifest and migration guards; enabled-by-default durable-execution, security,
script and event suites; two-server HTTP admission tests; and the 2,000-operation quota benchmark
recorded in `docs/specs/009-security-multitenancy/plan.md` and `tests/performance/reports/durable-quotas.md`.
Tier sizing and regulatory retention decisions remain separate under G42.

## Initial shared-core handoff

The first implementer owns the new core modules/migration/manifest and the narrow domain/application/PostgreSQL quota changes only. No event/runtime/API integration edits overlap this slice. The coordinator owns shared OpenAPI, frontend generation and integration-target registration. Implement core contracts and their PostgreSQL tests before assigning integration owners.

| Resource | Valid scalar range | Provisional default/initial ceiling |
|---|---|---|
| `tenant_content_bytes` | 0 through 2^50 bytes | 10 GiB |
| `tenant_log_bytes` | 0 through 2^50 bytes | 1 GiB |
| `api_requests_per_second` | 0 through 1,000,000 | 100/s, burst 200 |
| `events_per_second` | 0 through 1,000,000 | 1,000/s, burst 2,000 |
| `event_retention_seconds` | 0, or 60 through 2,592,000 | 2,592,000 (existing 30-day maximum) |
| `script_retention_days` | 0 through 365 | 365 (existing maximum) |

These defaults were engineering bounds and are now the ratified single default tier (owner, 2026-10-16); commercial tiers wait for a billing model. Existing count resources retain their current ranges/defaults. Zero means disabled new admission; a zero rate returns the non-retryable hard quota verdict, while temporary token depletion returns a retryable rate verdict. A zero log limit stores no new log bytes. Existing over-limit content is not erased. Retention resource `used` and rate resource `used` are absent in the existing quota response: they are admission policies, not misleading live-object counts. Byte resources expose exact charged bytes via `used`; the fixed two-second rate burst is part of the contract and does not need another tenant setting.

Minimal public application types/ports (names may follow local style; semantics and ownership must remain):

```rust
pub struct RetainedUsage {
    pub content_bytes: u64,
    pub content_reserved_bytes: u64,
    pub log_bytes: u64,
}

pub enum RateDecision {
    Admitted,
    Refused { retry_after_secs: u32 },
}

pub trait NamespaceApiAdmission: Send + Sync {
    fn admit_namespace_request(
        &self,
        tenant: TenantId,
        namespace: NamespaceId,
    ) -> impl Future<Output = Result<RateDecision, StoreError>> + Send;
}
```

`NamespaceApiAdmission` owns its short transaction. Callers must already have resolved and authorized the namespace, and the adapter verifies `(tenant, namespace)` belongs together. Do not accept a caller-supplied rate or application timestamp. Event admission deliberately does **not** use this separate-transaction port: its bucket helper receives the already open inbox transaction. Rate refusal can map to the existing `AppError::Busy`; zero policy maps to `QuotaExceeded`. Domain quota helpers add `maximum(resource)`, explicit unit/kind and `has_usage(resource)` rather than applying the legacy scalar `MAX_LIMIT` to bytes.

Private PostgreSQL shared primitives accept `&mut PgConnection` so existing `Transaction` callers compose without adapter types entering the application/domain:

```text
lock_policies(conn, tenant, namespace?, ordered_resources) -> ResolvedPolicies
apply_content_delta(conn, tenant, content_delta: i64, reserved_delta: i64) -> ()
take_log_prefix(conn, tenant, already_stored_bytes: u64, redacted: &str)
    -> { text: String, truncated: bool }
take_event_rate(conn, tenant, namespace, source: optional typed endpoint/connector key)
    -> RateDecision
check_event_retention(conn, tenant, namespace, requested: Duration, skew: Option<Duration>) -> ()
check_script_retention(conn, tenant, namespace, requested_days: u16) -> ()
```

`ResolvedPolicies` is private to the adapter and may only be constructed while holding the shared policy fences in the same transaction. Primitives must not accept an externally pre-read effective limit. `apply_content_delta` uses checked arithmetic, refuses underflow/corrupt counters, and allows a negative/net-zero delta even above a lowered ceiling. Log prefix storage and its exact delta are committed together; a caller cannot reserve log bytes and forget to persist/release them. Finish all non-usage row-lock work before the aggregate usage update. Resource locks are acquired in stable resource-name order; usage rows are acquired in content-then-log order. Multi-tenant maintenance splits transactions or sorts tenant UUIDs before taking usage locks.

Bucket implementation uses microtokens: one request costs 1,000,000 units; capacity is `2 * rate * 1,000,000`. Read `clock_timestamp()` once after locking its state row. Refill is `min(elapsed_us, 2_000_000) * rate`, capped at capacity, with checked integer arithmetic and nonnegative elapsed time. Compute retry seconds by ceiling division, minimum one. No process clock or float decides admission. Namespace and source bucket checks occur before either decrement; a refusal rolls back both. Policy lowering clamps the bucket to current capacity, and source policy comes from its row read in this transaction. A duplicate bypasses both event buckets.

Core tables are `tenant_retained_usage` (one tenant row with nonnegative retained/reserved/log counters) and `quota_rate_buckets` (tenant, namespace, closed resource/source kind, source UUID or nil, microtokens, database update time). A source UUID never comes from an arbitrary request string: only a stored endpoint/connector identity can select it. Add durable blob reservation size to the catalog rather than deriving old reservations from a changed process configuration. Administrative policy writes share the new resource fences. Migration rollback refuses while byte reservations or non-default new policies would be silently discarded; document the exact migration policy and prove it.

The first test matrix is deliberately small but consequential: (1) resource ranges and units; (2) exact manifest/backfill on all current tables; (3) last-byte race with rollback and concurrent ceiling decrease; (4) last-token race across two store instances plus database-time refill and restart; (5) zero/full log quota with multibyte UTF-8 prefix and release; (6) retention ceiling plus `2 * skew + 60 seconds`. Integration owners then add the per-slice terminal/replay/connector/API tests listed above. The shared core alone did not close Task 009-039 or Requirement 009-006; the integrated consumer, terminal-state, API-admission and benchmark evidence recorded by Task 009-039/T009-040 completes that baseline.
