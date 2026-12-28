---
title: "Runbook: events, webhooks and messaging (feature 004)"
type: runbook
area: runbooks
date: 2026-10-09
summary: "For the people who connect the platform to the outside world: providers that post events, brokers that carry them, and receivers that want to hear what the platform did."
---

# Runbook: events, webhooks and messaging (feature 004)

For the people who connect the platform to the outside world: providers that post events, brokers that carry them, and receivers that want to hear what the platform did. It covers how to set each of them up, how to sign and verify, what the platform does when something is down, and what to look at. Design: [`docs/adr/ADR-0012-events-pass-through-a-durable-inbox-and-delivery-table.md`](../adr/ADR-0012-events-pass-through-a-durable-inbox-and-delivery-table.md); decisions and gaps: [`docs/specs/004-events-webhooks-messaging/research.md`](../specs/004-events-webhooks-messaging/research.md); the message contracts: [`events.asyncapi.yaml`](../../contracts/events.asyncapi.yaml) and [`docs/architecture/event-schema-evolution.md`](../architecture/event-schema-evolution.md); the engine's own runbook: [`execution-engine.md`](execution-engine.md).

## 0. What is promised, and what is not

- **An event the platform answered `202` for is durable**: it is a row in the inbox, committed. It is dispatched to every trigger and every waiting step it matches; each effect (a run started, a step woken) happens **once** per event, however the dispatcher is interrupted or repeated.
- **Events are deduplicated** by `(tenant, namespace, source, event id)` for the window of the endpoint or connector (24 hours by default; for a webhook never less than twice the signature skew and a minute). After the window the same id is a new event and starts its runs again. A repeat of the same body is answered `202` with `status: DUPLICATE`; the same id with a different body is `409 EVENT_ID_REUSED`.
  For API events this conflict is visible only to the original publisher. Other callers
  see a duplicate for either body. Events admitted before the publisher was recorded
  also return a duplicate. Use a fresh event id for a new event. Upgrade every API
  instance before relying on this protection. The nullable publisher column requires
  a brief exclusive lock during migration. For rollback, stop new API admissions and
  wait for the deduplication window and normal cleanup. The down migration refuses
  to remove a publisher still in use.
- **Nothing is ordered.** Two events of one correlation key can be dispatched in either order. A workflow that needs order carries a sequence number in the event and checks it.
- **Outgoing webhooks and broker subscriptions are at-least-once.** A receiver can see the same delivery twice (the worker died after the receiver or broker acknowledged it, or the acknowledgement was lost). Every attempt carries the same delivery id; use it to drop repeats.
- **A message is acknowledged to its broker only after the event is in the inbox.** A crash in between means the broker delivers it again, and the inbox recognises it.
- The platform does **not** promise exactly-once *delivery* to or from anything outside it.

## Reading retained values: breaking response change in feature 016

Inbox event details return `dataDisclosure`, size and structure by default; `data` is absent.
Dead-letter details return `bodyDisclosure`, size, header count and structure; `body` and `headers`
are absent. Dead-letter lists never include bodies or header values, even with a reveal query.
An opaque answer is expected for non-JSON or truncated retained bytes.

To reveal detail values, send `reveal=pii` and hold `event:read`, current
`payload:read-internal` and an explicit payload reveal grant in the resource's namespace.
Administrators also need the grant. Each successful reveal commits one `payload.pii_revealed`
audit record before returning values. Failure of that audit returns no value. An absent or revoked
grant returns `403 PII_REVEAL_NOT_GRANTED`. Responses are `private, no-store`.

Clients that assumed `data`, `body` or `headers` were always present must handle the structural
answer. All event data is PII as a whole until event type schemas exist; workflow field annotations
do not classify the inbox. Redrive, discard, ingestion and acknowledgements are unchanged.
See [payload classification](payload-classification.md) for grant management and incident steps.

## 1. Receiving events from a provider (signed webhook)

### 1.1 Set up

1. Store the shared secret in the namespace (any value up to 16 KiB; **at least 16 bytes are required** — a shorter secret verifies nothing — and 32 random characters are recommended, such as `whsec-` and 32 of them): `PUT /v1/namespaces/{ns}/secrets/provider-signing` with `{"value": "…"}`. Needs `secret:manage`; the secret is sealed with the key ring (`SAGAT_SECRETS_KEYS`) and never shown again.
2. Create the endpoint: `POST /v1/namespaces/{ns}/event-endpoints` with `{"slug": "billing", "secretName": "provider-signing"}`. Optional: `defaultEventType` (used when the provider sends no type), `dedupeTtlSeconds`, `skewSeconds` (default 300), `maxBodyBytes` (at most 240 KiB), `ratePerSecond`, `status` (`ACTIVE` or `PAUSED`). Needs `event:manage` and permission to use the secret. The response has `webhookPath`: `/v1/webhooks/{id}`. The id is random and is the only thing in the URL; give the provider the full URL.
3. Tell the provider how to sign (1.2). Give it nothing else.

The slug names the **source** of the events (`event.source` in the workflow, `source` in the triggers). It must be unique among the endpoints and connectors of a namespace; `api` and `cron` are reserved.

### 1.2 Signing

The signature is `v1=` and the lower-case hex HMAC-SHA256, under the secret, of these bytes:

```text
octopus-event-in-v1\n{timestamp}\n{event id}\n{event type}\n{subject}\n{correlation key}\n{body}
```

The type, the subject and the correlation key are the values you send in the headers below, **as you send them**: an absent one is the empty string, and the endpoint's default type is not something you signed (a request that names no type signs an empty one). The signature therefore covers what decides which workflows start and which waits wake, as well as the payload, and a proxy that changes a header changes the signature. None of these values can contain a newline.

