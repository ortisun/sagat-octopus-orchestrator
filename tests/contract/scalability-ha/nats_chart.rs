use super::*;
use serde_json::json;

/// The platform's NATS broker takes only clients with credentials. Without them, anything that reaches
/// the broker could publish and read the platform's hints; a tenant's connector is kept away from it by
/// the address guard, and the chart closes the other half: a NATS URL with no Secret of credentials
/// does not render, whether the transport is chosen explicitly or left to the URL.
#[test]
fn a_nats_url_without_credentials_does_not_render() {
    for transport in ["", "nats"] {
        let why = helm(&with(
            &json!({"eventTransport": transport, "nats": {"credentialsSecret": ""}}),
        ))
        .expect_err("a NATS URL without credentials rendered");
        assert!(
            why.contains("nats.credentialsSecret is required when nats.url is set"),
            "transport {transport:?}: {why}"
        );
    }
}

#[test]
fn credentials_are_needed_only_while_nats_is_in_use() {
    for values in [
        json!({"nats": {"url": "", "credentialsSecret": ""}}),
        json!({"eventTransport": "none", "nats": {"credentialsSecret": ""}}),
    ] {
        let docs = render(&with(&values));
        let env = env_of(named(
            &docs,
            "Deployment",
            "sagat-octopus-orchestrator-engine",
        ));
        assert!(!env.contains_key("SAGAT_NATS_URL"), "{values}");
    }
    let docs = render(&with(&json!({})));
    let env = env_of(named(
        &docs,
        "Deployment",
        "sagat-octopus-orchestrator-engine",
    ));
    assert_eq!(env["SAGAT_NATS_URL"], "nats://nats.nats:4222");
    assert_eq!(
        env["SAGAT_NATS_CREDENTIALS_FILE"],
        "/etc/sagat/nats/nats.creds"
    );
}
