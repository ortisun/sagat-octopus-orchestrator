//! Caller-scoped declared Update receipts across the one-way activation boundary (Task 016-067).
//! Applied and refused receipts retain same-caller replay, while another caller owns an independent
//! key after activation. Update-with-Start exercises the same lookup inside its run transaction.
#![allow(clippy::expect_used, clippy::panic)]

use reqwest::Method;
use sagat_application::chain_progress::ChainInitialization;
use sagat_domain::execution::{ChainPolicy, ChainScope, RunId};
use sagat_domain::identity::Role;
use sagat_infra_postgres::initialize_chain_in_transaction;
use serde_json::{Value, json};
use uuid::Uuid;

use super::support::engine::{DECLARED_OPERATION, declared_waiter};
use super::support::worker::{HUMAN, NAMESPACE, Platform, TENANT, platform};

#[derive(Clone, Copy)]
enum Address {
    Run,
    Chain,
}

impl Address {
    const fn legacy_scope(self) -> &'static str {
        match self {
            Self::Run => "RUN",
            Self::Chain => "CHAIN",
        }
    }

    const fn caller_scope(self) -> &'static str {
        match self {
            Self::Run => "RUN_CALLER",
            Self::Chain => "CHAIN_CALLER",
        }
    }
}

struct Fixture {
    platform: Platform,
    run: String,
    path: String,
    address: Address,
}

async fn post_as(platform: &Platform, actor: &str, path: &str, body: &Value) -> (u16, Value) {
    let response = platform
        .api
        .as_user(Method::POST, path, actor, TENANT)
        .header("x-octopus-namespace", NAMESPACE)
        .header("idempotency-key", format!("update-http-{}", Uuid::now_v7()))
        .json(body)
        .send()
        .await
        .expect("send update");
    let status = response.status().as_u16();
    let text = response.text().await.expect("update body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn fixture(name: &str, address: Address) -> Fixture {
    let platform = platform().await;
    platform
        .grant(platform.tenant, "olivia", Role::Operator)
        .await;
    platform
        .grant(platform.tenant, "oscar", Role::Operator)
        .await;
    let workflow = platform.publish(name, &declared_waiter(name)).await;
    let run = match address {
        Address::Run => {
            platform
                .start(&workflow, &json!({"k":"order-1","account":{"balance":0}}))
                .await
        }
        Address::Chain => {
            let deadline = (crate::support::now() + time::Duration::hours(1))
                .format(&time::format_description::well_known::Rfc3339)
                .expect("deadline");
            let (status, started) = post_as(
                &platform,
                HUMAN,
                "/runs",
                &json!({
                    "workflowId":workflow,
                    "input":{"k":"order-1","account":{"balance":0}},
                    "deadline":deadline
                }),
            )
            .await;
            assert_eq!(status, 202, "{started}");
            let run = started["runId"].as_str().expect("run id").to_owned();
            let chain: RunId = run.parse().expect("chain id");
            let namespace = platform.namespace_id().await.parse().expect("namespace id");
            let mut tx = platform
                .api
                .db
                .pool
                .begin()
                .await
                .expect("chain transaction");
            initialize_chain_in_transaction(
                &mut tx,
                &ChainInitialization::new(
                    ChainScope::new(platform.tenant, namespace),
                    chain,
                    ChainPolicy::new(3).expect("chain policy"),
                ),
            )
            .await
            .expect("initialize chain");
            tx.commit().await.expect("chain commit");
            run
        }
    };
    let path = match address {
        Address::Run => format!("/runs/{run}/updates/{DECLARED_OPERATION}"),
        Address::Chain => format!(
            "/namespaces/{}/chains/{run}/updates/{DECLARED_OPERATION}",
            platform.namespace_id().await
        ),
    };
    Fixture {
        platform,
        run,
        path,
        address,
    }
}

fn applied(key: &str, balance: i64, expected: u64) -> Value {
    json!({
        "updateKey":key,
        "args":{"allowed":true,"nextState":{"balance":balance}},
        "expectedStateRevision":expected
    })
}

fn refused(key: &str, balance: i64) -> Value {
    json!({
        "updateKey":key,
        "args":{"allowed":false,"nextState":{"balance":balance}}
    })
}

fn assert_key_conflict(status: u16, body: &Value) {
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["code"], "CONFLICT", "{body}");
    assert_eq!(
        body["details"]["reason"], "IDEMPOTENCY_KEY_REUSED",
        "{body}"
    );
}

