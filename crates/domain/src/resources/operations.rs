//! Provider-independent managed-operation semantics.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationName {
    HttpRequest,
    GraphqlExecute,
    S3GetObject,
    S3PutObject,
    S3HeadObject,
    S3ListObjects,
    S3DeleteObject,
    SmtpSend,
    SlackPostMessage,
}

impl OperationName {
    pub const ALL: [Self; 9] = [
        Self::HttpRequest,
        Self::GraphqlExecute,
        Self::S3GetObject,
        Self::S3PutObject,
        Self::S3HeadObject,
        Self::S3ListObjects,
        Self::S3DeleteObject,
        Self::SmtpSend,
        Self::SlackPostMessage,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HttpRequest => "http.request",
            Self::GraphqlExecute => "graphql.execute",
            Self::S3GetObject => "s3.getObject",
            Self::S3PutObject => "s3.putObject",
            Self::S3HeadObject => "s3.headObject",
            Self::S3ListObjects => "s3.listObjects",
            Self::S3DeleteObject => "s3.deleteObject",
            Self::SmtpSend => "smtp.send",
            Self::SlackPostMessage => "slack.postMessage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HttpMethod {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationClass {
    Safe,
    Effect,
}

/// An operation after the authored discriminator that determines safe/effect semantics is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    HttpRequest(HttpMethod),
    GraphqlQuery,
    GraphqlMutation,
    S3GetObject,
    S3PutObject,
    S3HeadObject,
    S3ListObjects,
    S3DeleteObject,
    SmtpSend,
    SlackPostMessage,
}

impl Operation {
    #[must_use]
    pub const fn name(self) -> OperationName {
        match self {
            Self::HttpRequest(_) => OperationName::HttpRequest,
            Self::GraphqlQuery | Self::GraphqlMutation => OperationName::GraphqlExecute,
            Self::S3GetObject => OperationName::S3GetObject,
            Self::S3PutObject => OperationName::S3PutObject,
            Self::S3HeadObject => OperationName::S3HeadObject,
            Self::S3ListObjects => OperationName::S3ListObjects,
            Self::S3DeleteObject => OperationName::S3DeleteObject,
            Self::SmtpSend => OperationName::SmtpSend,
            Self::SlackPostMessage => OperationName::SlackPostMessage,
        }
    }

    /// The class is derived from the closed operation contract, never supplied independently.
    #[must_use]
    pub const fn class(self) -> OperationClass {
        match self {
            Self::HttpRequest(HttpMethod::Get | HttpMethod::Head)
            | Self::GraphqlQuery
            | Self::S3GetObject
            | Self::S3HeadObject
            | Self::S3ListObjects => OperationClass::Safe,
            Self::HttpRequest(
                HttpMethod::Post | HttpMethod::Put | HttpMethod::Patch | HttpMethod::Delete,
            )
            | Self::GraphqlMutation
            | Self::S3PutObject
            | Self::S3DeleteObject
            | Self::SmtpSend
            | Self::SlackPostMessage => OperationClass::Effect,
        }
    }

    /// Effects get one automatic attempt unless the author declares an idempotency header or S3
    /// owns checksum reconciliation. A declared reconciliation handles an unknown outcome after
    /// the attempt; it never makes blind retry safe. This says nothing about provider-side
    /// exactly-once behavior.
    #[must_use]
    pub fn automatic_retry_allowed(self, mechanism: Option<IdempotencyMechanism>) -> bool {
        match (self.class(), mechanism) {
            (OperationClass::Safe, _) => true,
            (OperationClass::Effect, Some(IdempotencyMechanism::Header(_))) => true,
            (OperationClass::Effect, Some(IdempotencyMechanism::BuiltInReconciliation)) => {
                matches!(self, Self::S3PutObject)
            }
            (OperationClass::Effect, Some(IdempotencyMechanism::DeclaredReconciliation) | None) => {
                false
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyMechanism {
    Header(String),
    DeclaredReconciliation,
    BuiltInReconciliation,
}

/// Source of the stable effect key. The platform source is the existing step idempotency key.
#[derive(Clone, PartialEq, Eq)]
enum EffectKeySourceKind {
    Platform,
    Template(String),
}

/// A validated source for the stable effect key. The private representation prevents an authored
/// template from bypassing its bound.
#[derive(Clone, PartialEq, Eq)]
pub struct EffectKeySource(EffectKeySourceKind);

impl EffectKeySource {
    pub const MAX_TEMPLATE_BYTES: usize = 1024;

    #[must_use]
    pub const fn platform() -> Self {
        Self(EffectKeySourceKind::Platform)
    }

    /// Builds an authored effect-key template without evaluating it.
    ///
    /// # Errors
    /// Refuses empty, over-bound or NUL-containing templates.
    pub fn from_template(value: &str) -> Result<Self, EffectKeyError> {
        if value.is_empty() || value.len() > Self::MAX_TEMPLATE_BYTES || value.contains('\0') {
            Err(EffectKeyError::InvalidTemplate)
        } else {
            Ok(Self(EffectKeySourceKind::Template(value.to_owned())))
        }
    }

    #[must_use]
    pub fn template(&self) -> Option<&str> {
        match &self.0 {
            EffectKeySourceKind::Platform => None,
            EffectKeySourceKind::Template(value) => Some(value),
        }
    }
}

impl fmt::Debug for EffectKeySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            EffectKeySourceKind::Platform => f.write_str("Platform"),
            EffectKeySourceKind::Template(_) => f.write_str("Template([effect key template])"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EffectKeyError {
    #[error("effect key template must be 1 to 1024 bytes and contain no NUL")]
    InvalidTemplate,
}
