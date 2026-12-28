//! The immutable, platform-provided resource type catalog.

use super::{ResourceError, operations::OperationName};

/// The five platform resource types shipped by feature 021.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceTypeKey {
    HttpApi,
    Graphql,
    S3Bucket,
    Smtp,
    SlackBot,
}

pub const PLATFORM_RESOURCE_TYPES: [ResourceTypeKey; 5] = [
    ResourceTypeKey::HttpApi,
    ResourceTypeKey::Graphql,
    ResourceTypeKey::S3Bucket,
    ResourceTypeKey::Smtp,
    ResourceTypeKey::SlackBot,
];

impl ResourceTypeKey {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HttpApi => "http_api",
            Self::Graphql => "graphql",
            Self::S3Bucket => "s3_bucket",
            Self::Smtp => "smtp",
            Self::SlackBot => "slack_bot",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        PLATFORM_RESOURCE_TYPES
            .into_iter()
            .find(|key| key.as_str() == value)
    }
}

/// Shape of the authority bound to a resource slot. Values never live in this model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotShape {
    Token,
    UsernamePassword,
    AccessKeyPair,
    ApiKey,
    /// A design-047 credential reference; resolution returns only its current access token.
    OauthCredential,
}

impl SlotShape {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Token => "token",
            Self::UsernamePassword => "username_password",
            Self::AccessKeyPair => "access_key_pair",
            Self::ApiKey => "api_key",
            Self::OauthCredential => "oauth_credential",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotDefinition {
    name: &'static str,
    shape: SlotShape,
}

impl SlotDefinition {
    const fn new(name: &'static str, shape: SlotShape) -> Self {
        Self { name, shape }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    #[must_use]
    pub const fn shape(self) -> SlotShape {
        self.shape
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthScheme {
    None,
    Bearer,
    Basic,
    ApiKeyHeader,
    Oauth,
    AccessKey,
    SmtpCredentials,
    SlackBotToken,
}

/// Provider-independent shape of one closed settings field. JSON-Schema rendering and parsing stay
/// in `infra-schema`; the domain catalog remains the authority for which fields exist and which
/// ones retarget slot credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingKind {
    Url,
    Host,
    Text,
    Integer,
    StringList,
    Object,
    Limits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SettingDefinition {
    name: &'static str,
    kind: SettingKind,
    max_bytes: usize,
    host_bearing: bool,
}

impl SettingDefinition {
    const fn new(
        name: &'static str,
        kind: SettingKind,
        max_bytes: usize,
        host_bearing: bool,
    ) -> Self {
        Self {
            name,
            kind,
            max_bytes,
            host_bearing,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    #[must_use]
    pub const fn kind(self) -> SettingKind {
        self.kind
    }

    #[must_use]
    pub const fn max_bytes(self) -> usize {
        self.max_bytes
    }

    #[must_use]
    pub const fn is_host_bearing(self) -> bool {
        self.host_bearing
    }
}

impl AuthScheme {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Bearer => "bearer",
            Self::Basic => "basic",
            Self::ApiKeyHeader => "api_key_header",
            Self::Oauth => "oauth",
            Self::AccessKey => "access_key",
            Self::SmtpCredentials => "smtp_credentials",
            Self::SlackBotToken => "slack_bot_token",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceTypeDefinition {
    key: ResourceTypeKey,
    version: u32,
    settings: &'static [SettingDefinition],
    slots: &'static [SlotDefinition],
    auth_schemes: &'static [AuthScheme],
    operations: &'static [OperationName],
    probe: &'static str,
}

impl ResourceTypeDefinition {
    #[must_use]
    pub const fn key(self) -> ResourceTypeKey {
        self.key
    }

    #[must_use]
    pub const fn version(self) -> u32 {
        self.version
    }

    #[must_use]
    pub const fn slots(self) -> &'static [SlotDefinition] {
        self.slots
    }

    #[must_use]
    pub const fn settings(self) -> &'static [SettingDefinition] {
        self.settings
    }

    #[must_use]
    pub const fn auth_schemes(self) -> &'static [AuthScheme] {
        self.auth_schemes
    }

    #[must_use]
    pub const fn operations(self) -> &'static [OperationName] {
        self.operations
    }

    #[must_use]
    pub const fn probe(self) -> &'static str {
        self.probe
    }

    #[must_use]
    pub const fn executor_role(self) -> &'static str {
        "integration-runner"
    }
}

const HTTP_SLOTS: &[SlotDefinition] = &[
    SlotDefinition::new("token", SlotShape::Token),
    SlotDefinition::new("credentials", SlotShape::UsernamePassword),
    SlotDefinition::new("apiKey", SlotShape::ApiKey),
    SlotDefinition::new("credential", SlotShape::OauthCredential),
];
const HTTP_SETTINGS: &[SettingDefinition] = &[
    SettingDefinition::new("baseUrl", SettingKind::Url, 2048, true),
    SettingDefinition::new("auth", SettingKind::Object, 4096, false),
    SettingDefinition::new("defaultHeaders", SettingKind::Object, 16 * 1024, false),
    SettingDefinition::new("tls", SettingKind::Object, 64 * 1024, false),
    SettingDefinition::new("probe", SettingKind::Object, 4096, false),
    SettingDefinition::new("limits", SettingKind::Limits, 1024, false),
];
const GRAPHQL_SETTINGS: &[SettingDefinition] = &[
    SettingDefinition::new("baseUrl", SettingKind::Url, 2048, true),
    SettingDefinition::new("endpointPath", SettingKind::Text, 2048, false),
    SettingDefinition::new("auth", SettingKind::Object, 4096, false),
    SettingDefinition::new("defaultHeaders", SettingKind::Object, 16 * 1024, false),
    SettingDefinition::new("tls", SettingKind::Object, 64 * 1024, false),
    SettingDefinition::new("limits", SettingKind::Limits, 1024, false),
];
const HTTP_AUTH: &[AuthScheme] = &[
    AuthScheme::None,
    AuthScheme::Bearer,
    AuthScheme::Basic,
    AuthScheme::ApiKeyHeader,
    AuthScheme::Oauth,
];
const HTTP_OPERATIONS: &[OperationName] = &[OperationName::HttpRequest];
const GRAPHQL_OPERATIONS: &[OperationName] = &[OperationName::GraphqlExecute];
const S3_SLOTS: &[SlotDefinition] = &[SlotDefinition::new("accessKey", SlotShape::AccessKeyPair)];
const S3_AUTH: &[AuthScheme] = &[AuthScheme::AccessKey];
const S3_SETTINGS: &[SettingDefinition] = &[
    SettingDefinition::new("endpoint", SettingKind::Url, 2048, true),
    SettingDefinition::new("region", SettingKind::Text, 128, false),
    SettingDefinition::new("bucket", SettingKind::Host, 255, true),
    SettingDefinition::new("addressing", SettingKind::Text, 32, false),
    SettingDefinition::new("keyPrefix", SettingKind::Text, 1024, false),
    SettingDefinition::new("limits", SettingKind::Limits, 1024, false),
];
const S3_OPERATIONS: &[OperationName] = &[
    OperationName::S3GetObject,
    OperationName::S3PutObject,
    OperationName::S3HeadObject,
    OperationName::S3ListObjects,
    OperationName::S3DeleteObject,
];
const SMTP_SLOTS: &[SlotDefinition] = &[SlotDefinition::new(
    "credentials",
    SlotShape::UsernamePassword,
)];
const SMTP_AUTH: &[AuthScheme] = &[AuthScheme::None, AuthScheme::SmtpCredentials];
const SMTP_SETTINGS: &[SettingDefinition] = &[
    SettingDefinition::new("host", SettingKind::Host, 253, true),
    SettingDefinition::new("port", SettingKind::Integer, 5, false),
    SettingDefinition::new("tls", SettingKind::Object, 1024, false),
    SettingDefinition::new("auth", SettingKind::Text, 32, false),
    SettingDefinition::new("allowedFrom", SettingKind::StringList, 16 * 512, false),
    SettingDefinition::new("messageIdDomain", SettingKind::Host, 253, false),
    SettingDefinition::new("limits", SettingKind::Limits, 1024, false),
];
const SMTP_OPERATIONS: &[OperationName] = &[OperationName::SmtpSend];
const SLACK_SLOTS: &[SlotDefinition] = &[SlotDefinition::new("botToken", SlotShape::Token)];
const SLACK_AUTH: &[AuthScheme] = &[AuthScheme::SlackBotToken];
const SLACK_SETTINGS: &[SettingDefinition] = &[
    SettingDefinition::new("apiBaseUrl", SettingKind::Url, 2048, true),
    SettingDefinition::new("limits", SettingKind::Limits, 1024, false),
];
const SLACK_OPERATIONS: &[OperationName] = &[OperationName::SlackPostMessage];

const DEFINITIONS: [ResourceTypeDefinition; 5] = [
    ResourceTypeDefinition {
        key: ResourceTypeKey::HttpApi,
        version: 1,
        settings: HTTP_SETTINGS,
        slots: HTTP_SLOTS,
        auth_schemes: HTTP_AUTH,
        operations: HTTP_OPERATIONS,
        probe: "HEAD / and expect a status below 500",
    },
    ResourceTypeDefinition {
        key: ResourceTypeKey::Graphql,
        version: 1,
        settings: GRAPHQL_SETTINGS,
        slots: HTTP_SLOTS,
        auth_schemes: HTTP_AUTH,
        operations: GRAPHQL_OPERATIONS,
        probe: "query { __typename }",
    },
    ResourceTypeDefinition {
        key: ResourceTypeKey::S3Bucket,
        version: 1,
        settings: S3_SETTINGS,
        slots: S3_SLOTS,
        auth_schemes: S3_AUTH,
        operations: S3_OPERATIONS,
        probe: "HeadBucket",
    },
    ResourceTypeDefinition {
        key: ResourceTypeKey::Smtp,
        version: 1,
        settings: SMTP_SETTINGS,
        slots: SMTP_SLOTS,
        auth_schemes: SMTP_AUTH,
        operations: SMTP_OPERATIONS,
        probe: "connect, EHLO, TLS, AUTH and QUIT",
    },
    ResourceTypeDefinition {
        key: ResourceTypeKey::SlackBot,
        version: 1,
        settings: SLACK_SETTINGS,
        slots: SLACK_SLOTS,
        auth_schemes: SLACK_AUTH,
        operations: SLACK_OPERATIONS,
        probe: "auth.test",
    },
];

/// Read-only access to the platform catalog and its credential-in-settings rules.
pub struct ResourceCatalog;

impl ResourceCatalog {
    #[must_use]
    pub fn version(key: ResourceTypeKey, version: u32) -> Option<ResourceTypeDefinition> {
        DEFINITIONS
            .iter()
            .copied()
            .find(|candidate| candidate.key == key && candidate.version == version)
    }

