//! Closed failure vocabulary for managed integration operations.

use super::operations::OperationClass;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum OperationFailure {
    #[error("integration configuration is inconsistent")]
    Configuration,
    #[error("the resource destination was denied")]
    ResourceDestinationDenied,
    #[error("the provider connection failed")]
    Connection,
    #[error("TLS verification failed")]
    Tls,
    #[error("provider authentication failed")]
    Authentication,
    #[error("the provider forbade the operation")]
    ProviderForbidden,
    #[error("the provider rejected the operation")]
    ProviderRejected,
    #[error("the provider rate limited the operation")]
    ProviderRateLimited,
    #[error("the provider was unavailable")]
    ProviderUnavailable,
    #[error("the operation timed out")]
    Timeout,
    #[error("the operation was cancelled")]
    Cancelled,
    #[error("the result exceeded its bound")]
    ResultLimit,
    #[error("the GraphQL operation kind did not match")]
    OperationMismatch,
    #[error("the GraphQL response contained terminal errors")]
    GraphqlErrors,
    #[error("a resolved credential appeared in output")]
    SecretInOutput,
    #[error("the resource capability is temporarily unavailable")]
    CapabilityUnavailable,
    #[error("the resource needs reauthorization")]
    ResourceReauthorizationRequired,
    #[error("the OAuth credential lacks a required scope")]
    OauthScopeInsufficient,
    #[error("the attempt exhausted its resource delivery budget")]
    ResourceAskLimit,
    #[error("the resource or its authority is unavailable")]
    ResourceUnavailable,
    #[error("the external effect may have happened")]
    OutcomeUnknown,
    #[error("an expression reached an encoded field")]
    EncodingReadByExpression,
    #[error("the integration runner failed before dispatch")]
    WorkerError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureDisposition {
    Retry,
    Fail,
    ManualReview,
}

impl OperationFailure {
    pub const ALL: [Self; 23] = [
        Self::Configuration,
        Self::ResourceDestinationDenied,
        Self::Connection,
        Self::Tls,
        Self::Authentication,
        Self::ProviderForbidden,
        Self::ProviderRejected,
        Self::ProviderRateLimited,
        Self::ProviderUnavailable,
        Self::Timeout,
        Self::Cancelled,
        Self::ResultLimit,
        Self::OperationMismatch,
        Self::GraphqlErrors,
        Self::SecretInOutput,
        Self::CapabilityUnavailable,
        Self::ResourceReauthorizationRequired,
        Self::OauthScopeInsufficient,
        Self::ResourceAskLimit,
        Self::ResourceUnavailable,
        Self::OutcomeUnknown,
        Self::EncodingReadByExpression,
        Self::WorkerError,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Configuration => "CONFIGURATION",
            Self::ResourceDestinationDenied => "RESOURCE_DESTINATION_DENIED",
            Self::Connection => "CONNECTION",
            Self::Tls => "TLS",
            Self::Authentication => "AUTHENTICATION",
            Self::ProviderForbidden => "PROVIDER_FORBIDDEN",
            Self::ProviderRejected => "PROVIDER_REJECTED",
            Self::ProviderRateLimited => "PROVIDER_RATE_LIMITED",
            Self::ProviderUnavailable => "PROVIDER_UNAVAILABLE",
            Self::Timeout => "TIMEOUT",
            Self::Cancelled => "CANCELLED",
            Self::ResultLimit => "RESULT_LIMIT",
            Self::OperationMismatch => "OPERATION_MISMATCH",
            Self::GraphqlErrors => "GRAPHQL_ERRORS",
            Self::SecretInOutput => "SECRET_IN_OUTPUT",
            Self::CapabilityUnavailable => "CAPABILITY_UNAVAILABLE",
            Self::ResourceReauthorizationRequired => "RESOURCE_REAUTHORIZATION_REQUIRED",
            Self::OauthScopeInsufficient => "OAUTH_SCOPE_INSUFFICIENT",
            Self::ResourceAskLimit => "RESOURCE_ASK_LIMIT",
            Self::ResourceUnavailable => "RESOURCE_UNAVAILABLE",
            Self::OutcomeUnknown => "OUTCOME_UNKNOWN",
            Self::EncodingReadByExpression => "ENCODING_READ_BY_EXPRESSION",
            Self::WorkerError => "WORKER_ERROR",
        }
    }

    /// Applies the contract's retryability to the concrete operation. `effect_retriable` means the
    /// effect declared idempotency or reconciliation; it is not an exactly-once assertion.
    #[must_use]
    pub const fn disposition(
        self,
        class: OperationClass,
        effect_retriable: bool,
    ) -> FailureDisposition {
        match self {
            Self::OutcomeUnknown => FailureDisposition::ManualReview,
            Self::ProviderUnavailable | Self::Timeout => match class {
                OperationClass::Safe => FailureDisposition::Retry,
                OperationClass::Effect if effect_retriable => FailureDisposition::Retry,
                OperationClass::Effect => FailureDisposition::ManualReview,
            },
            Self::Connection | Self::WorkerError => match class {
                OperationClass::Safe => FailureDisposition::Retry,
                OperationClass::Effect => FailureDisposition::Fail,
            },
            Self::ProviderRateLimited
            | Self::CapabilityUnavailable
            | Self::ResourceReauthorizationRequired
            | Self::ResourceAskLimit => FailureDisposition::Retry,
            Self::Configuration
            | Self::ResourceDestinationDenied
            | Self::Tls
            | Self::Authentication
            | Self::ProviderForbidden
            | Self::ProviderRejected
            | Self::Cancelled
            | Self::ResultLimit
            | Self::OperationMismatch
            | Self::GraphqlErrors
            | Self::SecretInOutput
            | Self::OauthScopeInsufficient
            | Self::ResourceUnavailable
            | Self::EncodingReadByExpression => FailureDisposition::Fail,
        }
    }
}