```sh
SECRET='whsec-…'; HOST=https://platform.example.com; ENDPOINT=<id>
body='{"invoice":"INV-1","amount":150}'
ts=$(date +%s); id="evt-$(uuidgen)"; type=invoice.paid; subject=''; key=INV-1
sig=$(printf 'octopus-event-in-v1\n%s\n%s\n%s\n%s\n%s\n%s' "$ts" "$id" "$type" "$subject" "$key" "$body" \
      | openssl dgst -sha256 -hmac "$SECRET" -hex | sed 's/^.* //')
curl -sS -X POST "$HOST/v1/webhooks/$ENDPOINT" \
  -H "X-Octopus-Signature: v1=$sig" -H "X-Octopus-Timestamp: $ts" \
  -H "X-Octopus-Event-Id: $id" -H "X-Octopus-Event-Type: $type" \
  -H "X-Octopus-Correlation-Key: $key" -H 'Content-Type: application/json' \
  --data-binary "$body"
```

(Leave out `X-Octopus-Subject` when the subject is empty, and send exactly the values that were signed.) A test vector to check an implementation against: key `a-secret-of-some-length`, timestamp `1700000000`, id `evt_1`, type `invoice.paid`, subject `subject/1`, correlation key `ord-7`, body `{}` gives `v1=552996eb858bb3ef71451dbeeb116324e3094fcb4c711cb56cf759d3e061eaec`.

- The body is a JSON object of at most 240 KiB (or the endpoint's lower limit), sent **exactly** as signed.
- The timestamp is seconds since the epoch and must be within the skew of the platform's clock in either direction. Keep clocks in sync (NTP); a provider whose clock is minutes off gets `401`.
- `X-Octopus-Event-Id` is the provider's own id for the event. Retrying the same event **must** reuse it.
- A header may carry up to four signatures (comma separated, at most 512 bytes in all); more is refused before anything is computed.
- Optional: `X-Octopus-Event-Type` (required unless the endpoint has a default), `X-Octopus-Subject`, `X-Octopus-Correlation-Key` (what waiting steps match on).

### 1.3 Answers

| Status | Meaning | The provider should |
|---|---|---|
| `202` `ACCEPTED` | The event is durable. | Stop. |
| `202` `DUPLICATE` | It was already admitted (a retry, or a replay within the window). | Stop. |
| `401` | **One answer for everything**: unknown endpoint, missing or malformed header, bad or stale signature, no usable secret. Deliberately says nothing more. | Check the secret, the clock and the signed bytes. The operator sees the reason in the audit trail and the `webhook_rejected_total{reason}` counter. |
| `409` `EVENT_ID_REUSED` | The id was used for a different body inside the window. | Use a new id for a new event. |
| `413` | The body is over the endpoint's limit. | Send less. |
| `422` | Verified, but not an event: the body is not a JSON object, or the type is missing, or a header is not usable. | Fix the event. |
| `429` + `Retry-After` | Over the endpoint's rate, or the platform's backlog of undispatched events for the tenant is full. | Wait that long and retry the same event with the same id. |
| `503` | The endpoint is `PAUSED`. | Retry later. |
| `5xx` | The platform could not decide (a database error while verifying counts: it is never a verdict on the request). | Retry. |

### 1.4 Rotating the secret

1. Put the new value under the **same name** (`PUT …/secrets/provider-signing`): it becomes the newest version.
2. The platform tries the **three newest versions**, so requests signed with the old value keep verifying. Move the provider to the new value at leisure; a provider may even send both signatures, comma separated (`v1=aaa…,v1=bbb…`).
3. A version older than the third newest is no longer tried. **Putting the secret twice more is therefore not a way to revoke a leaked one while it is still among the three newest; if a secret leaked, delete it** (`DELETE …/secrets/provider-signing`: events then get `401` and the platform logs an error until you create it again with a new value) **and create it anew.**

### 1.5 Pausing and removing

`PUT` the endpoint with `"status": "PAUSED"` to answer `503` without losing anything already admitted. `DELETE` removes the endpoint (the URL then answers `401`); events already in the inbox are still dispatched.

## 2. What an event does

- **Triggers.** A workflow lists triggers in its definition: `"triggers": [{"kind": "webhook", "endpoint": "billing", "eventType": "invoice.paid", "filter": "data.amount > 100"}, {"kind": "message", "connector": "orders"}, {"kind": "event", "source": "api", "eventType": "order.created"}, {"kind": "cron", "cron": "0 2 * * *", "timezone": "Europe/Lisbon"}]`. `webhook` names the slug of an endpoint, `message` the slug of a connector, `event` matches an event of a type from any source (or from the `source` given), `manual` is a person or the API starting it, `cron` is a schedule (five fields). They are registered when a version is published and follow the workflow's latest published version. Each matching event starts **one** run per trigger; the input of the run is `{"event": {id, source, type, subject, correlationKey, occurredAt, receivedAt}, "data": <body>}`. A `filter` (a side-effect-free condition over `event` and `data`) that is false, or cannot be evaluated on the event, starts nothing.
- **Waiting steps.** A `waitEvent` node waits for an event type and a correlation key (`correlationExpr`), with a timeout. The first matching event wakes it, once; the step's output is the event document, and the delivery is recorded as evidence. `lookbackMs` lets a wait also take an event that arrived up to that long **before** the wait began (events that come early are not lost), but only as far back as the event is still remembered: the window of its source (24 hours for a connector and by default for an endpoint; an endpoint's `dedupeTtlSeconds` goes up to 30 days). A longer look-back than the window finds nothing older than the window. Waits are matched on type and correlation key from **any** source, including `api`: anyone with `event:publish` can wake one, as anyone with `run:operate` can already signal the run. A timeout and an event that arrive together decide by who commits first.
- **Cron.** Evaluated by the dispatcher with the trigger's time zone. A tick starts a run under a key derived from the tick, so two replicas starting the same tick start one run. **Ticks missed while the platform was down are coalesced into one** (a platform that was off for an hour fires once on return), and a start that fails is retried after 30 seconds. **The legacy pass stops after the handover (feature 018).** Every cron trigger is also a schedule (`origin` `TRIGGER`, [`schedules.md`](schedules.md) section 6) that fires the same tick under the same key; until the handover both passes run and one run starts per tick. **The handover is automatic after a deployment** (Architecture decision 0091): a one-shot job runs `control-plane schedule-trigger-handover --auto` (the compose service `schedule-trigger-handover`; in Helm a Job of each release, [`schedule-trigger-handover.yaml`](../../infra/helm/templates/schedule-trigger-handover.yaml)) and hands over once the database finds the fleet stable and converged. With the job switched off (`schedules.autoHandover.enabled: false` in Helm, `SAGAT_SCHEDULES_AUTO_HANDOVER=false` in compose) an operator runs `control-plane schedule-trigger-handover --apply` ([`schedules.md`](schedules.md#61-before-the-handover-the-job-the-role-and-the-opt-out) 6.1 and [6.2](schedules.md#62-the-handover-step-by-step)). After the handover `cron_pass` of every engine of this release stops starting anything (it reads the state at most every two seconds; a failure to read it leaves the pass running, because a tick fired twice starts once and a tick not fired is lost). The `cron_*` metrics keep their names and labels; they stop rising after the handover, and `schedule_actions_total{kind="scheduled"}` carries the ticks.
- **Publishing from your own code** needs no signature: `POST /v1/events` with a bearer token (`event:publish`) creates an event with source `api`. The window (`dedupeTtlSeconds`) is between a minute and 30 days, 24 hours by default. **Who published an event is in the audit trail** (`event.published`, once per event admitted, resource `api/{id}`), because the runs it starts are attributed to the engine and the event itself is purged with its window.

