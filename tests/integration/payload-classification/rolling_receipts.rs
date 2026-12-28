//! Send the same command to a pre-upgrade process and the candidate in both orders.
//! The prior executable must be built separately, before applying the receipt change.
#![allow(clippy::expect_used)]

use std::net::TcpListener;
use std::process::{Child, Command, Stdio};

use sagat_application::chain_progress::ChainInitialization;
use sagat_domain::execution::{ChainPolicy, ChainScope, RunId};
use sagat_infra_postgres::initialize_chain_in_transaction;
use serde_json::{Value, json};

use super::support::{RUNTIME_ROLE, RUNTIME_ROLE_PASSWORD, engine, eventually, oidc, worker};
use worker::{HUMAN, NAMESPACE, Platform, TENANT};

struct Previous {
    child: Child,
    base: String,
}

impl Drop for Previous {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Previous {
    async fn start(p: &Platform) -> Self {
        let binary = std::env::var_os("SAGAT_PREVIOUS_CONTROL_PLANE")
            .expect("set SAGAT_PREVIOUS_CONTROL_PLANE to the pre-upgrade executable");
        let addr = TcpListener::bind("127.0.0.1:0")
            .expect("reserve port")
            .local_addr()
            .expect("port");
        let child = Command::new(binary)
            .arg("serve")
            .env_clear()
            .env("SAGAT_ENV", "dev")
            .env(
                "DATABASE_URL",
                p.api.db.url_for(RUNTIME_ROLE, RUNTIME_ROLE_PASSWORD),
            )
            .env("SAGAT_BIND_ADDR", addr.to_string())
            .env("SAGAT_ADMIN_ADDR", "off")
            .env("SAGAT_MIGRATE_ON_START", "false")
            .env("SAGAT_RESET_CANCEL_SOURCE_ENABLED", "true")
            .env("SAGAT_OIDC_ISSUER", oidc::ISSUER)
            .env("SAGAT_OIDC_AUDIENCE", oidc::AUDIENCE)
            .env("SAGAT_OIDC_JWKS_URI", p.api.idp.jwks_url())
            .env("SAGAT_ALLOW_INSECURE_JWKS_HTTP", "true")
            .env("OTEL_SDK_DISABLED", "true")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("previous control plane");
        let previous = Self {
            child,
            base: format!("http://{addr}/v1"),
        };
        eventually("previous control plane ready", || async {
            p.api
                .client
                .get(format!("{}/ready", previous.base))
                .send()
                .await
                .ok()?
                .status()
                .is_success()
                .then_some(())
        })
        .await;
        let lacks: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM serving_instances
            WHERE kind='CONTROL_PLANE' AND NOT ('caller-scoped-receipts-v1'=ANY(capabilities)))",
        )
        .fetch_one(&p.api.db.pool)
        .await
        .expect("previous writer registration");
        assert!(
            lacks,
            "the previous binary must predate caller-specific keys"
        );
        previous
    }
}

async fn twice(
    p: &Platform,
    bases: [&str; 2],
    path: &str,
    key: &str,
    body: Value,
    status: u16,
    refusal: bool,
) -> Value {
    let mut first = Value::Null;
    for (i, base) in bases.into_iter().enumerate() {
        let response = p
            .api
            .client
            .post(format!("{base}{path}"))
            .bearer_auth(p.api.idp.token(HUMAN, TENANT).build())
            .header("x-octopus-namespace", NAMESPACE)
            .header("idempotency-key", key)
            .json(&body)
            .send()
            .await
            .expect("request");
        let actual = response.status().as_u16();
        let result: Value = response.json().await.expect("response");
        if i == 1 && refusal {
            assert_eq!(actual, 409, "{path} {key}");
            assert_eq!(result["details"]["reason"], "IDEMPOTENCY_KEY_REUSED");
        } else {
            assert_eq!(actual, status, "{path} {key} request {i}");
            if i == 0 {
                first = result;
            } else {
                for field in ["runId", "resetId", "deliveredTo", "stateRevision"] {
                    assert_eq!(first[field], result[field], "{path} {field}");
                }
            }
        }
    }
    first
}

