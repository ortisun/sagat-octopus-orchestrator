//! Requirement 050-002. Clients may offer only the names the serving replica advertises.

use crate::support::api::{Options, json_of, start_with};
use crate::support::contract::OpenApi;
use serde_json::{Value, json};

#[tokio::test]
async fn capabilities_follow_the_switches_a_server_was_started_with() {
    let contract = OpenApi::load();
    for collection_operators in [false, true] {
        let api = start_with(Options {
            collection_operators,
            ..Options::default()
        })
        .await;
        let expected = if collection_operators {
            json!(["workflow.collection-operators"])
        } else {
            json!([])
        };
        for (tenant, subject) in [("east", "emma"), ("west", "will")] {
            api.tenant(tenant, subject).await;
            let response = api.get_as("/version", subject, tenant).await;
            assert_eq!(response.status(), 200);
            let body = json_of(response).await;
            contract
                .validate_body("GET", "/version", 200, &body)
                .expect("version response schema")
                .expect("valid platform version");
            assert_eq!(body["capabilities"], expected);
        }
    }
}

#[test]
fn a_reader_ignores_an_unknown_capability() {
    let spec = OpenApi::load();
    let mut response = json!({
        "service":"sagat-octopus-orchestrator", "version":"0.3.0", "apiVersion":"v1",
        "workerProtocol":{"minimum":"1.0","maximum":"1.6"}
    });
    let valid = |body: &Value| {
        spec.validate_body("GET", "/version", 200, body)
            .expect("version response schema")
            .is_ok()
    };
    assert!(valid(&response));
    response["capabilities"] = json!(["future.editor-v2", "workflow.reset-reapply"]);
    assert!(valid(&response));
    response["capabilities"] = json!(["unscoped"]);
    assert!(!valid(&response));
    response["capabilities"] = json!(
        (0..129)
            .map(|i| format!("other.field-{i}"))
            .collect::<Vec<_>>()
    );
    assert!(!valid(&response));
}

#[test]
fn every_advertised_capability_is_a_known_value() {
    use sagat_application::capabilities::AdvertisedCapability;
    let api: Value = serde_saphyr::from_str(include_str!("../../../../contracts/openapi.yaml"))
        .expect("valid contract");
    let names = AdvertisedCapability::ALL.map(AdvertisedCapability::as_str);
    let schema = &api["components"]["schemas"]["PlatformVersion"]["properties"]["capabilities"];
    assert_eq!(schema["x-known-values"], json!(names));
    assert!(schema["items"].get("enum").is_none());
}
