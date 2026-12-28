use std::collections::BTreeMap;

use proptest::prelude::*;
use sagat_domain::{
    resources::{
        ResourceError, ResourceLimits, ResourceStatus,
        catalog::{
            AuthScheme, PLATFORM_RESOURCE_TYPES, ResourceCatalog, ResourceTypeKey, SettingKind,
            SlotShape,
        },
        failure::{FailureDisposition, OperationFailure},
        operations::{
            EffectKeySource, HttpMethod, IdempotencyMechanism, Operation, OperationClass,
            OperationName,
        },
    },
    variables::{
        JsonValue, MAX_VARIABLE_REFERENCES, MAX_VARIABLE_VALUE_BYTES, VariableError, VariableLevel,
        VariableName, VariableReference, VariableStatus, VariableType, VariableValue,
    },
};

#[test]
fn platform_catalog_has_the_five_immutable_v1_types() {
    assert_eq!(
        PLATFORM_RESOURCE_TYPES.map(ResourceTypeKey::as_str),
        ["http_api", "graphql", "s3_bucket", "smtp", "slack_bot"]
    );

    for key in PLATFORM_RESOURCE_TYPES {
        let definition = ResourceCatalog::version(key, 1).expect("platform v1 type");
        assert_eq!(definition.key(), key);
        assert_eq!(definition.version(), 1);
        assert_eq!(definition.executor_role(), "integration-runner");
        assert!(!definition.operations().is_empty());
        assert!(!definition.probe().is_empty());
        assert_eq!(ResourceCatalog::version(key, 0), None);
        assert_eq!(ResourceCatalog::version(key, 2), None);
    }
}

#[test]
fn catalog_declares_slots_auth_and_operations_per_type() {
    let http = ResourceCatalog::version(ResourceTypeKey::HttpApi, 1).unwrap();
    assert!(http.auth_schemes().contains(&AuthScheme::Bearer));
    assert!(http.auth_schemes().contains(&AuthScheme::Oauth));
    assert!(http.operations().contains(&OperationName::HttpRequest));
    assert!(
        http.slots()
            .iter()
            .any(|slot| slot.name() == "credential" && slot.shape() == SlotShape::OauthCredential)
    );

    let s3 = ResourceCatalog::version(ResourceTypeKey::S3Bucket, 1).unwrap();
    for operation in [
        OperationName::S3GetObject,
        OperationName::S3PutObject,
        OperationName::S3HeadObject,
        OperationName::S3ListObjects,
        OperationName::S3DeleteObject,
    ] {
        assert!(s3.operations().contains(&operation));
    }

    assert_eq!(
        ResourceCatalog::version(ResourceTypeKey::Smtp, 1)
            .unwrap()
            .slots()[0]
            .shape(),
        SlotShape::UsernamePassword
    );
}

#[test]
fn catalog_declares_closed_settings_and_host_bearing_fields() {
    let cases = [
        (ResourceTypeKey::HttpApi, "baseUrl", SettingKind::Url),
        (ResourceTypeKey::Graphql, "baseUrl", SettingKind::Url),
        (ResourceTypeKey::S3Bucket, "endpoint", SettingKind::Url),
        (ResourceTypeKey::Smtp, "host", SettingKind::Host),
        (ResourceTypeKey::SlackBot, "apiBaseUrl", SettingKind::Url),
    ];
    for (key, field, kind) in cases {
        let definition = ResourceCatalog::version(key, 1).unwrap();
        let setting = definition
            .settings()
            .iter()
            .find(|candidate| candidate.name() == field)
            .expect("host-bearing setting");
        assert_eq!(setting.kind(), kind);
        assert!(setting.is_host_bearing());
        assert!(
            definition
                .settings()
                .iter()
                .all(|candidate| { !candidate.name().is_empty() && candidate.max_bytes() > 0 })
        );
    }
}

#[test]
fn settings_refuse_embedded_credentials_and_auth_headers() {
    for url in [
        "https://alice:secret@example.com/api",
        "https://token@example.com",
        "http://user@127.0.0.1",
    ] {
        assert_eq!(
            ResourceCatalog::validate_url_setting(url),
            Err(ResourceError::CredentialInSettings)
        );
    }
    for url in [
        "https://example.com/api",
        "https://example.com:8443/api",
        "/relative/path",
    ] {
        assert_eq!(ResourceCatalog::validate_url_setting(url), Ok(()));
    }
    for header in ["Authorization", "cookie", "PROXY-AUTHORIZATION"] {
        assert_eq!(
            ResourceCatalog::validate_settings_header(header),
            Err(ResourceError::CredentialInSettings)
        );
    }
    assert_eq!(
        ResourceCatalog::validate_settings_header("X-Region"),
        Ok(())
    );
}