    /// Refuses URL user information before a settings document can be accepted.
    ///
    /// URL syntax and destination policy remain adapter concerns. This check is deliberately
    /// narrow: it only establishes that credentials are absent from a URL-shaped setting.
    ///
    /// # Errors
    /// Returns [`ResourceError::CredentialInSettings`] when the authority contains `@`.
    pub fn validate_url_setting(value: &str) -> Result<(), ResourceError> {
        let Some((_, after_scheme)) = value.split_once("://") else {
            return Ok(());
        };
        let authority_end = after_scheme
            .find(['/', '?', '#'])
            .unwrap_or(after_scheme.len());
        if after_scheme[..authority_end].contains('@') {
            Err(ResourceError::CredentialInSettings)
        } else {
            Ok(())
        }
    }

    /// Refuses settings fields that could carry an authentication credential.
    ///
    /// # Errors
    /// Returns [`ResourceError::CredentialInSettings`] for the three auth-like header names.
    pub fn validate_settings_header(name: &str) -> Result<(), ResourceError> {
        if ["authorization", "cookie", "proxy-authorization"]
            .iter()
            .any(|reserved| name.eq_ignore_ascii_case(reserved))
        {
            Err(ResourceError::CredentialInSettings)
        } else {
            Ok(())
        }
    }
}