Look at what became of an event: `GET /v1/namespaces/{ns}/events/{source}/{eventId}` (`event:read`) gives its status (`PENDING`, `DISPATCHED`, `DEAD`), attempts, last error (never the payload) and the deliveries — which run each trigger started, which step each wait woke.

## 3. Reading messages from Kafka, SQS and NATS (connectors)

A connector is read by the engine (`execution-engine`): **every replica runs a reader for every active connector**, and the replicas share the work through the broker — a NATS durable consumer and an SQS queue hand each message to one of them, and every Kafka partition is read by whoever holds its lease. The `ratePerSecond` of a connector is therefore a limit **per replica**. Create one with `POST /v1/namespaces/{ns}/connectors`:

| `kind` | `settings` | Credentials secret (JSON object, optional) |
|---|---|---|
| `NATS` | `{"servers": ["tls://nats.example.com:4222"], "stream": "ORDERS", "consumer": "sagat-orders", "filterSubject": "orders.>"}` (the JetStream stream must exist; the platform creates the durable pull consumer) | `{"creds": "<.creds file>"}`, or `{"token": "…"}`, or `{"user": "…", "password": "…"}` |
| `KAFKA` | `{"servers": ["tls://kafka.example.com:9093"], "topic": "orders", "startFrom": "earliest"}` | `{"username": "…", "password": "…", "mechanism": "PLAIN" \| "SCRAM-SHA-256" \| "SCRAM-SHA-512"}` |
| `SQS` | `{"queueUrl": "https://sqs.eu-west-1.amazonaws.com/123/orders", "region": "eu-west-1"}` | `{"accessKeyId": "…", "secretAccessKey": "…", "sessionToken": "…"}` |

Common fields: `slug` (the source), `secretName` (the credentials), `defaultEventType` (for messages that name none), `ratePerSecond` (ingest pace, up to 10 000, 200 by default), `status`.

**The message.** The body must be a JSON object (the event data) of at most 240 KiB. The envelope travels in Kafka/NATS headers or SQS message attributes: `eventId`, `eventType`, `subject`, `correlationKey`, `occurredAt`. Without `eventId` the broker's own identity of the message is used (topic/partition/offset, stream sequence or `Nats-Msg-Id`, SQS message id), so a redelivery is recognised either way. Without `eventType` and without a `defaultEventType` the message is set aside.

**What the connector guarantees.** (SQS: a message that is left in the queue — the backlog is full, the database is down — is received again after its visibility timeout, and the queue counts every receive; the reader waits 5 s, then 10, 20 and 30 s between reads while that goes on, but a queue with a redrive policy of two or three receives will still send such messages to its dead-letter queue. Give the queue a `maxReceiveCount` that outlasts the outages you expect.) The event and the position (Kafka offset) are written in one transaction, and the message is acknowledged (NATS ack, SQS delete, Kafka position moved) only after that. A lost acknowledgement means a redelivery that the inbox answers as a duplicate. A message that cannot become an event — not JSON, not an object, too big, no type, an id reused for another body — is **set aside** as a dead letter in the same transaction and does not hold up what follows. If the tenant's backlog of undispatched events is full the connector stops taking messages and leaves them with the broker.

**Operating it.**