async fn receipt_rows(fixture: &Fixture, key: &str) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT address_scope,actor,status FROM operation_update_receipts \
         WHERE tenant_id=$1 AND target_id=$2::uuid AND update_key=$3 \
         ORDER BY address_scope,actor",
    )
    .bind(fixture.platform.tenant.as_uuid())
    .bind(&fixture.run)
    .bind(key)
    .fetch_all(&fixture.platform.api.db.pool)
    .await
    .expect("receipt rows")
}

async fn state_revision(fixture: &Fixture) -> i64 {
    sqlx::query_scalar(
        "SELECT state_revision FROM workflow_operation_states \
         WHERE tenant_id=$1 AND run_id=$2::uuid",
    )
    .bind(fixture.platform.tenant.as_uuid())
    .bind(&fixture.run)
    .fetch_one(&fixture.platform.api.db.pool)
    .await
    .expect("state revision")
}

async fn applied_receipts_are_caller_scoped(address: Address, name: &str) {
    let fixture = fixture(name, address).await;
    let key = "shared-applied-key";
    let alice = applied(key, 7, 0);
    let (status, first) = post_as(&fixture.platform, HUMAN, &fixture.path, &alice).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["replayed"], false, "{first}");

    let (status, replay) = post_as(&fixture.platform, HUMAN, &fixture.path, &alice).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["replayed"], true, "{replay}");

    let (same_status, same) = post_as(&fixture.platform, "olivia", &fixture.path, &alice).await;
    let (other_status, other) = post_as(
        &fixture.platform,
        "oscar",
        &fixture.path,
        &applied(key, 8, 1),
    )
    .await;
    assert_key_conflict(same_status, &same);
    assert_key_conflict(other_status, &other);
    assert_eq!(state_revision(&fixture).await, 1);

    super::activate_caller_receipts(&fixture.platform.api.db.pool).await;

    let (status, legacy_replay) = post_as(&fixture.platform, HUMAN, &fixture.path, &alice).await;
    assert_eq!(status, 200, "{legacy_replay}");
    assert_eq!(legacy_replay["replayed"], true, "{legacy_replay}");

    for (actor, balance, expected) in [("olivia", 8, 1), ("oscar", 9, 2)] {
        let body = applied(key, balance, expected);
        let (status, first) = post_as(&fixture.platform, actor, &fixture.path, &body).await;
        assert_eq!(status, 200, "{actor}: {first}");
        assert_eq!(first["replayed"], false, "{actor}: {first}");
        let (status, replay) = post_as(&fixture.platform, actor, &fixture.path, &body).await;
        assert_eq!(status, 200, "{actor}: {replay}");
        assert_eq!(replay["replayed"], true, "{actor}: {replay}");
    }

    assert_eq!(state_revision(&fixture).await, 3);
    assert_eq!(
        receipt_rows(&fixture, key).await,
        vec![
            (
                fixture.address.legacy_scope().to_owned(),
                HUMAN.to_owned(),
                "APPLIED".to_owned(),
            ),
            (
                format!("{}:olivia", fixture.address.caller_scope()),
                "olivia".to_owned(),
                "APPLIED".to_owned(),
            ),
            (
                format!("{}:oscar", fixture.address.caller_scope()),
                "oscar".to_owned(),
                "APPLIED".to_owned(),
            ),
        ]
    );
}

