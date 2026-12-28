//! Disposable NATS trust root. Only public claims go into the container.
use super::support;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use nkeys::KeyPair;
use sagat_infra_nats::{NatsWake, NatsWakeAuth, NatsWakeConfig, WAKE_SUBJECT_FILTER};
use serde_json::{Value, json};
use std::time::Duration;

fn signed(issuer: &KeyPair, subject: &KeyPair, permissions: Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ed25519-nkey"}"#);
    let claims = json!({
        "iss":issuer.public_key(), "sub":subject.public_key(),
        "iat":time::OffsetDateTime::now_utc().unix_timestamp(),
        "jti":uuid::Uuid::new_v4().simple().to_string(), "name":"wake-fixture", "nats":permissions
    });
    let body = format!("{header}.{}", URL_SAFE_NO_PAD.encode(claims.to_string()));
    let signature = issuer
        .sign(body.as_bytes())
        .expect("sign disposable claims");
    format!("{body}.{}", URL_SAFE_NO_PAD.encode(signature))
}

pub(super) fn credentials(account: &KeyPair, subscribe: bool) -> String {
    let user = KeyPair::new_user();
    let allow = json!({"allow":[WAKE_SUBJECT_FILTER]});
    let sub = if subscribe {
        allow.clone()
    } else {
        json!({"deny":[">"]})
    };
    let token = signed(
        account,
        &user,
        json!({
            "type":"user","version":2,"pub":allow,"sub":sub,"payload":16,"subs":1,"data":65536
        }),
    );
    let seed = user.seed().expect("ephemeral user");
    format!(
        "-----BEGIN NATS USER JWT-----\n{token}\n------END NATS USER JWT------\n\n-----BEGIN USER NKEY SEED-----\n{seed}\n------END USER NKEY SEED------\n"
    )
}

pub(super) async fn isolated_account() -> (support::nats::TestNats, KeyPair) {
    let operator = KeyPair::new_operator();
    let account = KeyPair::new_account();
    let root = signed(&operator, &operator, json!({"type":"operator","version":2}));
    let claim = signed(
        &operator,
        &account,
        json!({
            "type":"account","version":2,
            "limits":{"subs":-1,"data":-1,"payload":-1,"imports":-1,"exports":-1,"conn":-1,"leaf":-1}
        }),
    );
    let config = format!(
        "operator: {root}\nresolver: MEMORY\nresolver_preload: {{ {}: {claim} }}\n",
        account.public_key()
    );
    let broker = support::nats::with_account(config.into_bytes()).await;
    (broker, account)
}

#[tokio::test]
async fn broker_limits_wake_bytes_and_the_receiver_disconnects_under_flood() {
    let (broker, account) = isolated_account().await;
    let dir = tempfile::tempdir().expect("private directory");
    let file = dir.path().join("engine.creds");
    std::fs::write(&file, credentials(&account, true)).expect("write engine credentials");
    let receiver = NatsWake::connect(
        NatsWakeConfig::new(
            broker.url(),
            NatsWakeAuth::CredentialsFile(file.display().to_string()),
            [1; 16],
        ),
        Default::default(),
        true,
    )
    .expect("start subscriber");
    assert!(
        support::bounded::within(
            "scoped user",
            Duration::from_secs(10),
            receiver.wait_until_ready()
        )
        .await
    );

    let connect = || {
        async_nats::ConnectOptions::new()
            .credentials(&credentials(&account, false))
            .expect("NATS credentials")
            .max_reconnects(1)
    };
    let disconnected = std::sync::Arc::new(tokio::sync::Notify::new());
    let signal = disconnected.clone();
    let client = connect()
        .event_callback(move |event| {
            let signal = signal.clone();
            async move {
                if matches!(
                    event,
                    async_nats::Event::Disconnected | async_nats::Event::Closed
                ) {
                    signal.notify_one();
                }
            }
        })
        .connect(broker.url())
        .await
        .expect("publisher");
    let subject = "sagat.wake.v1.malformed";
    client
        .publish(subject, vec![2; 16].into())
        .await
        .expect("valid payload");
    client.flush().await.expect("accepted");
    let sent = client.publish(subject, vec![2; 17].into()).await;
    if sent.is_ok() {
        support::bounded::within(
            "broker closes oversized publisher",
            Duration::from_secs(3),
            disconnected.notified(),
        )
        .await;
    }
    assert!(receiver.is_ready());
    let sender = connect()
        .connect(broker.url())
        .await
        .expect("fresh publisher");
    support::bounded::within("shed excess input", Duration::from_secs(10), async {
        while receiver.is_ready() {
            for _ in 0..128 {
                sender
                    .publish(subject, vec![2; 16].into())
                    .await
                    .expect("send bounded hint");
            }
            sender.flush().await.expect("batch");
            tokio::task::yield_now().await;
        }
    })
    .await;
    receiver.shutdown().await;
}