#[test]
fn resource_status_is_terminal_after_delete() {
    assert_eq!(
        ResourceStatus::Active.transition_to(ResourceStatus::Paused),
        Ok(())
    );
    assert_eq!(
        ResourceStatus::Paused.transition_to(ResourceStatus::Active),
        Ok(())
    );
    assert_eq!(
        ResourceStatus::Active.transition_to(ResourceStatus::Deleted),
        Ok(())
    );
    assert_eq!(
        ResourceStatus::Paused.transition_to(ResourceStatus::Deleted),
        Ok(())
    );
    assert_eq!(
        ResourceStatus::Deleted.transition_to(ResourceStatus::Active),
        Err(sagat_domain::managed_catalog::CatalogError::Missing)
    );
}

#[test]
fn resource_limits_accept_the_hard_bounds_and_reject_zero_or_over_bound() {
    assert!(ResourceLimits::new(32, 120_000, 10_000).is_ok());
    for limits in [
        ResourceLimits::new(0, 30_000, 5_000),
        ResourceLimits::new(33, 30_000, 5_000),
        ResourceLimits::new(8, 0, 5_000),
        ResourceLimits::new(8, 120_001, 5_000),
        ResourceLimits::new(8, 30_000, 10_001),
    ] {
        assert_eq!(limits, Err(ResourceError::InvalidLimits));
    }
}

#[test]
fn operation_class_is_derived_from_the_closed_operation_contract() {
    for operation in [
        Operation::HttpRequest(HttpMethod::Get),
        Operation::HttpRequest(HttpMethod::Head),
        Operation::GraphqlQuery,
        Operation::S3GetObject,
        Operation::S3HeadObject,
        Operation::S3ListObjects,
    ] {
        assert_eq!(operation.class(), OperationClass::Safe, "{operation:?}");
    }
    for operation in [
        Operation::HttpRequest(HttpMethod::Post),
        Operation::HttpRequest(HttpMethod::Put),
        Operation::HttpRequest(HttpMethod::Patch),
        Operation::HttpRequest(HttpMethod::Delete),
        Operation::GraphqlMutation,
        Operation::S3PutObject,
        Operation::S3DeleteObject,
        Operation::SmtpSend,
        Operation::SlackPostMessage,
    ] {
        assert_eq!(operation.class(), OperationClass::Effect, "{operation:?}");
    }
}

#[test]
fn effects_retry_only_with_idempotency_or_the_s3_built_in_mechanism() {
    let effect = Operation::HttpRequest(HttpMethod::Post);
    assert!(!effect.automatic_retry_allowed(None));
    assert!(
        effect.automatic_retry_allowed(Some(IdempotencyMechanism::Header(
            "Idempotency-Key".to_owned()
        )))
    );
    assert!(
        Operation::S3PutObject
            .automatic_retry_allowed(Some(IdempotencyMechanism::BuiltInReconciliation))
    );
    assert!(
        !Operation::SmtpSend
            .automatic_retry_allowed(Some(IdempotencyMechanism::BuiltInReconciliation))
    );
    assert!(Operation::HttpRequest(HttpMethod::Get).automatic_retry_allowed(None));
}

#[test]
fn declared_reconciliation_handles_unknown_outcomes_without_authorizing_blind_retry() {
    for effect in [
        Operation::HttpRequest(HttpMethod::Post),
        Operation::GraphqlMutation,
        Operation::S3DeleteObject,
    ] {
        assert!(
            !effect.automatic_retry_allowed(Some(IdempotencyMechanism::DeclaredReconciliation)),
            "{effect:?}"
        );
    }
}

#[test]
fn effect_key_source_is_platform_key_or_a_bounded_template() {
    assert_eq!(EffectKeySource::platform().template(), None);
    assert_eq!(
        EffectKeySource::from_template("invoice/{input.id}")
            .unwrap()
            .template(),
        Some("invoice/{input.id}")
    );
    assert!(EffectKeySource::from_template("").is_err());
    assert!(EffectKeySource::from_template(&"x".repeat(1025)).is_err());
    assert!(EffectKeySource::from_template("key\0suffix").is_err());
}

#[test]
fn failure_vocabulary_has_closed_codes_and_contextual_retryability() {
    assert_eq!(
        OperationFailure::SecretInOutput.as_str(),
        "SECRET_IN_OUTPUT"
    );
    assert_eq!(
        OperationFailure::ProviderUnavailable.disposition(OperationClass::Safe, false),
        FailureDisposition::Retry
    );
    assert_eq!(
        OperationFailure::ProviderUnavailable.disposition(OperationClass::Effect, false),
        FailureDisposition::ManualReview
    );
    assert_eq!(
        OperationFailure::ProviderUnavailable.disposition(OperationClass::Effect, true),
        FailureDisposition::Retry
    );
    assert_eq!(
        OperationFailure::OutcomeUnknown.disposition(OperationClass::Safe, true),
        FailureDisposition::ManualReview
    );
    assert_eq!(
        OperationFailure::Authentication.disposition(OperationClass::Safe, true),
        FailureDisposition::Fail
    );
    assert_eq!(
        OperationFailure::CapabilityUnavailable.disposition(OperationClass::Effect, false),
        FailureDisposition::Retry
    );
}

