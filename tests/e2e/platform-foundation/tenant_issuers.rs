//! Issuers trusted for one tenant each (Architecture decision 0158), through the processes an operator runs.

use std::time::Duration;

use reqwest::{Client, StatusCode};
use sagat_api_grpc::pb::AppendStepLogsRequest;
use sagat_api_http::RateLimitConfig;
use sagat_api_http::auth::TenantIssuer;
use sagat_control_plane::config::{Environment, ProvisionConfig, ServeConfig};
use sagat_control_plane::provision_tenant;
use serde_json::json;
use tokio::task::JoinSet;

use super::us03::{Running, config, serve_config};
use crate::support::oidc::{Mode, TestIdp, TokenBuilder};
use crate::support::worker::{RunningEngine, Worker, engine_env, platform};
use crate::support::{TestDb, migrated_db};

const SUBJECT: &str = "workload-1";
/// A budget of one request that does not refill during a test.
const ONE: RateLimitConfig = RateLimitConfig {
    per_second: 0.001,
    burst: 1.0,
};

fn issuer(tenant: &str) -> String {
    format!("https://id.test.invalid/t/{tenant}")
}

/// A token as a provider with one issuer for each tenant writes it: no claim names the tenant.
fn workload(idp: &TestIdp, tenant: &str, subject: &str) -> TokenBuilder {
    idp.token(subject, "unused")
        .without("tenant")
        .claim("iss", json!(issuer(tenant)))
        .typ(Some("at+jwt"))
}

/// A control plane with the tenants acme and globex, whose administrators have the same subject, so that only the
/// tenant can tell them apart. Each tenant has an issuer of its own beside the deployment's.
struct World {
    /// Dropped with the world: the database goes with it.
    _db: TestDb,
    deployment: TestIdp,
    acme: TestIdp,
    globex: TestIdp,
    api: Running,
}

impl World {
    async fn start(adjust: impl FnOnce(&mut ServeConfig)) -> Self {
        let db = migrated_db().await;
        let dev = config(&db, Environment::Dev);
        for slug in ["acme", "globex"] {
            let request = ProvisionConfig {
                tenant_slug: slug.into(),
                admin_subject: SUBJECT.into(),
            };
            provision_tenant(&dev, &request).await.expect("provisioned");
        }
        let (deployment, acme, globex) = (
            TestIdp::start().await,
            TestIdp::start().await,
            TestIdp::start().await,
        );
        let mut settings = serve_config(&deployment.jwks_url());
        settings.auth.tenant_issuers = [("acme", &acme), ("globex", &globex)]
            .map(|(tenant, idp)| TenantIssuer {
                issuer: issuer(tenant),
                jwks_uri: idp.jwks_url(),
                tenant: tenant.into(),
            })
            .to_vec();
        adjust(&mut settings);
        let api = Running::start(dev, settings).await;
        Self {
            _db: db,
            deployment,
            acme,
            globex,
            api,
        }
    }

    fn context(&self, token: String) -> impl Future<Output = (StatusCode, String)> + use<> {
        let request = Client::new()
            .get(self.api.url("/auth/context"))
            .bearer_auth(token);
        async move {
            let response = request.send().await.expect("send");
            let status = response.status();
            (status, response.text().await.expect("body"))
        }
    }
}

#[tokio::test]
async fn a_workload_of_a_tenants_own_issuer_reaches_that_tenant_and_no_other() {
    let w = World::start(|_| {}).await;

    // Whether its token names no tenant or names the other one
    for token in [
        workload(&w.acme, "acme", SUBJECT).build(),
        workload(&w.acme, "acme", SUBJECT)
            .claim("tenant", json!("globex"))
            .build(),
    ] {
        let (status, body) = w.context(token).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("acme") && !body.contains("globex"), "{body}");
    }
    // And the deployment issuer still reaches both
    for slug in ["acme", "globex"] {
        let (status, body) = w.context(w.deployment.token(SUBJECT, slug).build()).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains(slug), "{body}");
    }
    w.api.stop().await.expect("clean shutdown");
}

#[tokio::test]
async fn issuers_that_hang_leave_room_for_every_other_tenant() {
    // Far fewer than the default: the room that is left must follow the operator's setting.
    const SLOTS: usize = 32;
    let w = World::start(|settings| {
        settings.limits.max_in_flight = SLOTS;
        settings.limits.max_in_flight_per_tenant = SLOTS;
    })
    .await;
    // The deployment issuer's keys are cached. Both tenants' issuers accept connections and never answer.
    let globex = w.deployment.token(SUBJECT, "globex").build();
    assert_eq!(w.context(globex.clone()).await.0, 200);
    w.acme.set_mode(Mode::Hang);
    w.globex.set_mode(Mode::Hang);

    // More requests than the process has slots, from both issuers
    let mut calls = JoinSet::new();
    for _ in 0..SLOTS {
        calls.spawn(w.context(workload(&w.acme, "acme", SUBJECT).build()));
        calls.spawn(w.context(workload(&w.globex, "globex", SUBJECT).build()));
    }
    // A quarter of the slots may wait for keys. The rest hear at once that they should try again.
    let answered = tokio::time::timeout(Duration::from_secs(3), async {
        for _ in 0..SLOTS * 2 - SLOTS / 4 {
            let (status, body) = calls.join_next().await.expect("a call").expect("joined");
            assert_eq!(status, 503, "{body}");
        }
    })
    .await;

    let (status, body) = w.context(globex.clone()).await;
    assert_eq!(status, 200, "another tenant is refused: {body}");
    assert!(answered.is_ok(), "too many requests wait for keys");
}