async fn refused_receipts_are_caller_scoped(address: Address, name: &str) {
    let fixture = fixture(name, address).await;
    let key = "shared-refused-key";
    let alice = refused(key, 7);
    let (status, first) = post_as(&fixture.platform, HUMAN, &fixture.path, &alice).await;
    assert_eq!(status, 422, "{first}");
    assert_eq!(first["details"]["replayed"], false, "{first}");

    let (status, replay) = post_as(&fixture.platform, HUMAN, &fixture.path, &alice).await;
    assert_eq!(status, 422, "{replay}");
    assert_eq!(replay["details"]["replayed"], true, "{replay}");

    let (same_status, same) = post_as(&fixture.platform, "olivia", &fixture.path, &alice).await;
    let (other_status, other) = post_as(
        &fixture.platform,
        "oscar",
        &fixture.path,
        &applied(key, 8, 0),
    )
    .await;
    assert_key_conflict(same_status, &same);
    assert_key_conflict(other_status, &other);

    super::activate_caller_receipts(&fixture.platform.api.db.pool).await;

    let (status, legacy_replay) = post_as(&fixture.platform, HUMAN, &fixture.path, &alice).await;
    assert_eq!(status, 422, "{legacy_replay}");
    assert_eq!(
        legacy_replay["details"]["replayed"], true,
        "{legacy_replay}"
    );
    for (actor, balance) in [("olivia", 8), ("oscar", 9)] {
        let body = refused(key, balance);
        let (status, first) = post_as(&fixture.platform, actor, &fixture.path, &body).await;
        assert_eq!(status, 422, "{actor}: {first}");
        assert_eq!(first["details"]["replayed"], false, "{actor}: {first}");
        let (status, replay) = post_as(&fixture.platform, actor, &fixture.path, &body).await;
        assert_eq!(status, 422, "{actor}: {replay}");
        assert_eq!(replay["details"]["replayed"], true, "{actor}: {replay}");
    }

    assert_eq!(state_revision(&fixture).await, 0);
    assert_eq!(
        receipt_rows(&fixture, key).await,
        vec![
            (
                fixture.address.legacy_scope().to_owned(),
                HUMAN.to_owned(),
                "REJECTED".to_owned(),
            ),
            (
                format!("{}:olivia", fixture.address.caller_scope()),
                "olivia".to_owned(),
                "REJECTED".to_owned(),
            ),
            (
                format!("{}:oscar", fixture.address.caller_scope()),
                "oscar".to_owned(),
                "REJECTED".to_owned(),
            ),
        ]
    );
}

#[tokio::test]
async fn run_applied_receipts_cut_over_to_caller_scope() {
    applied_receipts_are_caller_scoped(Address::Run, "run-applied-callers").await;
}

#[tokio::test]
async fn run_refused_receipts_cut_over_to_caller_scope() {
    refused_receipts_are_caller_scoped(Address::Run, "run-refused-callers").await;
}

#[tokio::test]
async fn chain_applied_receipts_cut_over_to_caller_scope() {
    applied_receipts_are_caller_scoped(Address::Chain, "chain-applied-callers").await;
}

#[tokio::test]
async fn chain_refused_receipts_cut_over_to_caller_scope() {
    refused_receipts_are_caller_scoped(Address::Chain, "chain-refused-callers").await;
}

fn with_start_body(
    workflow: &str,
    business: &str,
    key: &str,
    allowed: bool,
    balance: i64,
    expected: u64,
) -> Value {
    json!({
        "workflowId":workflow,
        "businessId":business,
        "input":{"k":"order-1","account":{"balance":0}},
        "update":{
            "name":DECLARED_OPERATION,
            "updateKey":key,
            "args":{"allowed":allowed,"nextState":{"balance":balance}},
            "expectedStateRevision":expected
        }
    })
}

async fn with_start_rows(
    platform: &Platform,
    run: &str,
    key: &str,
) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT address_scope,actor,status FROM operation_update_receipts \
         WHERE tenant_id=$1 AND target_id=$2::uuid AND update_key=$3 \
         ORDER BY address_scope,actor",
    )
    .bind(platform.tenant.as_uuid())
    .bind(run)
    .bind(key)
    .fetch_all(&platform.api.db.pool)
    .await
    .expect("update-with-start receipts")
}