#[tokio::test]
#[ignore = "requires SAGAT_PREVIOUS_CONTROL_PLANE built without caller-scoped receipts"]
async fn previous_and_candidate_share_the_same_effect_in_both_orders() {
    let p = worker::platform().await;
    let previous = Previous::start(&p).await;
    let waiter = engine::document(
        "rolling",
        "wait",
        vec![engine::wait_node(
            "wait",
            "payment.confirmed",
            "input.k",
            300_000,
            None,
        )],
    );
    let workflow = p.publish("rolling", &waiter).await;
    let declared = p
        .publish("rolling-state", &engine::declared_waiter("rolling-state"))
        .await;
    let ns = p.namespace_id().await.parse().expect("namespace");
    let deadline = (super::support::now() + time::Duration::hours(1))
        .format(&time::format_description::well_known::Rfc3339)
        .expect("deadline");
    for old_first in [true, false] {
        let mut bases = [previous.base.as_str(), p.api.base.as_str()];
        if !old_first {
            bases.reverse();
        }
        let start = twice(
            &p,
            bases,
            "/runs",
            &format!("start-key-{old_first}"),
            json!({"workflowId":workflow,"input":{"k":"order"},"deadline":deadline}),
            202,
            false,
        )
        .await;
        let run = start["runId"].as_str().expect("run");
        twice(
            &p,
            bases,
            &format!("/runs/{run}/signals/payment.confirmed"),
            "signal-key",
            json!({"amount":3}),
            202,
            old_first,
        )
        .await;
        twice(&p,bases,"/runs/signal-with-start",&format!("with-start-{old_first}"),
            json!({"workflowId":workflow,"businessId":format!("cart-{old_first}"),"input":{"k":"cart"},
                "signal":{"name":"payment.confirmed","payload":{"amount":3}}}),202,false).await;
        let reset = p.start(&workflow, &json!({"k":"reset"})).await;
        twice(&p,bases,&format!("/runs/{reset}/resets"),&format!("reset-key-{old_first}"),
            json!({"sequence":1,"reason":"incorrect input","sourcePolicy":"CANCEL_SOURCE","acknowledgeReexecution":true}),202,false).await;
        // The earlier standalone signal already released its waiter. Give the chain a
        // separate open head so refusal cannot be confused with an ended run.
        let head = twice(
            &p,
            bases,
            "/runs",
            &format!("chain-start-{old_first}"),
            json!({"workflowId":workflow,"input":{"k":"chain"},"deadline":deadline}),
            202,
            false,
        )
        .await;
        let run = head["runId"].as_str().expect("head");
        let chain: RunId = run.parse().expect("chain");
        let mut tx = p.api.db.pool.begin().await.expect("transaction");
        initialize_chain_in_transaction(
            &mut tx,
            &ChainInitialization::new(
                ChainScope::new(p.tenant, ns),
                chain,
                ChainPolicy::new(3).expect("policy"),
            ),
        )
        .await
        .expect("chain");
        tx.commit().await.expect("commit");
        twice(
            &p,
            bases,
            &format!("/namespaces/{ns}/chains/{chain}/signals/payment.confirmed"),
            "chain-key",
            json!({"expectedRunId":run,"payload":{"amount":3}}),
            202,
            old_first,
        )
        .await;
        let state = p
            .start(&declared, &json!({"k":"account","account":{"balance":0}}))
            .await;
        twice(&p,bases,&format!("/runs/{state}/updates/{}",engine::DECLARED_OPERATION),"update-key",
            json!({"updateKey":"rolling-update","args":{"allowed":true,"nextState":{"balance":7}},"expectedStateRevision":0}),200,false).await;
    }
    let counts:(i64,i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM runs),
        (SELECT count(*) FROM run_resets),(SELECT count(*) FROM operation_update_receipts),
        (SELECT count(*) FROM command_dedupe WHERE scope LIKE 'run.signal:%' OR scope LIKE 'chain.signal:%')")
        .fetch_one(&p.api.db.pool).await.expect("effects");
    assert_eq!(counts, (10, 2, 2, 6));
    returning_writer(&p, &previous, &workflow, &deadline).await;
}

