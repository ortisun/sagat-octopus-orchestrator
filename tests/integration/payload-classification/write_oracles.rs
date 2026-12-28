//! Gaps G016-002 and G016-003, found by the security review of bugfix T016-066: a write whose answer depends on
//! whether a guess equals a payload someone else stored confirms a classified value online, as a digest did
//! offline (Requirement 016-030). Right and wrong guesses by other callers have indistinguishable answers;
//! proven same-caller retries replay, while actorless legacy signal receipts fail closed.
#![allow(clippy::expect_used, clippy::panic)]

use reqwest::Method;
use sagat_application::chain_progress::ChainInitialization;
use sagat_domain::execution::{ChainPolicy, ChainScope, RunId};
use sagat_domain::identity::Role;
use sagat_infra_postgres::initialize_chain_in_transaction;
use serde_json::{Value, json};

use super::support::worker::{HUMAN, NAMESPACE, Platform, TENANT, platform};

async fn post_keyed(
    p: &Platform,
    subject: &str,
    path: &str,
    key: &str,
    body: &Value,
) -> (u16, Value) {
    let response = p
        .api
        .as_user(Method::POST, path, subject, TENANT)
        .header("x-octopus-namespace", NAMESPACE)
        .header("idempotency-key", key)
        .json(body)
        .send()
        .await
        .expect("send");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn signal_effects(p: &Platform, run: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM run_events WHERE tenant_id=$1 AND run_id=$2::uuid \
         AND event_type='wait.satisfied'",
    )
    .bind(p.tenant.as_uuid())
    .bind(run)
    .fetch_one(&p.api.db.pool)
    .await
    .expect("signal effects")
}

/// G016-002: the idempotency scope of a start is the namespace and its fingerprint holds the input, not the caller.
/// Another caller who reuses the key learns whether a guessed input equals the stored one: a right guess replays
/// (with the run id), a wrong one is `409 IDEMPOTENCY_KEY_REUSED`.
#[tokio::test]
async fn another_caller_reusing_a_start_key_learns_nothing_of_the_input() {
    let p = platform().await;
    super::activate_caller_receipts(&p.api.db.pool).await;
    // Two callers who are not the author each try one guess once, so the test holds whichever way the key is scoped
    // by T016-067: neither may learn more than the other.
    p.grant(p.tenant, "olivia", Role::Operator).await;
    p.grant(p.tenant, "oscar", Role::Operator).await;
    let mut ir = super::support::engine::document(
        "classified-start-key",
        "done",
        vec![super::support::engine::end_node("done")],
    );
    ir["inputSchema"] = json!({
        "type": "object", "additionalProperties": false, "x-sagat-classification": "public",
        "properties": {"flag": {"type": "boolean", "x-sagat-classification": "pii"}}
    });
    let workflow = p.publish("classified-start-key", &ir).await;
    let key = "order-12345";
    let start = |flag: bool| json!({"workflowId": workflow, "input": {"flag": flag}});
    let (status, first) = post_keyed(&p, HUMAN, "/runs", key, &start(true)).await;
    assert_eq!(status, 202, "{first}");
    let (right_status, right) = post_keyed(&p, "olivia", "/runs", key, &start(true)).await;
    let (wrong_status, wrong) = post_keyed(&p, "oscar", "/runs", key, &start(false)).await;
    assert_eq!(
        right_status, wrong_status,
        "a right and a wrong guess of a pii input are told apart: {right} / {wrong}"
    );
    assert_eq!(right_status, 202, "{right}");
    for answer in [&right, &wrong] {
        assert_ne!(
            answer["runId"], first["runId"],
            "another caller's key replays their run: {answer}"
        );
    }
}