#[tokio::test]
async fn applied_update_with_start_replays_legacy_and_uses_caller_scoped_receipts() {
    let platform = platform().await;
    platform
        .grant(platform.tenant, "olivia", Role::Operator)
        .await;
    let workflow = platform
        .publish(
            "with-start-applied-callers",
            &declared_waiter("with-start-applied-callers"),
        )
        .await;
    let key = "with-start-applied-key";
    let alice = with_start_body(&workflow, "account-applied", key, true, 7, 0);
    let (status, first) = post_as(&platform, HUMAN, "/runs/update-with-start", &alice).await;
    assert_eq!(status, 200, "{first}");
    let run = first["runId"].as_str().expect("run id").to_owned();
    assert_eq!(first["update"]["receipt"]["replayed"], false, "{first}");

    let (status, replay) = post_as(&platform, HUMAN, "/runs/update-with-start", &alice).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["update"]["receipt"]["replayed"], true, "{replay}");
    let (status, conflict) = post_as(&platform, "olivia", "/runs/update-with-start", &alice).await;
    assert_key_conflict(status, &conflict);

    super::activate_caller_receipts(&platform.api.db.pool).await;

    let (status, legacy_replay) =
        post_as(&platform, HUMAN, "/runs/update-with-start", &alice).await;
    assert_eq!(status, 200, "{legacy_replay}");
    assert_eq!(
        legacy_replay["update"]["receipt"]["replayed"], true,
        "{legacy_replay}"
    );
    let olivia = with_start_body(&workflow, "account-applied", key, true, 8, 1);
    let (status, applied) = post_as(&platform, "olivia", "/runs/update-with-start", &olivia).await;
    assert_eq!(status, 200, "{applied}");
    assert_eq!(applied["runId"], run, "{applied}");
    assert_eq!(applied["update"]["receipt"]["replayed"], false);
    let (status, replay) = post_as(&platform, "olivia", "/runs/update-with-start", &olivia).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["update"]["receipt"]["replayed"], true, "{replay}");

    assert_eq!(
        with_start_rows(&platform, &run, key).await,
        vec![
            ("RUN".to_owned(), HUMAN.to_owned(), "APPLIED".to_owned()),
            (
                "RUN_CALLER:olivia".to_owned(),
                "olivia".to_owned(),
                "APPLIED".to_owned(),
            ),
        ]
    );
}

#[tokio::test]
async fn refused_update_with_start_replays_legacy_and_uses_caller_scoped_receipts() {
    let platform = platform().await;
    platform
        .grant(platform.tenant, "olivia", Role::Operator)
        .await;
    let workflow = platform
        .publish(
            "with-start-refused-callers",
            &declared_waiter("with-start-refused-callers"),
        )
        .await;
    let key = "with-start-refused-key";
    let alice = with_start_body(&workflow, "account-refused", key, false, 7, 0);
    let (status, first) = post_as(&platform, HUMAN, "/runs/update-with-start", &alice).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["update"]["outcome"], "REJECTED", "{first}");
    let run = first["runId"].as_str().expect("run id").to_owned();
    let (status, replay) = post_as(&platform, HUMAN, "/runs/update-with-start", &alice).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["update"]["outcome"], "REJECTED", "{replay}");
    let (status, conflict) = post_as(&platform, "olivia", "/runs/update-with-start", &alice).await;
    assert_key_conflict(status, &conflict);

    super::activate_caller_receipts(&platform.api.db.pool).await;

    let (status, legacy_replay) =
        post_as(&platform, HUMAN, "/runs/update-with-start", &alice).await;
    assert_eq!(status, 200, "{legacy_replay}");
    assert_eq!(legacy_replay["update"]["outcome"], "REJECTED");
    let olivia = with_start_body(&workflow, "account-refused", key, false, 8, 0);
    let (status, refused) = post_as(&platform, "olivia", "/runs/update-with-start", &olivia).await;
    assert_eq!(status, 200, "{refused}");
    assert_eq!(refused["update"]["outcome"], "REJECTED", "{refused}");

    assert_eq!(
        with_start_rows(&platform, &run, key).await,
        vec![
            ("RUN".to_owned(), HUMAN.to_owned(), "REJECTED".to_owned()),
            (
                "RUN_CALLER:olivia".to_owned(),
                "olivia".to_owned(),
                "REJECTED".to_owned(),
            ),
        ]
    );
}
