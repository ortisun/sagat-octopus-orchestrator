//! The agent contracts can be published without enabling a runner or an MCP endpoint.
#![allow(clippy::expect_used, clippy::panic)]

mod errors;
mod rest;
mod safety;

use serde_json::{Value, json};
use std::path::PathBuf;

fn contracts() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contracts")
}

fn read(file: &str) -> Value {
    serde_json::from_slice(&std::fs::read(contracts().join(file)).expect("canonical contract"))
        .expect("JSON")
}

#[test]
fn agent_is_an_additive_root_node_and_its_references_resolve() {
    let schema = read("workflow.schema.json");
    let nodes = schema["$defs"]["node"]["oneOf"]
        .as_array()
        .expect("node kinds");
    assert!(nodes.contains(&json!({"$ref":"#/$defs/agent"})));
    let fragment: Value = serde_json::from_str(include_str!(
        "../../../docs/specs/025-ai-agents-mcp/contracts/agent-node.schema.json"
    ))
    .expect("approved schema");
    for (name, definition) in fragment["$defs"].as_object().expect("definitions") {
        assert_eq!(&schema["$defs"][name], definition, "{name}");
    }
    let agent =
        json!({"$schema":schema["$schema"], "$defs":schema["$defs"], "$ref":"#/$defs/agent"});
    let validator = jsonschema::validator_for(&agent).expect("agent references");
    let mut sample = fragment["examples"][0].clone();
    validator.validate(&sample).expect("approved example");
    sample["credentials"] = json!("never an inline credential");
    assert!(!validator.is_valid(&sample));
}

#[test]
fn debug_does_not_disclose_resolved_model_requests_or_mcp_arguments() {
    use sagat_api_grpc::pb::{ResolvedMcpCall, ResolvedModelCall};
    let model = ResolvedModelCall {
        request: Some(
            sagat_api_grpc::pb::resolved_model_call::Request::RequestJson(
                "private-model-input".into(),
            ),
        ),
        ..Default::default()
    };
    let tool = ResolvedMcpCall {
        arguments_json: "private-tool-input".into(),
        ..Default::default()
    };
    assert!(!format!("{model:?} {tool:?}").contains("private-"));
}

#[test]
fn model_turn_is_versioned_and_closed() {
    let schema = read("model-turn.schema.json");
    let validator = jsonschema::validator_for(&schema).expect("model turn schema");
    assert_eq!(schema["properties"]["schemaVersion"]["const"], 1);
    assert_eq!(schema["additionalProperties"], false);
    let fragment: Value = serde_json::from_str(include_str!(
        "../../../docs/specs/025-ai-agents-mcp/contracts/model-turn.schema.json"
    ))
    .expect("approved result");
    for (key, value) in fragment.as_object().expect("schema") {
        if !matches!(key.as_str(), "$id" | "title" | "description") {
            assert_eq!(schema[key], *value, "{key}");
        }
    }
    let sample = json!({"schemaVersion":1, "turn":1, "stopReason":"end_turn", "blocks":[], "usage":{"known":false}});
    validator
        .validate(&sample)
        .expect("usage may be unavailable");
    for (field, value) in [
        ("schemaVersion", json!(2)),
        ("turn", json!(0)),
        ("turn", json!(65)),
        ("stopReason", json!("unrecognized")),
        ("usage", json!({"known":true, "inputTokens":-1})),
        ("usage", json!({"known":true})),
        ("rawResponse", json!("provider wire data")),
    ] {
        let mut invalid = sample.clone();
        invalid[field] = value;
        assert!(!validator.is_valid(&invalid), "{field}");
    }
}

#[test]
fn both_resolvers_are_unary_and_bound_to_a_lease() {
    let descriptor = protox::compile(["worker.proto"], [contracts()]).expect("worker protocol");
    let service = descriptor
        .file
        .iter()
        .flat_map(|file| &file.service)
        .find(|s| s.name() == "WorkerService")
        .expect("worker service");
    for kind in ["Model", "Mcp"] {
        let method = service
            .method
            .iter()
            .find(|method| method.name() == format!("Resolve{kind}Call"))
            .expect("resolver");
        assert_eq!(
            method.input_type(),
            ".sagat_octopus_orchestrator.v1.ResolveSecretsRequest"
        );
        assert_eq!(
            method.output_type(),
            format!(".sagat_octopus_orchestrator.v1.Resolved{kind}Call")
        );
        assert!(!method.client_streaming() && !method.server_streaming());
    }
}