async fn effects(p: &Platform) -> (i64, i64, i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM runs),(SELECT count(*) FROM steps),
        (SELECT count(*) FROM run_events),(SELECT count(*) FROM event_outbox),
        (SELECT count(*) FROM command_dedupe)",
    )
    .fetch_one(&p.api.db.pool)
    .await
    .expect("work and receipt counts")
}

/// The old process regains its request connections before its next successful heartbeat.
/// Hold that heartbeat behind a transaction barrier, independent of the scheduler's clock.
async fn returning_writer(p: &Platform, previous: &Previous, workflow: &str, deadline: &str) {
    let pool = &p.api.db.pool;
    let mut barrier = pool.begin().await.expect("heartbeat barrier");
    sqlx::query("SELECT pg_advisory_xact_lock(16067)")
        .execute(&mut *barrier)
        .await
        .expect("hold next beat");
    // Acquire the trigger's table lock before the row lock. A heartbeat cannot queue an
    // update in between and make the trigger installation wait on that same heartbeat.
    sqlx::raw_sql("BEGIN;
        LOCK TABLE serving_instances IN SHARE ROW EXCLUSIVE MODE;
        UPDATE serving_instances SET last_seen = clock_timestamp() - interval '60 seconds'
        WHERE kind='CONTROL_PLANE';
        CREATE FUNCTION hold_old_beat() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN PERFORM pg_advisory_xact_lock(16067); RETURN NEW; END $$;
        CREATE TRIGGER hold_beat BEFORE UPDATE ON serving_instances FOR EACH ROW
        WHEN (NOT ('caller-scoped-receipts-v1'=ANY(OLD.capabilities))) EXECUTE FUNCTION hold_old_beat();
        COMMIT;").execute(pool).await.expect("isolate old heartbeat");
    super::activate_caller_receipts(pool).await;
    let body = json!({"workflowId":workflow,"input":{"k":"order"},"deadline":deadline});
    twice(
        p,
        [&p.api.base, &p.api.base],
        "/runs",
        "after-activation",
        body.clone(),
        202,
        false,
    )
    .await;
    let before = effects(p).await;
    let mut replies = Vec::new();
    for (key, value) in [
        ("start-key-true", "order"),
        ("start-key-true", "different"),
        ("after-activation", "order"),
        ("fresh-stale-key", "order"),
    ] {
        let mut input = body.clone();
        input["input"]["k"] = json!(value);
        let response = p
            .api
            .client
            .post(format!("{}/runs", previous.base))
            .bearer_auth(p.api.idp.token(HUMAN, TENANT).build())
            .header("x-octopus-namespace", NAMESPACE)
            .header("idempotency-key", key)
            .json(&input)
            .send()
            .await
            .expect("old process still running");
        let status = response.status();
        let answer: Value = response.json().await.expect("typed refusal");
        assert!(!status.is_success() && answer.get("runId").is_none());
        replies.push((
            status,
            answer["code"].clone(),
            answer["details"]["reason"].clone(),
        ));
    }
    assert_eq!(replies[0], replies[1], "no legacy content comparison");
    assert_eq!(effects(p).await, before, "no second effect or fresh write");
    let error = sqlx::query(
        "SELECT * FROM platform_requirement_remove('caller-scoped-receipts-v1','operator')",
    )
    .execute(pool)
    .await
    .expect_err("active caller receipt prevents downgrade");
    assert_eq!(
        error.as_database_error().and_then(|e| e.code()).as_deref(),
        Some("23514")
    );
    barrier.rollback().await.expect("release heartbeat");
}
