use serde_json::Value;

pub(super) fn api() -> Value {
    let raw = std::fs::read_to_string(super::contracts().join("openapi.yaml")).expect("OpenAPI");
    serde_saphyr::from_str(&raw).expect("canonical API")
}

#[test]
fn every_management_operation_has_a_delivery_marker_and_the_shared_errors() {
    let approved: Value = serde_saphyr::from_str(include_str!(
        "../../../docs/specs/025-ai-agents-mcp/contracts/ai-api.openapi.yaml"
    ))
    .expect("feature contract");
    let api = api();
    for (name, schema) in approved["components"]["schemas"]
        .as_object()
        .expect("schemas")
    {
        assert_eq!(api["components"]["schemas"][name], *schema, "{name}");
    }
    for (path, methods) in approved["paths"].as_object().expect("paths") {
        for (verb, expected) in methods.as_object().expect("path item") {
            if expected.get("operationId").is_none() {
                continue;
            }
            let actual = &api["paths"][path][verb];
            assert_eq!(
                actual["operationId"], expected["operationId"],
                "{verb} {path}"
            );
            assert_ne!(
                actual["x-planned"] == "025",
                actual["x-implemented"] == "025",
                "{verb} {path}"
            );
            for status in [
                "400", "401", "403", "404", "409", "422", "429", "503", "default",
            ] {
                let reference = actual["responses"][status]["$ref"]
                    .as_str()
                    .expect("shared error");
                assert!(
                    api.pointer(reference.trim_start_matches('#')).is_some(),
                    "{reference}"
                );
            }
        }
    }
}

#[test]
fn replaying_a_token_mint_cannot_return_the_credential() {
    let api = api();
    let responses = &api["paths"]["/namespaces/{namespaceId}/mcp-tokens"]["post"]["responses"];
    let schema = |status: &str| &responses[status]["content"]["application/json"]["schema"]["$ref"];
    assert_eq!(schema("201"), "#/components/schemas/MintedMcpToken");
    assert_eq!(schema("200"), "#/components/schemas/McpTokenMetadata");
    assert_eq!(
        responses["201"]["headers"]["Cache-Control"]["schema"]["const"],
        "private, no-store"
    );
    let metadata = &api["components"]["schemas"]["McpTokenMetadata"];
    assert_eq!(metadata["additionalProperties"], false);
    assert!(metadata["properties"].get("token").is_none());
    assert_eq!(metadata["properties"]["replayed"]["const"], true);
}