- `GET …/connectors/{id}` shows `health`: `lastError`, `lastMessageAt`, counts consumed and dead-lettered. Counters: `connector_messages_total{kind,outcome}`, `connector_failures_total`, gauge `connectors_running`.
- Dead letters: `GET …/connectors/{id}/dead-letters` (the reason, the broker's position, the first 64 KiB of the message), `…/{deadLetterId}/redrive` puts the message through the connector again (after you fixed the cause, such as the default type), `DELETE …/{deadLetterId}` discards it. At most 1 000 are kept per connector, **the first ones**: once it is full, new poison messages are acknowledged to the broker and counted (`dead_lettered`, and `connector_dead_letters_dropped_total`) but not kept, so look at the ones that are kept, fix the cause and discard them. A message the broker delivers again after it was set aside is not counted again. They hold up to 64 KiB of what was sent until someone discards them.
- **Kafka positions live in PostgreSQL**, not in a consumer group: there is no rebalancing, a partition is read by whoever holds its lease (30 s, renewed), and `startFrom` applies only the first time. If the broker's log no longer reaches the saved position (retention, a recreated topic) the connector restarts from `earliest` and counts `connector_offset_resets_total`.
- Credentials are read when a reader starts; to rotate them, put a new version of the secret and pause and resume the connector (or wait: a reader that fails five calls in a row stops and starts again, which reads them anew; a NATS or Kafka reader that loses its connection does the same). **A password or token is never sent to a server whose address is not `tls://`**: the reader refuses to start, and says so in `health.lastError`. (A NATS `creds` file only signs a challenge and may go either way.) A topic with more than 256 partitions is refused.
- The egress policy of the namespace must allow the bootstrap hosts. The platform's own services (its database, broker, object store, OpenBao and collector) are refused whatever the policy says. **For Kafka the policy must also allow every broker the cluster advertises** (its advertised listeners, as names or addresses): each connection the Kafka client opens goes through a relay in the engine that judges the host it asks for and dials only the addresses the guard checked ([ADR-0157](../adr/ADR-0157-every-kafka-connection-of-a-connector-passes-through-a-guarded-relay.md)). An open connection is judged again every minute, so a policy that narrows takes effect within a minute, and a connection idle for five minutes is closed. A consumer stopped by a refused broker reports `lastError` "the egress policy of the namespace does not allow a broker the Kafka cluster advertises"; a publish fails as denied. A cluster cannot be reached at an IPv6 literal, whether bootstrap or advertised: use names. A broker that does not answer is retried with no end, as before. Refusals are counted by `connector_relay_refusals_total{kind="KAFKA", when="connect"|"recheck"}`. For every broker kind (Kafka, NATS, Redis), a DNS answer for a broker's name that takes longer than 10 seconds is a retryable network failure.

## 4. Telling other systems what happened (outbound subscriptions)

### 4.1 Webhooks

`POST /v1/namespaces/{ns}/webhook-subscriptions` with `{"name": "billing-hook", "url": "https://hooks.example.com/octopus", "secretName": "hook-signing", "events": ["run.finished"], "ratePerSecond": 20, "timeoutMs": 10000}`. Needs `event:manage`. The URL must be `https` (or `http` if the namespace's egress policy says so), must not carry credentials, and must be allowed by the **namespace's egress policy** (egress policy: [`security-governance.md`](security-governance.md)); loopback and private addresses can never be allowed, redirects are never followed, and the policy is applied again at every attempt.

**What a receiver gets.** `POST` with `Content-Type: application/json`, the body `{"id", "type": "run.finished", "time", "data": {"tenantId", "namespaceId", "runId", "workflow", "status"}}`, and the headers `X-Octopus-Signature` (signed like an inbound webhook; **one signature for each of the two newest versions of the secret**, comma separated; the signed bytes are `octopus-event-out-v1\n{timestamp}\n{event id}\n{event type}\n\n\n{body}` — the same scheme as for events you send us, with its own label so that a delivery can never be passed off as an event, and with the type from `X-Octopus-Event-Type`), `X-Octopus-Timestamp`, `X-Octopus-Event-Id` (the same for every subscription the event goes to), `X-Octopus-Event-Type`, `X-Octopus-Delivery-Id` (the same on every attempt of this delivery), `X-Octopus-Attempt` and `X-Octopus-Schema-Version`. Verify the signature over the raw body, reject timestamps further than your tolerance from your clock, and deduplicate on the delivery id. **The URL is shown in full only to those who can manage events**: to others the path and query (which can be the credential of a chat tool) are replaced by `/…`.

**What the platform does with the answer.**

| Answer | Outcome |
|---|---|
| `2xx` | Delivered. |
| `408`, `425`, `429`, `5xx`, a timeout, a network error | Retried with backoff: about 5 s, 30 s, 2 min, 10 min, 30 min, 1 h, 3 h, 6 h, 12 h, then 24 h (jittered ±20 %), at most 12 attempts, about three days in all. `Retry-After` is honoured (capped at 6 h) and never shortens the schedule. |
| anything else (`4xx`, a `3xx` — redirects are not followed) | The delivery is set aside as `DEAD`. |
| a destination the egress policy refuses | Not sent; the refusal is audited (`egress.denied`) and the delivery is retried like a network error, so a policy that is fixed lets it through. |

The body of an answer is **never read, stored or logged**, however long it is; only the status, the outcome and the time are.

**Rate.** `ratePerSecond` (1 to 100) is enforced in the database, across every worker and replica: a worker is offered a subscription only when its slot has come, and one claim takes at most a quarter of a second's rate (25 at most). A subscription is never sent more than its rate plus one claim in any second.

**Dead deliveries and switching off.**

- `GET …/webhook-subscriptions/{id}/deliveries?status=DEAD` lists them, newest first, with every attempt (status, outcome, time); `…/deliveries/{deliveryId}/redrive` puts one back in the queue, `…/webhook-subscriptions/{id}/redrive` all of them. Attempt numbering continues, so `X-Octopus-Attempt` keeps growing.
- After **20 deliveries in a row** were set aside the platform switches the subscription off (`status: DISABLED`, `health.disabledReason`), so a receiver that is gone for good is not tried for every new event. Nothing new is queued for it. **Setting `status: ACTIVE` turns it back on, forgets the failures and redrives what was dead.** (Setting `ACTIVE` on a subscription that was already active changes nothing about its deliveries.)
- Pause a subscription with `"status": "PAUSED"`: deliveries already queued stay queued, nothing new is queued. Resuming it (`"ACTIVE"` again) changes nothing that was set aside; use the redrive routes for that. Only a subscription **the platform** switched off has its failures forgotten and its dead deliveries put back (up to 1 000; the response says how many).
- A subscription with **10 000 deliveries already waiting** is switched off too (`health.disabledReason`: `too many deliveries were waiting`, audited): it is not keeping up, and the platform does not queue for it without end. Fix the receiver or the rate, then set it `ACTIVE` (what is waiting is still waiting).

**Rotating the signing secret.** Put the new value under the same name. The next attempts carry two signatures (new and previous); receivers that verify against either keep working. Remove the old value from the receivers when they have moved.

### 4.2 NATS, Kafka and SQS

Create a broker subscription with `POST /v1/namespaces/{ns}/broker-subscriptions`. Common fields are `name`, `kind`, `settings`, optional `secretName`, `events`, `ratePerSecond`, `timeoutMs` and `status`. Credentials use the same JSON shapes as inbound connectors. Password and token credentials require TLS addresses.

| `kind` | `settings` | Stable delivery metadata |
|---|---|---|
| `NATS` | `{"servers":["tls://nats.example.com:4222"],"subject":"runs.finished"}` | `Nats-Msg-Id` and `delivery-id` header |
| `KAFKA` | `{"servers":["tls://kafka.example.com:9093"],"topic":"runs-finished"}` | record key and `delivery-id` header |
| `SQS` | `{"queueUrl":"https://sqs.eu-west-1.amazonaws.com/123/runs-finished.fifo","region":"eu-west-1"}` | `delivery-id` message attribute; for FIFO, `MessageDeduplicationId` and a subscription-stable `MessageGroupId` |

Success means a JetStream PubAck, a Kafka produce acknowledgement, or a successful SQS `SendMessage` response. A lost acknowledgement can still cause a repeat, including outside the broker's deduplication window. Kafka partition selection is stable while the topic's partition set is unchanged; changing the partition count can move a delivery key. The same twelve-attempt retry, `DEAD` state, redrive, rate limit, pending-delivery cap and fenced attempt recording used by webhooks apply to brokers. Manage failures through `/broker-subscriptions/{id}/deliveries` and its redrive routes.

The current namespace egress policy is checked for every attempt, and the platform's own services are refused whatever it says. A NATS name is resolved once and the client dials only the addresses that were checked, without following the servers a NATS server advertises; it sends no SNI, so a NATS server behind an endpoint that routes by SNI is not reachable. Kafka bootstrap addresses are checked before the native client connects; broker-advertised Kafka addresses remain subject to the network-boundary limitation in G76. SQS uses the guarded HTTP client, which applies the namespace policy but does not know the platform's addresses. Missing or unreadable credentials produce `CREDENTIAL_UNAVAILABLE`, which retries so credential repair can recover the existing delivery. Subscription changes, deletion, disablement and redrive are audited without credential values or payloads.

## 5. What to look at

| Question | Where |
|---|---|
| Are events piling up undispatched? | gauge `inbox_pending_events`; histogram `event_dispatch_lag_seconds` (admission to dispatch). A tenant at the backlog limit (10 000) gets `429` on ingress. |
| Is an event stuck? | `GET …/events/{source}/{eventId}`: `status`, `attempts`, `lastError`. An event that fails to dispatch is retried with backoff (a second, doubling, up to ten minutes) and set aside as `DEAD` after 12 attempts; an event that is only waiting for room (a quota of the tenant, a database that cannot be reached) is retried about every half minute without using its attempts, for a day, and then set aside. Each consumer of an event (a trigger, a waiting step) is tried even when another failed, and a retry repeats only what was not done. The error never contains the payload. A `DEAD` event keeps its payload under the audited reveal policy above until its window ends. |
| Are webhooks being refused? | `webhook_rejected_total{reason}` (`bad_signature`, `stale_timestamp`, `malformed`, `unknown_endpoint`, `no_signing_secret`, `paused`, `too_large`, `attempts`, `rate`) and the `event.rejected` audit records. A rise in `no_signing_secret` means an endpoint's secret was deleted or no key of the ring opens it: it is logged at error level. |
| Do waits wake? | `event_wakeups_total{outcome=woken\|lost_race\|refused}`, `trigger_events_total{outcome}`, `runs_started_total{source="trigger"}`. |
| Are cron ticks late? | `cron_fire_lag_seconds`, `cron_fires_total{outcome}` (the legacy pass: they stop after the handover) and `schedule_action_lag_seconds{kind="scheduled"}`. |
| Do the schedules of the cron triggers equal the triggers? | `trigger_schedules_reconciled_total{action=created\|removed\|repaired}`, `trigger_schedule_drift` (how many entries differed at the last round of a replica, at most one round's window), `trigger_schedule_reconcile_failures_total`; every failure is a log line naming the tenant and the trigger. |
| Are deliveries going out? | `outbound_pending_deliveries`; fixed-label `outbound_attempt_seconds{destination}`, `outbound_attempts_total{destination,outcome}`, `outbound_delivery_lag_seconds{destination}`, `outbound_deliveries_total{destination,outcome}` and `outbound_subscriptions_switched_off_total{destination}`. Existing `webhook_*` counters remain for compatibility. |
| Are connectors reading? | `connectors_running`, `connector_messages_total`, `connector_failures_total`, `connector_dead_letters_dropped_total`, `connector_consumers_abandoned_total` (a reader that did not stop when told to and was cut off), `connector_guard_platform_hosts_unresolved` (names of the platform's own services that the guard could not resolve; above zero, every broker connection to a private address is refused until the configuration is fixed), and `health` on each connector. |

The engine's loops are tuned with `SAGAT_EVENT_POLL_MS` (200), `SAGAT_EVENT_BATCH` (100), `SAGAT_DELIVERY_POLL_MS` (250), `SAGAT_DELIVERY_BATCH` (32), `SAGAT_DELIVERY_RETENTION_DAYS` (14) and `SAGAT_CONNECTOR_REFRESH_SECS` (5). The loops are safe to run in every replica: claims use leases and `FOR UPDATE SKIP LOCKED`, and every effect is recorded in the transaction that makes it.

## 6. Limits and quotas

| What | Limit |
|---|---|
| Event body | 240 KiB (an endpoint may lower it) |
| Event endpoints per tenant | 100 (`event_endpoints`) |
| Webhook subscriptions per tenant | 50 (`webhook_subscriptions`) |
| Broker subscriptions per namespace | 50 (`broker_subscriptions`) |
| Connectors per tenant | 20 (`event_connectors`) |
| Undispatched events per tenant | 10 000, then `429`/backpressure |
| Dedupe window | 24 h by default; at least twice the skew plus 60 seconds, bounded by `event_retention_seconds` |
| New event rate per namespace | `events_per_second`, initially 1 000/s with a two-second burst, shared across replicas |
| Dead letters per connector | 1 000 (the first ones), 64 KiB each |
| Deliveries waiting per subscription | 10 000, then the subscription is switched off |
| Signatures in a header / header size | 4 / 512 bytes |
| Partitions read per Kafka connector | 256 |
| Permissions | `event:publish`, `event:read`, `event:manage` — Developer: all three; Operator: publish and read; Viewer: read |

Quotas are changed through the quota API of feature 009; capacity per tier is an open question until measured on a production-like environment.

New inbox admission consumes the durable namespace bucket and, for a webhook or connector, its
source bucket in the same PostgreSQL transaction as the event and checkpoint. Temporary exhaustion
returns retryable `429` with `Retry-After`; a zero policy disables new admission with
`QUOTA_EXCEEDED`. A remembered duplicate remains acknowledged without a debit. Audit failure or
transaction rollback returns both tokens. A connector leaves its broker receipt and checkpoint
unchanged on refusal, so retry with the same event ID.

`event_retention_seconds` bounds new event TTLs and new/changed endpoint windows. Lowering it never
rewrites stored expiry. An endpoint can still be paused with its existing window; accepting a new
event rechecks the current policy. Incompatible replay windows are rejected rather than shortened.
The tenant pending-backlog cap remains approximate under concurrent distinct admissions.

## 7. Known gaps

The honest list, with the reasons, is in [`research.md`](../specs/004-events-webhooks-messaging/research.md) (G73–G95). The ones that matter to an operator:

- **No ordering** between events (G74).
- **The pre-authentication flood limiter remains in memory, per replica and endpoint**; accepted-event namespace/source rates are now durable. Traffic that has not proved anything draws on the endpoint's attempt budget, so anyone who knows the URL can make an endpoint answer `429` to its provider for a while (G78). Put a proxy with its own limits in front of `/v1/webhooks`.
- **NATS and Redis connect only to checked addresses; Kafka does not**: a NATS or Redis name is resolved once and only the checked addresses are dialled, and a running NATS consumer is judged again on every reconnection and every 60 seconds, so a policy that narrows stops it within a minute. A Kafka client resolves its bootstrap names again and follows the brokers the cluster advertises, which nobody checks (G76). The platform's own services are refused for every broker kind, as far as the engine is configured with their addresses; a platform name that has never resolved makes every private destination refused (`connector_guard_platform_hosts_unresolved` counts them). Restrict the network of the engine as well.
- **No retained-bytes quota for the inbox** (G80): events published through the API can be kept up to 30 days at up to 240 KiB each, within the per-subject and per-tenant request limits. Watch the size of `inbox_events`.
- **Waits and `event` triggers match type and key from any source** (G87), a look-back reaches only as far as the window of the event's source (G89), and the dispatcher is one queue for all tenants (G88).
- **No SDK helpers** (G86) and no dashboards (G85). Outbound Kafka, SQS and NATS producers close G77; OIDC and mTLS profiles close G75.
- **A binding to a secret is checked when it is made, not each time it is used** (G90), and a revoked secret has to be deleted to stop being tried (G92).

## Webhook identity profiles

The default endpoint profile remains HMAC and requires `secretName`. To use an
external OIDC sender, configure `SAGAT_WEBHOOK_OIDC_PROFILES_FILE` with a bounded
JSON array, for example:

```json
[{"name":"provider","issuer":"https://id.example/","audience":"workflow-events","jwksUri":"https://id.example/jwks.json","requiredTokenType":"at+jwt"}]
```

Only deployment configuration supplies issuer, audience and JWKS URLs; endpoint
authors cannot change trust roots or discover arbitrary URLs. At most 32 profiles
are loaded, the file is at most 256 KiB, redirects are refused and production key
URLs require HTTPS. Each profile has a separate bounded key cache. API tokens still
require a tenant claim; external webhook senders need only their verified subject.
Create/update an endpoint with `authentication: {"kind":"OIDC","profile":"provider",
"subject":"expected-provider-subject"}` and omit `secretName`. A request carries
`Authorization: Bearer ...`, `X-Octopus-Timestamp` and `X-Octopus-Event-Id`.

For mutual TLS, set `SAGAT_HTTP_TLS_CERT`, `SAGAT_HTTP_TLS_KEY` and
`SAGAT_HTTP_TLS_CLIENT_CA` to readable PEM files (each at most 256 KiB). The public
listener serves native HTTPS. Configure `authentication: {"kind":"MTLS",
"certificateSha256":"<64 lowercase hex digits>"}` and omit `secretName`. The pin is
SHA-256 of the DER leaf certificate, not the PEM file. Rotate the endpoint pin in an
audited management update when replacing its certificate. Trust roots and server
certificates reload on process restart. Client certificate validity is rechecked on
every keep-alive request; TLS session resumption is disabled. Forwarded certificate
headers confer no identity. A TLS-terminating proxy must pass through TLS for this
profile; plaintext requests cannot use it.

The Helm chart configures this listener through `controlPlane.nativeTls.tlsSecret` (keys
`tls.crt` and `tls.key`) and `controlPlane.nativeTls.clientCaSecret` (key `ca.crt`); the pair is
mandatory and cannot be combined with `controlPlane.allowPlaintextSecrets`. For a private server
CA, provide a separate `controlPlane.nativeTls.healthcheckCaSecret` containing `ca.crt` and set
`healthcheckServerName` to the certificate name. Kubernetes probes use HTTPS. All TLS and profile
files are read-only mode 0440 under pod group 10001. An optional
`controlPlane.webhookOidcProfilesSecret` supplies `profiles.json` to
`SAGAT_WEBHOOK_OIDC_PROFILES_FILE`.

The three profiles are exclusive: a failed OIDC credential cannot fall back to a
valid HMAC signature or TLS client certificate. The timestamp and ID remain
mandatory, with the same replay window, duplicate 202 and changed-content 409.
OIDC/mTLS authenticate the sender over TLS; they do not sign the event body. Invalid
identities return the uniform webhook 401. Unavailable JWKS returns 503, never an
authentication success. No credential, certificate, payload or provider response is
stored in refusal logs. `http_tls_handshakes_total{outcome}` reports bounded TLS
outcomes; existing event admission and refusal metrics cover all profiles.

Validate profile changes against `contract_rest_events_webhooks_messaging`,
`integration_events_webhooks_messaging` and `sagat-api-http`'s `webhook_oidc` tests.
The real transport contract covers native TLS, spoofed certificate headers, OIDC
without a platform tenant claim, subject mismatch, duplicate/reused event IDs and
cross-tenant management reads.

## Studio configuration

The **Integrations** menu (`/studio/integrations`) manages namespace inbound NATS, Kafka and SQS
connectors. **Network access** exposes the existing namespace-wide egress policy to administrators;
**New integration** and **Edit** expose type-specific connection, authentication and status fields.
Credentials go through the namespace secrets API and only their reference goes into the connector.
A successful secret save followed by a connector failure is explicitly a partial save; retry reuses
that reference. Unused secrets are not automatically deleted. A saved/Active configuration does not
mean that a live connection succeeded: inspect runtime health and message receipt. See feature 007's
quickstart for the supported auth modes and the full UI procedure. Outbound subscriptions and the
platform's internal broker retain their existing configuration paths.

Use **Database connections** to open the [database catalog](database-connections.md) for the
same namespace. Reading the catalog requires `namespace:read` and works independently of
`event:read`. If the connector list returns HTTP 404, check that the namespace still exists.
Check the deployment's [secret storage](security-governance.md) on the API and engine.
For local encrypted secrets both processes need the same persistent `SAGAT_SECRETS_KEYS`.
Restart the affected processes after configuration and select **Try again**.

### Receive AWS events through SQS

Choose a source under **Add an event source** or in the **Type** menu. Each setup saves a
paused SQS connector. The source and queue permissions are configured separately in AWS.

| Source | In AWS | Suggested default event type |
|---|---|---|
| Amazon SNS | [Subscribe a queue](https://docs.aws.amazon.com/sns/latest/dg/subscribe-sqs-queue-to-sns-topic.html), enable [raw message delivery](https://docs.aws.amazon.com/sns/latest/dg/sns-large-payload-raw-message-delivery.html) and publish a JSON object. | `sns.notification` |
| Amazon EventBridge | Choose the queue as the [rule target](https://docs.aws.amazon.com/eventbridge/latest/userguide/eb-targets.html) and forward the full event. | `eventbridge.event` |
| Amazon S3 | Configure [bucket notifications](https://docs.aws.amazon.com/AmazonS3/latest/userguide/notification-how-to-event-types-and-destinations.html) for a standard queue in the bucket's region. | `s3.notification` |

1. Allow the queue host and port 443 in **Network access**. Preserve existing rules.
2. Enter the HTTPS queue URL. A topic ARN fails validation. Check the detected region and
   provide a namespace secret reference or enter AWS credentials for the queue reader.
3. Set the default event type to the value your workflow expects. The `eventType` message
   attribute overrides that default. Fields inside the JSON body do not override it.
4. Select **Review fields** to locate invalid values. Save and check that the row shows
   **SQS** and **Paused**. Editing uses the saved SQS settings.
5. When ready, activate the connector and send a test event through the source. Check the
   runtime column for receipt. If no event arrives, check the source destination, queue policy
   and reader access. For rejected messages inspect the connector's dead letters.

## Wake parked workers after a commit

Wake on commit lets an engine retry a parked worker stream as soon as matching work becomes ready.
PostgreSQL still grants every lease. A missed, duplicated or forged hint cannot grant execution.

The optimization is disabled by default. Enable local wake in Helm with `wake.enabled: true`.
Cross-process wake also requires `eventTransport: nats`, `nats.url` and
`nats.wakeCredentialsSecret`. That Secret contains two standard NATS credential files:
`engine.creds` and `control-plane.creds`. The engine identity may publish and subscribe only on
`sagat.wake.v1.>`. The control-plane identity may publish on that subject family and cannot
subscribe. Neither identity needs JetStream permissions.

The chart mounts only the credential file for each workload. It also opens the control plane's
NATS egress only while cross-process wake is configured. Production and staging renders refuse
cross-process wake without the Secret. The broker must refuse anonymous clients and every other
identity on `sagat.wake.v1.>`. Each process checks anonymous access before it starts the transport.
A failed check leaves the process on local wake and retries with bounded backoff.

Use a user JWT with `pub.allow` set to `["sagat.wake.v1.>"]`. Set `sub.allow` to the
same list on the engine and `sub.deny` to `[">"]` on the control plane. Omit response
and bearer permissions. Set the signed user limit `payload` to exactly 16 bytes on both
identities. Each connection attempt checks the role in the same file it
passes to NATS for authentication. Keep credential files within 64 KiB. Check the
account policies on the broker as well, including any imports and exports.

The receiver queues at most 64 messages and inspects at most 4,096 messages per
one-second window, including unknown keys and malformed messages. Only 16-byte
payloads reach key lookup. On overflow or a slow subscriber, the receiver disconnects
and backs off before reconnecting. Local wake and polling continue. Provision the
broker's traffic budget separately. The per-message limit does not bound bandwidth.

The development Compose stack keeps wake disabled. To exercise it, set `SAGAT_WAKE=true` and put
different values for `SAGAT_NATS_ENGINE_WAKE_PASSWORD` and
`SAGAT_NATS_CONTROL_WAKE_PASSWORD` in the ignored `infra/docker/.env`. The development broker then
limits each identity to its role. Its anonymous event identity cannot reach the wake subjects.

Watch `worker_wake_messages_total{outcome}` for published, received, dropped, rate-limited,
absent-key, own and malformed hints. `worker_wake_transport_total{outcome}` reports local-only
starts and broker checks. Broker failure never blocks a database commit. Workers continue through
their ordinary retry interval while the transport is unavailable.

To return to ordinary polling, set `SAGAT_WAKE=false` on the control plane and
the execution engine. Set `SAGAT_POLL_BOUND=0` and `SAGAT_POLL_SPREAD=false`
on the engine. Restart the affected replicas with those settings. Keep workers
for the activities in published versions that still have open runs. Check that
an open run keeps its `versionId` and completes on that version. If it stalls,
check worker registration and lease expiry before starting another run.

## Redis Streams (v0.3)

Select internal notifications deployment-wide with `SAGAT_EVENT_TRANSPORT=redis`,
`SAGAT_REDIS_URL=rediss://redis.example.net:6379/0`, `SAGAT_REDIS_STREAM=sagat:v1:events`,
`SAGAT_REDIS_STREAM_MAXLEN=100000` and `SAGAT_REDIS_TIMEOUT_SECS=5`. Timeout is 1–30 seconds;
exact MAXLEN is 1–10000000 entries. Absent selection preserves legacy optional NATS configuration;
explicit `nats` requires its URL, `none` leaves notifications pending in PostgreSQL. Redis settings
require an explicit selector. Inactive backend settings do not create a second publisher.

Internal stream fields are `message-id` (stable PostgreSQL outbox id), `subject` (the existing
`sagat.v1.*` routing subject) and `payload` (unchanged bytes). Redis-generated ids identify physical
entries; use `message-id` to reconcile duplicates. The stream holds hints: SDK workers still claim
and report tasks over gRPC, and PostgreSQL remains authoritative. Trimmed hints do not erase tasks.
No platform worker consumes this stream directly.

For a cold transport cutover, stop and join every old dispatcher, preserve the outbox and database,
switch every engine and interested consumer, then resume. Mixed NATS/Redis dispatcher replicas are
unsupported. Confirmed notifications stay confirmed on their old broker; pending rows use the newly
selected broker. An earlier uncertain append can leave copies on both with the same application id.

Redis callbacks use the existing broker-subscription API. Upgrade or stop all old control planes and
engines before setting `SAGAT_REDIS_CALLBACKS_ENABLED=true` on the new control planes. The default is
false. This explicit operator assertion does not fence an old binary or make old readers understand
Redis records. After activation, retain compatible readers/schema while Redis records exist.

Store a namespace secret with the existing secrets API (backed by OpenBao when configured); its JSON
value is `{"password":"<password>"}` or `{"username":"<acl-user>","password":"<password>"}`.
An optional `caCert` contains a PEM CA certificate; a caCert-only document supports anonymous TLS.
Unknown keys, non-string or empty values are refused. Never put credentials in subscription settings.
Then create a subscription with `POST /v1/namespaces/{namespaceId}/broker-subscriptions`:

```json
{
  "name": "redis-results",
  "kind": "REDIS",
  "settings": {
    "server": "rediss://redis.example.net:6379",
    "stream": "orders:callbacks",
    "database": 0
  },
  "secretName": "redis-access",
  "events": ["run.finished"],
  "timeoutMs": 10000
}
```

The server includes an explicit port, without credentials, database path, query or fragment.
Database is 0–15. Stream keys are 1–512 ASCII letters/digits or `:._-{}`. Namespace egress must
allow the hostname, port and every resolved address. Each attempt resolves once and selects one checked address,
retains the hostname for certificate verification, reads current namespace credentials and creates
its own connection; it never shares SELECT/authentication state or races all DNS candidates. A resolver/store outage is NETWORK; a policy refusal is DENIED. Authentication requires TLS.
Cluster, Sentinel, redirects and an insecure certificate-verification mode are unsupported.

Callback fields are `event-id`, `event-type`, `delivery-id`, `attempt`, `schema-version`,
`content-type`, optional `traceparent`, and `body` (the raw versioned JSON envelope). Use
`delivery-id` as the receiver's idempotency key; retries and redrives retain it. A successful XADD
acknowledges acceptance, not arbitrary disk/replica/failover durability. Callback publishing never
trims customer streams: configure retention and consumers on your Redis infrastructure.

Delivery retries, attempt leases/fences, DEAD status and redrive use the same PostgreSQL pipeline as
HTTP/NATS/Kafka/SQS. Inspect existing delivery/attempt endpoints and metrics for timeout, denied,
network, rejected or unavailable credentials. Correct policy, secret, ACL or stream type and redrive
through the existing endpoint. Do not log or paste credentials or Redis error payloads.

The development Compose service pins Redis with AOF and a loopback port. `appendfsync everysec`
can lose accepted entries in a crash; use a durability configuration suited to your external effects
and reconcile against PostgreSQL/application identity. The Helm chart references a Kubernetes Secret
via `redis.urlSecret`/`urlKey` for the internal URL; configure explicit
`networkPolicy.egress.redis` peers/port. Callback destinations additionally need explicit engine
NetworkPolicy egress rules. NATS remains the development default.

## History

| Date | What changed |
|---|---|
| 2026-12-26 | Added the local and NATS wake transport, its separate identities and its failure behavior ([feature 052](../specs/052-hot-path-dispatch/design.md)). |
