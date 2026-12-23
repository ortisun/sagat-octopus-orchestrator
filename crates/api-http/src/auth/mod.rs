//! OIDC/JWT authentication.

mod config;
mod jwks;
mod verifier;
mod webhooks;
pub use webhooks::{WebhookOidcConfig, WebhookOidcVerifiers};

pub use config::{AuthConfig, MAX_TENANT_ISSUERS, TenantIssuer};
pub use jwks::{
    BoxFuture, HttpJwksFetcher, JwksCache, JwksError, JwksFetcher, VerificationKey,
    install_crypto_provider,
};
pub use verifier::{AuthError, InvalidReason, TokenVerifier, VerifiedClaims};
