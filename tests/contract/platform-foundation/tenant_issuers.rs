//! Issuers trusted for one tenant each (Architecture decision 0158): the tenant comes from the issuer, never from the
//! token, and nothing one tenant's issuer signs reaches another tenant.

use sagat_api_http::auth::{
    AuthError, InvalidReason, TenantIssuer, VerifiedClaims, install_crypto_provider,
};
use sagat_api_http::{AuthConfig, TokenVerifier};
use serde_json::json;

use crate::support::oidc::{AUDIENCE, ISSUER, Mode, TestIdp, TokenBuilder};

const ACME: &str = "https://id.test.invalid/t/acme";
const GLOBEX: &str = "https://id.test.invalid/t/globex";

/// The deployment issuer and one issuer for each of two tenants, each with keys of its own.
struct World {
    deployment: TestIdp,
    acme: TestIdp,
    globex: TestIdp,
    verifier: TokenVerifier,
}

async fn world() -> World {
    install_crypto_provider();
    let (deployment, acme, globex) = (
        TestIdp::start().await,
        TestIdp::start().await,
        TestIdp::start().await,
    );
    let mut config = AuthConfig::new(ISSUER, AUDIENCE, deployment.jwks_url());
    config.allow_insecure_jwks_http = true;
    config.tenant_issuers = vec![
        trusted(ACME, &acme, "acme"),
        trusted(GLOBEX, &globex, "globex"),
    ];
    let verifier = TokenVerifier::from_config(&config, 512).expect("a verifier");
    World {
        deployment,
        acme,
        globex,
        verifier,
    }
}

fn trusted(issuer: &str, idp: &TestIdp, tenant: &str) -> TenantIssuer {
    TenantIssuer {
        issuer: issuer.to_owned(),
        jwks_uri: idp.jwks_url(),
        tenant: tenant.to_owned(),
    }
}

/// A token as Hodor writes one for a workload: RFC 9068, with no claim that names the tenant.
fn workload(idp: &TestIdp, issuer: &str) -> TokenBuilder {
    idp.token("0193f1d0-8e2b-7a44-b1c9-6d0f3e5a2b17", "unused")
        .without("tenant")
        .claim("iss", json!(issuer))
        .claim("principal_kind", json!("service_account"))
        .typ(Some("at+jwt"))
}

fn invalid(reason: InvalidReason) -> Result<VerifiedClaims, AuthError> {
    Err(AuthError::Invalid(reason))
}

#[tokio::test]
async fn a_token_without_a_tenant_claim_gets_the_tenant_of_its_issuer() {
    let w = world().await;

    let acme = w.verifier.verify(&workload(&w.acme, ACME).build()).await;
    let globex = w
        .verifier
        .verify(&workload(&w.globex, GLOBEX).build())
        .await;

    assert_eq!(acme.map(|c| c.tenant), Ok("acme".to_owned()));
    assert_eq!(globex.map(|c| c.tenant), Ok("globex".to_owned()));
}

#[tokio::test]
async fn a_tenant_claim_cannot_move_a_token_to_another_tenant() {
    let w = world().await;
    let token = workload(&w.acme, ACME)
        .claim("tenant", json!("globex"))
        .build();

    let claims = w.verifier.verify(&token).await;

    assert_eq!(claims.map(|c| c.tenant), Ok("acme".to_owned()));
}

#[tokio::test]
async fn a_tenant_issuer_cannot_speak_for_another_issuer() {
    let w = world().await;

    // Signed by acme's keys, naming the other issuers: each is checked with its own keys only.
    for issuer in [GLOBEX, ISSUER] {
        let token = workload(&w.acme, issuer)
            .claim("tenant", json!("globex"))
            .build();
        assert_eq!(
            w.verifier.verify(&token).await,
            invalid(InvalidReason::UnknownKey),
            "{issuer}"
        );
    }
}

#[tokio::test]
async fn a_shared_key_identifier_does_not_share_a_key() {
    let w = world().await;
    let kid = w.globex.key.lock().expect("key").kid.clone();
    let token = workload(&w.acme, GLOBEX).kid(Some(&kid)).build();

    assert_eq!(
        w.verifier.verify(&token).await,
        invalid(InvalidReason::Signature)
    );
}

#[tokio::test]
async fn an_issuer_nobody_configured_is_refused() {
    let w = world().await;
    for issuer in [
        json!("https://id.test.invalid/t/initech"),
        json!("https://id.test.invalid/t/acme/"),
        json!([ACME]),
    ] {
        let token = workload(&w.acme, ACME).claim("iss", issuer.clone()).build();
        assert!(w.verifier.verify(&token).await.is_err(), "{issuer}");
    }
}

#[tokio::test]
async fn the_deployment_issuer_works_as_before() {
    let w = world().await;

    let claims = w
        .verifier
        .verify(&w.deployment.token("alice", "globex").build())
        .await
        .expect("the deployment issuer names the tenant with its claim");

    assert_eq!(claims.tenant, "globex");
    assert_eq!(claims.budget_key(), "alice");
}

#[tokio::test]
async fn only_an_access_token_for_this_api_is_taken() {
    let w = world().await;

    let id_token = workload(&w.acme, ACME).typ(Some("JWT")).build();
    assert_eq!(
        w.verifier.verify(&id_token).await,
        invalid(InvalidReason::TokenType)
    );
    let elsewhere = workload(&w.acme, ACME)
        .claim("aud", json!("another-api"))
        .build();
    assert_eq!(
        w.verifier.verify(&elsewhere).await,
        invalid(InvalidReason::Audience)
    );
}

#[tokio::test]
async fn a_delegated_or_key_bound_token_is_refused() {
    let w = world().await;
    for (name, value) in [
        ("act", json!({"sub": "agent-1", "principal_kind": "agent"})),
        ("cnf", json!({"jkt": "thumbprint"})),
    ] {
        let token = workload(&w.acme, ACME).claim(name, value).build();
        assert_eq!(
            w.verifier.verify(&token).await,
            invalid(InvalidReason::UnsupportedClaim),
            "{name}"
        );
    }
}

#[tokio::test]
async fn the_same_subject_of_two_issuers_does_not_share_a_budget() {
    let w = world().await;
    let mut keys = Vec::new();
    for token in [
        w.deployment.token("same", "acme").build(),
        w.deployment.token("acme\u{1f}same", "acme").build(),
        workload(&w.acme, ACME).claim("sub", json!("same")).build(),
        workload(&w.globex, GLOBEX)
            .claim("sub", json!("same"))
            .build(),
    ] {
        keys.push(w.verifier.verify(&token).await.expect("valid").budget_key());
    }
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 4, "{keys:?}");
}

#[tokio::test]
async fn an_issuer_that_is_down_stops_only_its_own_tenant() {
    let w = world().await;
    w.acme.set_mode(Mode::Status(503));

    assert_eq!(
        w.verifier.verify(&workload(&w.acme, ACME).build()).await,
        Err(AuthError::Unavailable)
    );
    assert!(
        w.verifier
            .verify(&workload(&w.globex, GLOBEX).build())
            .await
            .is_ok()
    );
}
