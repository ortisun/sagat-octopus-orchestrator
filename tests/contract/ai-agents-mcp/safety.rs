use super::{contracts, read, rest::api};
use serde_json::{Value, json};

fn validate_ref(schema: &Value, path: &str) -> jsonschema::Validator {
    let mut root =
        json!({"$schema":"https://json-schema.org/draft/2020-12/schema","$ref":format!("#{path}")});
    for key in ["components", "$defs"] {
        if let Some(value) = schema.get(key) {
            root[key] = value.clone();
        }
    }
    jsonschema::validator_for(&root).expect("resolvable reference")
}

#[test]
fn every_tool_schema_is_recursively_closed_and_bounded() {
    let schema = read("workflow.schema.json");
    let v = validate_ref(&schema, "/$defs/agentClosedSchema");
    let valid = json!({"type":"object","properties":{"ids":{"type":"array","maxItems":3,"items":{"type":"string","maxLength":20}}},"additionalProperties":false});
    v.validate(&valid).expect("bounded nested values");
    for path in [
        "/additionalProperties",
        "/properties/ids/maxItems",
        "/properties/ids/items",
        "/properties/ids/items/maxLength",
    ] {
        let mut invalid = valid.clone();
        let (parent, key) = path.rsplit_once('/').expect("pointer");
        invalid
            .pointer_mut(parent)
            .expect("parent")
            .as_object_mut()
            .expect("object")
            .remove(key);
        assert!(!v.is_valid(&invalid), "{path}");
    }
}

#[test]
fn read_operation_tools_still_require_a_policy() {
    let schema = read("workflow.schema.json");
    let v = validate_ref(&schema, "/$defs/agentTool");
    let mut tool = json!({"kind":"operation","effect":"read","name":"lookup","description":"Lookup","resource":{"name":"lookup"},"operation":"http.request","request":{},"inputSchema":{"type":"object","properties":{},"additionalProperties":false}});
    assert!(!v.is_valid(&tool));
    tool["approval"] = json!("none");
    assert!(!v.is_valid(&tool));
    tool["approval"] = json!({"policy":{"roles":["admin"]},"timeoutMs":60000});
    v.validate(&tool).expect("an approved operation");
}

#[test]
fn script_tools_need_a_bounded_input_schema() {
    let schema = read("workflow.schema.json");
    let v = validate_ref(&schema, "/$defs/agentTool");
    let mut script = json!({
        "kind":"script", "name":"check", "description":"Check input", "effect":"read",
        "artifactDigest":format!("sha256:{}", "a".repeat(64))
    });
    assert!(!v.is_valid(&script));
    script["inputSchema"] = json!({"type":"string","maxLength":20});
    v.validate(&script).expect("bounded script input");
}

#[test]
fn the_model_request_has_only_one_carrier() {
    let descriptor = protox::compile(["worker.proto"], [contracts()]).expect("worker protocol");
    let msg = descriptor
        .file
        .iter()
        .flat_map(|file| &file.message_type)
        .find(|msg| msg.name() == "ResolvedModelCall")
        .expect("resolved call");
    for name in ["request_json", "request_blob_ref"] {
        let field = msg
            .field
            .iter()
            .find(|field| field.name() == name)
            .expect("carrier");
        assert_eq!(field.oneof_index, Some(0));
    }
}

#[test]
fn returned_metadata_cannot_embed_credential_values() {
    let doc = api();
    for (name, field) in [
        ("AiProvider", "credential"),
        ("AiProvider", "settings"),
        ("McpServer", "auth"),
    ] {
        let validator = validate_ref(
            &doc,
            &format!("/components/schemas/{name}/properties/{field}"),
        );
        assert!(
            !validator.is_valid(&json!({"mode":"bearer","secrets":{},"accessToken":"raw"})),
            "{name}.{field}"
        );
    }
}

#[test]
fn endpoint_contracts_reject_insecure_and_credential_bearing_urls() {
    let doc = api();
    for path in [
        "PutAiProviderRequest/properties/settings/properties/baseUrl",
        "PutMcpServerRequest/properties/url",
        "PutMcpServerRequest/properties/auth/properties/tokenEndpoint",
    ] {
        let v = validate_ref(&doc, &format!("/components/schemas/{path}"));
        assert!(v.is_valid(&json!("https://example.org:8443/v1")));
        for url in [
            "http://example.org",
            "https://user@example.org",
            "https://example.org/?key=hidden",
            "https://example.org/#hidden",
            "https://example.org\\@host",
        ] {
            assert!(!v.is_valid(&json!(url)), "{path}");
        }
    }
}

#[test]
fn transcript_and_approval_views_are_not_raw_payloads() {
    let doc = api();
    let input = validate_ref(
        &doc,
        "/components/schemas/AgentToolCallView/properties/input",
    );
    assert!(
        input.is_valid(
            &json!({"kind":"withheld","type":"object","level":"secret","reason":"SECRET"})
        )
    );
    assert!(!input.is_valid(&json!({"raw":123})));
    let view = validate_ref(
        &doc,
        "/components/schemas/AgentTranscriptPage/properties/entries/items/properties/body",
    );
    let mut body = json!({"schemaVersion":1,"turn":1,"stopReason":"end_turn","blocks":[{"type":"opaque","providerKind":"anthropic","blockType":"thinking"}],"usage":{"known":false}});
    assert!(view.is_valid(&body));
    let mut internal = body.clone();
    internal["providerRequestId"] = json!("internal");
    assert!(!view.is_valid(&internal));
    body["blocks"][0]["bytesBase64"] = json!("YQ==");
    assert!(!view.is_valid(&body));
}

#[test]
fn a_tool_result_is_not_an_assistant_turn() {
    let doc = api();
    let v = validate_ref(
        &doc,
        "/components/schemas/AgentTranscriptPage/properties/entries/items",
    );
    let mut entry = json!({
        "entry":2,"kind":"TOOL_RESULTS","turn":1,
        "body":{"turn":1,"results":[{"callIndex":1,"status":"ok","content":{"kind":"value","level":"pii","type":"string","value":"received"}}]}
    });
    v.validate(&entry).expect("ordered results");
    entry["kind"] = json!("ASSISTANT");
    assert!(!v.is_valid(&entry));
}