/// A legacy signal receipt has no actor evidence. The upgraded process refuses it before comparing
/// the payload and never repeats the signal, including for the caller that originally sent it.
#[tokio::test]
async fn legacy_signal_is_refused_without_comparison_or_another_effect() {
    let p = platform().await;
    super::activate_caller_receipts(&p.api.db.pool).await;
    p.grant(p.tenant, "olivia", Role::Operator).await;
    let ir = super::support::engine::document(
        "legacy-signal-key",
        "wait",
        vec![super::support::engine::wait_node(
            "wait",
            "payment.confirmed",
            "input.k",
            300_000,
            None,
        )],
    );
    let workflow = p.publish("legacy-signal-key", &ir).await;
    let run = p.start(&workflow, &json!({"k":"order-1"})).await;
    let path = format!("/runs/{run}/signals/payment.confirmed");
    let key = "legacy-signal-key-0001";
    let body = json!({"personal":"1970-01-01"});
    let (status, _) = post_keyed(&p, HUMAN, &path, key, &body).await;
    assert_eq!(status, 202);
    let legacy_scope = format!("run.signal:{run}");
    let moved = sqlx::query(
        "UPDATE command_dedupe SET receipt_actor=NULL, scope=$3 WHERE tenant_id=$1 AND idempotency_key=$2 \
         AND scope=$3 || ':caller:alice'",
    )
    .bind(p.tenant.as_uuid())
    .bind(key)
    .bind(&legacy_scope)
    .execute(&p.api.db.pool)
    .await
    .expect("simulate a pre-upgrade signal receipt");
    assert_eq!(moved.rows_affected(), 1);
    let before = signal_effects(&p, &run).await;

    for (actor, guess) in [(HUMAN, "1970-01-01"), ("olivia", "1970-01-02")] {
        let (status, answer) = post_keyed(&p, actor, &path, key, &json!({"personal":guess})).await;
        assert_eq!(status, 409, "{actor}: {answer}");
        assert_eq!(answer["code"], "CONFLICT", "{answer}");
        assert_eq!(
            answer["details"]["reason"], "IDEMPOTENCY_KEY_REUSED",
            "{answer}"
        );
    }
    assert_eq!(
        signal_effects(&p, &run).await,
        before,
        "no repeated signal effect"
    );
}

/// The start receipt proves the actor of a legacy signal-with-start because the run and both
/// receipts committed together. The upgraded process replays both and makes no second run.
#[tokio::test]
async fn legacy_signal_with_start_replays_for_its_proven_starter() {
    let p = platform().await;
    super::activate_caller_receipts(&p.api.db.pool).await;
    let ir = super::support::engine::document(
        "legacy-signal-with-start",
        "wait",
        vec![super::support::engine::wait_node(
            "wait",
            "payment.confirmed",
            "input.k",
            300_000,
            None,
        )],
    );
    let workflow = p.publish("legacy-signal-with-start", &ir).await;
    let body = json!({
        "workflowId":workflow,
        "businessId":"legacy-cart-1",
        "input":{"k":"order-1"},
        "signal":{"name":"payment.confirmed","payload":{"private":"value"}}
    });
    let key = "legacy-with-start-key-0001";
    let (status, first) = post_keyed(&p, HUMAN, "/runs/signal-with-start", key, &body).await;
    assert_eq!(status, 202, "{first}");
    let moved = sqlx::query(
        "UPDATE command_dedupe SET receipt_actor=NULL, scope=regexp_replace(scope, ':caller:alice$', '') \
         WHERE tenant_id=$1 AND idempotency_key=$2 AND scope LIKE '%:caller:alice'",
    )
    .bind(p.tenant.as_uuid())
    .bind(key)
    .execute(&p.api.db.pool)
    .await
    .expect("simulate pre-upgrade start and signal receipts");
    assert_eq!(moved.rows_affected(), 2, "start and signal receipts");

    let (retry_status, retry) = post_keyed(&p, HUMAN, "/runs/signal-with-start", key, &body).await;
    assert_eq!(retry_status, 202, "{retry}");
    assert_eq!(retry["runId"], first["runId"]);
    assert_eq!(retry["deliveredTo"], first["deliveredTo"]);
}

/// A pending reset's register row stores its actor, so the upgraded process can safely replay a
/// legacy request receipt for that actor without exposing the reset fingerprint.
#[tokio::test]
async fn legacy_pending_reset_replays_for_its_proven_actor() {
    let p = platform().await;
    super::activate_caller_receipts(&p.api.db.pool).await;
    let ir = super::support::engine::document(
        "legacy-reset-key",
        "wait",
        vec![super::support::engine::wait_node(
            "wait",
            "reset.release",
            "input.k",
            300_000,
            None,
        )],
    );
    let workflow = p.publish("legacy-reset-key", &ir).await;
    let run = p.start(&workflow, &json!({"k":"order-1"})).await;
    let path = format!("/runs/{run}/resets");
    let key = "legacy-reset-key-0001";
    let body = json!({
        "sequence":1,
        "reason":"the original request selected the wrong input",
        "sourcePolicy":"CANCEL_SOURCE",
        "acknowledgeReexecution":true
    });
    let (status, first) = post_keyed(&p, HUMAN, &path, key, &body).await;
    assert_eq!(status, 202, "{first}");
    let moved = sqlx::query(
        "UPDATE command_dedupe SET receipt_actor=NULL, scope=regexp_replace(scope, ':caller:alice$', '') \
         WHERE tenant_id=$1 AND idempotency_key=$2 AND scope LIKE 'run.reset:%:caller:alice'",
    )
    .bind(p.tenant.as_uuid())
    .bind(key)
    .execute(&p.api.db.pool)
    .await
    .expect("simulate a pre-upgrade reset receipt");
    assert_eq!(moved.rows_affected(), 1);

    let (retry_status, retry) = post_keyed(&p, HUMAN, &path, key, &body).await;
    assert_eq!(retry_status, 202, "{retry}");
    assert_eq!(retry["resetId"], first["resetId"]);
}