#[test]
fn variable_names_types_levels_and_status_are_closed() {
    for name in ["a", "region", "region_2", "aB9"] {
        assert_eq!(VariableName::parse(name).unwrap().as_str(), name);
    }
    for name in ["", "A", "2region", "region-name", "region.name"] {
        assert_eq!(VariableName::parse(name), Err(VariableError::InvalidName));
    }
    assert_eq!(
        VariableName::parse(&"a".repeat(64)),
        Err(VariableError::InvalidName)
    );
    assert_eq!(VariableType::parse("decimal"), Ok(VariableType::Decimal));
    assert_eq!(
        VariableType::parse("number"),
        Err(VariableError::UnknownType)
    );
    assert_eq!(VariableLevel::parse("public"), Ok(VariableLevel::Public));
    assert_eq!(
        VariableLevel::parse("internal"),
        Ok(VariableLevel::Internal)
    );
    assert_eq!(
        VariableLevel::parse("pii"),
        Err(VariableError::InvalidLevel)
    );
    assert_eq!(
        VariableLevel::parse("secret"),
        Err(VariableError::InvalidLevel)
    );
    assert_eq!(
        VariableStatus::Active.transition_to(VariableStatus::Deleted),
        Ok(())
    );
    assert_eq!(
        VariableStatus::Deleted.transition_to(VariableStatus::Active),
        Err(VariableError::DeletedVariableIsTerminal)
    );
}

#[test]
fn variable_values_enforce_type_and_byte_bounds() {
    assert_eq!(
        VariableValue::string("hello").unwrap().value_type(),
        VariableType::String
    );
    assert_eq!(
        VariableValue::integer("-9223372036854775809")
            .unwrap()
            .value_type(),
        VariableType::Integer
    );
    assert!(VariableValue::integer("01").is_err());
    assert!(VariableValue::integer("1.0").is_err());
    assert!(VariableValue::decimal("-12.50").is_ok());
    assert!(VariableValue::decimal("1e3").is_err());
    assert!(VariableValue::string(&"x".repeat(MAX_VARIABLE_VALUE_BYTES)).is_ok());
    assert_eq!(
        VariableValue::string(&"x".repeat(MAX_VARIABLE_VALUE_BYTES + 1)),
        Err(VariableError::ValueTooLarge)
    );

    let mut object = BTreeMap::new();
    object.insert("enabled".to_owned(), JsonValue::Boolean(true));
    object.insert("region".to_owned(), JsonValue::String("eu-1".to_owned()));
    let json = VariableValue::json(JsonValue::Object(object)).unwrap();
    assert_eq!(json.value_type(), VariableType::Json);
    assert!(json.encoded_len() <= MAX_VARIABLE_VALUE_BYTES);
}

#[test]
fn variable_references_are_static_and_bounded() {
    assert_eq!(
        VariableReference::parse("vars.region")
            .unwrap()
            .name()
            .as_str(),
        "region"
    );
    for reference in [
        "region",
        "vars[region]",
        "vars['region']",
        "vars.region.name",
        "vars.",
    ] {
        assert_eq!(
            VariableReference::parse(reference),
            Err(VariableError::DynamicReference)
        );
    }
    let references = (0..MAX_VARIABLE_REFERENCES)
        .map(|index| VariableName::parse(&format!("v{index}")).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(VariableReference::validate_count(&references), Ok(()));
    let mut over = references;
    over.push(VariableName::parse("overflow").unwrap());
    assert_eq!(
        VariableReference::validate_count(&over),
        Err(VariableError::ReferenceLimit)
    );
}

proptest! {
    #[test]
    fn accepted_variable_names_obey_the_contract(name in "[a-z][a-zA-Z0-9_]{0,62}") {
        let parsed = VariableName::parse(&name).expect("generated contract name");
        prop_assert_eq!(parsed.as_str(), name);
    }

    #[test]
    fn arbitrary_resource_limit_values_never_escape_hard_ceilings(
        concurrency in any::<u16>(),
        deadline_ms in any::<u32>(),
        connect_deadline_ms in any::<u32>(),
    ) {
        if let Ok(limits) = ResourceLimits::new(concurrency, deadline_ms, connect_deadline_ms) {
            prop_assert!((1..=32).contains(&limits.concurrency()));
            prop_assert!((1..=120_000).contains(&limits.deadline_ms()));
            prop_assert!((1..=10_000).contains(&limits.connect_deadline_ms()));
        }
    }
}
