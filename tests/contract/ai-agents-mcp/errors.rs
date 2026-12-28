use sagat_api_http::error::ErrorCode;
use serde_json::Value;

const CONTRACT: &str = include_str!("../../../docs/specs/025-ai-agents-mcp/contracts/errors.md");

#[test]
fn managed_failures_are_declared_once_and_retry_only_when_safe() {
    let catalog: Value =
        serde_json::from_str(include_str!("../../../sdks/error-catalog.json")).expect("catalog");
    let errors = catalog["errors"].as_array().expect("errors");
    let mut checked = 0;
    for row in CONTRACT
        .lines()
        .skip_while(|l| !l.starts_with("## Durable failure"))
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
    {
        for code in row
            .split('|')
            .nth(1)
            .unwrap_or_default()
            .split('`')
            .skip(1)
            .step_by(2)
        {
            let entries: Vec<_> = errors.iter().filter(|e| e["code"] == code).collect();
            assert_eq!(entries.len(), 1, "{code}");
            let entry = entries[0];
            assert_eq!(entry["origin"], "worker", "{code}");
            assert!(entry["remediation"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(entry["grpc"].is_string());
            assert_eq!(
                entry["retryable"],
                matches!(
                    code,
                    "AI_RATE_LIMITED"
                        | "AI_PROVIDER_UNAVAILABLE"
                        | "AI_RESPONSE_INCOMPLETE"
                        | "AI_CREDENTIAL_UNAVAILABLE"
                        | "AI_MCP_UNAVAILABLE"
                ),
                "{code}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 31);
}

#[test]
fn mcp_and_ai_rejections_have_specific_remediation() {
    let doc = super::rest::api();
    let details = &doc["components"]["schemas"]["Error"]["properties"]["details"];
    let description = details["description"].as_str().expect("details");
    let mut checked = 0;
    for row in CONTRACT
        .split("## API reasons")
        .nth(1)
        .expect("reasons")
        .split("## Durable")
        .next()
        .expect("table")
        .lines()
    {
        let columns: Vec<_> = row.split('|').collect();
        if columns.len() < 5 {
            continue;
        }
        let kind = match columns[2].split('`').nth(1) {
            Some("VALIDATION_FAILED") => ErrorCode::ValidationFailed,
            Some("FORBIDDEN") => ErrorCode::Forbidden,
            Some("CONFLICT") => ErrorCode::Conflict,
            _ => continue,
        };
        for reason in columns[3]
            .split('`')
            .skip(1)
            .step_by(2)
            .take_while(|s| s.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
        {
            assert!(description.contains(reason), "{reason}");
            assert_ne!(
                kind.remediation(Some(reason)),
                kind.remediation(None),
                "{reason}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 30);
    for (kind, reason) in [
        (ErrorCode::ValidationFailed, "INVALID_TOOL"),
        (ErrorCode::ValidationFailed, "UNATTENDED_WRITE_TOOL"),
        (
            ErrorCode::ValidationFailed,
            "MCP_RESULT_CLASSIFICATION_EXCEEDED",
        ),
        (ErrorCode::Conflict, "MCP_SERVER_PAUSED"),
        (ErrorCode::Forbidden, "APPROVAL_INPUT_WITHHELD"),
    ] {
        assert_ne!(
            kind.remediation(Some(reason)),
            kind.remediation(None),
            "{reason}"
        );
    }
}