/// Chain signal receipts have the same actorless legacy shape as run signals and therefore fail
/// closed before their payload hash is read.
#[tokio::test]
async fn legacy_chain_signal_is_refused_uniformly() {
    let p = platform().await;
    super::activate_caller_receipts(&p.api.db.pool).await;
    p.grant(p.tenant, "olivia", Role::Operator).await;
    let ir = super::support::engine::document(
        "legacy-chain-signal",
        "wait",
        vec![super::support::engine::wait_node(
            "wait",
            "chain.release",
            "input.k",
            300_000,
            None,
        )],
    );
    let workflow = p.publish("legacy-chain-signal", &ir).await;
    let deadline = (crate::support::now() + time::Duration::hours(1))
        .format(&time::format_description::well_known::Rfc3339)
        .expect("deadline");
    let (start_status, started) = post_keyed(
        &p,
        HUMAN,
        "/runs",
        "legacy-chain-start-0001",
        &json!({"workflowId":workflow,"input":{"k":"order-1"},"deadline":deadline}),
    )
    .await;
    assert_eq!(start_status, 202, "{started}");
    let run = started["runId"].as_str().expect("run id").to_owned();
    let chain: RunId = run.parse().expect("run id");
    let namespace = p.namespace_id().await.parse().expect("namespace id");
    let mut tx = p.api.db.pool.begin().await.expect("chain transaction");
    initialize_chain_in_transaction(
        &mut tx,
        &ChainInitialization::new(
            ChainScope::new(p.tenant, namespace),
            chain,
            ChainPolicy::new(3).expect("chain policy"),
        ),
    )
    .await
    .expect("initialize chain");
    tx.commit().await.expect("chain commit");
    let path = format!("/namespaces/{namespace}/chains/{chain}/signals/chain.release");
    let key = "legacy-chain-signal-0001";
    let body = json!({"expectedRunId":run,"payload":{"private":"value"}});
    let (status, _) = post_keyed(&p, HUMAN, &path, key, &body).await;
    assert_eq!(status, 202);
    let moved = sqlx::query(
        "UPDATE command_dedupe SET receipt_actor=NULL, scope=$3 WHERE tenant_id=$1 AND idempotency_key=$2 \
         AND scope=$3 || ':caller:alice'",
    )
    .bind(p.tenant.as_uuid())
    .bind(key)
    .bind(format!("chain.signal:{chain}"))
    .execute(&p.api.db.pool)
    .await
    .expect("simulate a pre-upgrade chain signal receipt");
    assert_eq!(moved.rows_affected(), 1);

    for (actor, payload) in [(HUMAN, "value"), ("olivia", "different")] {
        let body = json!({"expectedRunId":run,"payload":{"private":payload}});
        let (status, answer) = post_keyed(&p, actor, &path, key, &body).await;
        assert_eq!(status, 409, "{actor}: {answer}");
        assert_eq!(answer["details"]["reason"], "IDEMPOTENCY_KEY_REUSED");
    }
}

#[tokio::test]
async fn another_caller_reusing_an_update_key_learns_nothing_of_the_arguments() {
    let p = platform().await;
    p.grant(p.tenant, "olivia", Role::Operator).await;
    p.grant(p.tenant, "oscar", Role::Operator).await;
    let ir = super::support::engine::declared_waiter("classified-update-key");
    let workflow = p.publish("classified-update-key", &ir).await;
    let run = p
        .start(&workflow, &json!({"k":"order-1","account":{"balance":0}}))
        .await;
    let path = format!(
        "/runs/{run}/updates/{}",
        super::support::engine::DECLARED_OPERATION
    );
    let update = |balance: i64| {
        json!({
            "updateKey":"update-order-12345",
            "args":{"allowed":true,"nextState":{"balance":balance}},
            "expectedStateRevision":0
        })
    };
    let (status, first) = post_keyed(&p, HUMAN, &path, "http-update-1", &update(7)).await;
    assert_eq!(status, 200, "{first}");
    let (retry_status, retry) = post_keyed(&p, HUMAN, &path, "http-update-2", &update(7)).await;
    assert_eq!(retry_status, 200, "{retry}");
    assert_eq!(retry["replayed"], true);
    let (right_status, right) = post_keyed(&p, "olivia", &path, "http-update-3", &update(7)).await;
    let (wrong_status, wrong) = post_keyed(&p, "oscar", &path, "http-update-4", &update(8)).await;
    assert_eq!(
        (right_status, right["code"].clone()),
        (wrong_status, wrong["code"].clone())
    );
    assert_eq!(right_status, 409, "{right} / {wrong}");
}