#[tokio::test]
async fn one_tenants_issuer_cannot_spend_the_budget_of_another_tenants_subject() {
    let w = World::start(|settings| settings.subject_rate_limit = ONE).await;
    let acme = workload(&w.acme, "acme", SUBJECT).build();

    assert_eq!(w.context(acme.clone()).await.0, 200);
    assert_eq!(w.context(acme.clone()).await.0, 429, "the budget is spent");

    let (status, body) = w
        .context(workload(&w.globex, "globex", SUBJECT).build())
        .await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn an_issuer_that_invents_subjects_stops_reaching_the_database() {
    let w = World::start(|settings| {
        settings.subject_rate_limit = ONE;
        settings.auth.tenant_issuer_strangers = RateLimitConfig {
            per_second: 0.01,
            burst: 1.0,
        };
    })
    .await;

    let (status, _) = w
        .context(workload(&w.acme, "acme", "stranger-1").build())
        .await;
    assert_eq!(status, 401);
    let (status, _) = w
        .context(workload(&w.acme, "acme", "stranger-2").build())
        .await;
    assert_eq!(status, 429, "a new subject brings no new budget");

    // Not even its members are looked up now, and they do not pay for it with a budget of their own: the answer names
    // the wait of the issuer's budget, a tenth of the subject's
    for _ in 0..2 {
        let response = Client::new()
            .get(w.api.url("/auth/context"))
            .bearer_auth(workload(&w.acme, "acme", SUBJECT).build())
            .send()
            .await
            .expect("send");
        assert_eq!(response.status(), 429);
        let wait = response.headers()["retry-after"].to_str().expect("text");
        assert!(wait.parse::<u64>().expect("seconds") <= 100, "{wait}");
    }

    // Another tenant's issuer, and the deployment's, are not affected
    for token in [
        workload(&w.globex, "globex", SUBJECT).build(),
        w.deployment.token(SUBJECT, "acme").build(),
    ] {
        let (status, body) = w.context(token).await;
        assert_eq!(status, 200, "{body}");
    }
}

#[tokio::test]
async fn the_engine_takes_a_worker_of_a_tenants_own_issuer() {
    let p = platform().await;
    let own = TestIdp::start().await;
    let list = json!([{ "issuer": issuer("acme"), "jwksUri": own.jwks_url(), "tenant": "acme" }]);
    let settings = [("SAGAT_OIDC_TENANT_ISSUERS", &*list.to_string())];
    let engine = RunningEngine::start(engine_env(&p.api.db, &p.api.idp, &settings)).await;
    let mut worker = p.worker_at(&engine.grpc_url, "wendy").await;

    let register = |token: TokenBuilder| {
        worker.req_with_token(Worker::register_message(&["act.a"], 1), &token.build())
    };
    let listed = register(workload(&own, "acme", "wendy"));
    let unlisted = register(workload(&own, "initech", "wendy"));

    worker
        .client
        .register_worker(listed)
        .await
        .expect("a worker of acme's issuer");
    let refused = worker
        .client
        .register_worker(unlisted)
        .await
        .expect_err("an issuer nobody listed");
    assert_eq!(refused.code(), tonic::Code::Unauthenticated);
}

#[tokio::test]
async fn a_batch_of_step_logs_never_waits_for_a_tenants_keys() {
    // Given an engine with one place for batches, and acme's issuer that hangs
    let p = platform().await;
    let own = TestIdp::start().await;
    own.set_mode(Mode::Hang);
    let list = json!([{ "issuer": issuer("acme"), "jwksUri": own.jwks_url(), "tenant": "acme" }]);
    let settings = [
        ("SAGAT_OIDC_TENANT_ISSUERS", &*list.to_string()),
        ("SAGAT_GRPC_MAX_LOG_CALLS", "1"),
    ];
    let engine = RunningEngine::start(engine_env(&p.api.db, &p.api.idp, &settings)).await;
    let mut worker = p.worker_at(&engine.grpc_url, "wendy").await;
    let token = workload(&own, "acme", "wendy").build();

    // When a batch of that issuer comes, then it is refused at once and may be sent again: waiting would hold the place
    // that the batches of every tenant share
    let batch = worker.req_with_token(AppendStepLogsRequest::default(), &token);
    let refused = tokio::time::timeout(
        Duration::from_secs(2),
        worker.client.append_step_logs(batch),
    )
    .await
    .expect("answered at once")
    .expect_err("the keys are unknown");
    assert_eq!(refused.code(), tonic::Code::Unavailable, "{refused}");
}