/// G016-003: every API publisher of a namespace shares the source `api`, and a repeated event id is compared by
/// payload digest: a right guess is a `202` duplicate, a wrong one a `409`.
#[tokio::test]
async fn another_publisher_reusing_an_event_id_learns_nothing_of_the_data() {
    let p = platform().await;
    // Two publishers who are not the author each try one guess once (see the start test).
    p.grant(p.tenant, "devon", Role::Developer).await;
    p.grant(p.tenant, "dana", Role::Developer).await;
    let event = |personal: &str| json!({"eventId": "evt-guess-1", "type": "classification.demo", "data": {"personal": personal}});
    let (status, first) = post_keyed(&p, HUMAN, "/events", "evt-key-1", &event("1970-01-01")).await;
    assert_eq!(status, 202, "{first}");
    let (retry_status, retry) = post_keyed(
        &p,
        HUMAN,
        "/events",
        "evt-key-1-retry",
        &event("1970-01-01"),
    )
    .await;
    assert_eq!(retry_status, 202, "{retry}");
    assert_eq!(
        retry["status"], "DUPLICATE",
        "the publisher's retry is a duplicate"
    );
    let (right_status, right) =
        post_keyed(&p, "devon", "/events", "evt-key-2", &event("1970-01-01")).await;
    let (wrong_status, wrong) =
        post_keyed(&p, "dana", "/events", "evt-key-3", &event("1970-01-02")).await;
    assert_eq!(
        (right_status, right.get("status").cloned()),
        (wrong_status, wrong.get("status").cloned()),
        "a right and a wrong guess of an event's data are told apart: {right} / {wrong}"
    );
}

/// The publisher owns a content comparison for the lifetime of the inbox row, even if a
/// trace is absent. Other callers may only see the fact that the event id was already used.
#[tokio::test]
async fn event_retries_do_not_depend_on_the_presence_of_a_trace() {
    let p = platform().await;
    p.grant(p.tenant, "dana", Role::Developer).await;
    let event = |value: i64| json!({"eventId": "evt-retry", "type":"classification.demo", "data":{"value":value}});
    let (status, result) = post_keyed(&p, HUMAN, "/events", "new-event-key", &event(7)).await;
    assert_eq!(status, 202, "{result}");
    let cleared = sqlx::query(
        "UPDATE inbox_events SET trace_id=NULL, trace_parent_span=NULL \
         WHERE tenant_id=$1 AND namespace_id=$2::uuid AND event_id='evt-retry'",
    )
    .bind(p.tenant.as_uuid())
    .bind(p.namespace_id().await)
    .execute(&p.api.db.pool)
    .await
    .expect("simulate an event with no trace");
    assert_eq!(cleared.rows_affected(), 1);
    let (changed, _) = post_keyed(&p, HUMAN, "/events", "changed-event-key", &event(8)).await;
    assert_eq!(changed, 409, "only the publisher sees the content conflict");
    let (other, result) = post_keyed(&p, "dana", "/events", "other-event-key", &event(8)).await;
    assert_eq!(other, 202, "{result}");
    assert_eq!(result["status"], "DUPLICATE");
}

#[tokio::test]
async fn a_request_from_the_mixed_fleet_replays_after_activation_without_another_run() {
    let p = platform().await;
    let ir = super::support::engine::document(
        "mixed-start",
        "done",
        vec![super::support::engine::end_node("done")],
    );
    let workflow = p.publish("mixed-start", &ir).await;
    let body = json!({"workflowId":workflow,"input":{}});
    let key = "mixed-start-key";
    let (status, first) = post_keyed(&p, HUMAN, "/runs", key, &body).await;
    assert_eq!(status, 202, "{first}");
    let scope = format!("run.start:{}", p.namespace_id().await);
    let original: String = sqlx::query_scalar(
        "SELECT resource_id FROM command_dedupe WHERE tenant_id=$1 AND scope=$2 AND idempotency_key=$3"
    ).bind(p.tenant.as_uuid()).bind(scope).bind(key).fetch_one(&p.api.db.pool).await.unwrap();
    assert_eq!(first["runId"], original);
    super::activate_caller_receipts(&p.api.db.pool).await;
    let (status, replay) = post_keyed(&p, HUMAN, "/runs", key, &body).await;
    assert_eq!(status, 202, "{replay}");
    assert_eq!(replay["runId"], first["runId"]);
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM command_dedupe WHERE tenant_id=$1 AND idempotency_key=$2",
    )
    .bind(p.tenant.as_uuid())
    .bind(key)
    .fetch_one(&p.api.db.pool)
    .await
    .unwrap();
    assert_eq!(count, 1);
}
