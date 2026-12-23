//! Authentication settings.

use std::collections::HashSet;
use std::time::Duration;

use sagat_domain::identity::Slug;
use serde::Deserialize;

use crate::limits::RateLimitConfig;

/// The most tenant issuers one deployment may trust. Each one holds a key cache and an HTTP client.
pub const MAX_TENANT_ISSUERS: usize = 64;
const MAX_URL_BYTES: usize = 2048;

/// An issuer the operator trusts for exactly one tenant, beside the deployment issuer (Architecture decision 0158).
///
/// The tenant of its tokens is the one named here. No claim of a token can choose another.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TenantIssuer {
    /// Exact `iss` its tokens carry.
    pub issuer: String,
    /// Where it publishes its signing keys.
    pub jwks_uri: String,
    /// Slug of the only tenant its tokens can name.
    pub tenant: String,
}

/// How tokens are verified. Every field has a safe default except the three identifiers.
#[derive(Debug, Clone)]
pub struct AuthConfig {
    /// Exact `iss` the tokens must carry.
    pub issuer: String,
    /// The `aud` the tokens must contain (this API's identifier at the OIDC provider).
    pub audience: String,
    /// Where the provider publishes its signing keys. Comes from configuration only: the
    /// `jku`/`x5u`/`jwk` token headers are never followed (they would let a token choose its own
    /// verification key).
    pub jwks_uri: String,
    /// Name of the claim holding the caller's tenant slug.
    pub tenant_claim: String,
    /// When set, only tokens whose JOSE `typ` header is this media type are accepted, e.g. `at+jwt`
    /// (RFC 9068), which keeps an ID token from being used as an access token. The comparison is
    /// between media types: case-insensitive, and `at+jwt` equals `application/at+jwt` (RFC 7515
    /// 4.1.9). Surrounding whitespace in the configured value is ignored. Off by default because
    /// providers disagree on the value (gap G14).
    pub required_token_type: Option<String>,
    /// Tolerated clock skew for `exp`, `nbf` and `iat`.
    pub leeway: Duration,
    /// Longest `exp - iat` accepted. Bounds the window in which a revoked token still works, since
    /// revocation lists are not consulted (see research.md, gap G7).
    pub max_token_lifetime: Duration,
    /// How long fetched keys are used before a refresh is attempted. Keys past this age keep
    /// verifying (see `jwks_max_stale`) while a refresh runs in the background, so a key that the
    /// provider has withdrawn stops working after this interval plus one background refresh.
    pub jwks_ttl: Duration,
    /// How long after `jwks_ttl` the last good keys may still be used if the provider is down.
    /// Beyond this the API fails closed (503).
    pub jwks_max_stale: Duration,
    /// Minimum spacing of refresh attempts, counted from the end of the previous attempt, so
    /// tokens with random `kid`s (or a hanging provider) cannot make the API hammer the provider.
    pub jwks_min_refresh_interval: Duration,
    /// Allow a plain-`http` `jwks_uri`. For local development and tests only.
    pub allow_insecure_jwks_http: bool,
    /// Issuers trusted for one tenant each. Empty by default: only `issuer` is trusted.
    pub tenant_issuers: Vec<TenantIssuer>,
    /// How many tokens of one tenant issuer may name a subject that is no member of the tenant. Beyond it, that
    /// issuer's tokens are refused before the database is asked.
    pub tenant_issuer_strangers: RateLimitConfig,
}

impl AuthConfig {
    #[must_use]
    pub fn new(
        issuer: impl Into<String>,
        audience: impl Into<String>,
        jwks_uri: impl Into<String>,
    ) -> Self {
        Self {
            issuer: issuer.into(),
            audience: audience.into(),
            jwks_uri: jwks_uri.into(),
            tenant_claim: "tenant".to_owned(),
            required_token_type: None,
            leeway: Duration::from_secs(30),
            max_token_lifetime: Duration::from_secs(3600),
            jwks_ttl: Duration::from_secs(600),
            jwks_max_stale: Duration::from_secs(900),
            jwks_min_refresh_interval: Duration::from_secs(30),
            allow_insecure_jwks_http: false,
            tenant_issuers: Vec::new(),
            tenant_issuer_strangers: RateLimitConfig::default(),
        }
    }

    /// Checks the tenant issuers against each other and against the deployment issuer.
    ///
    /// # Errors
    /// A static reason, without configuration values.
    pub fn check_tenant_issuers(&self) -> Result<(), &'static str> {
        if self.tenant_issuers.len() > MAX_TENANT_ISSUERS {
            return Err("at most 64 tenant issuers are allowed");
        }
        let mut seen = HashSet::from([self.issuer.as_str()]);
        for item in &self.tenant_issuers {
            if Slug::parse(&item.tenant).is_err() {
                return Err("a tenant issuer must name a tenant by its slug");
            }
            for url in [&item.issuer, &item.jwks_uri] {
                check_url(url, self.allow_insecure_jwks_http)?;
            }
            if !seen.insert(&item.issuer) {
                return Err(
                    "a tenant issuer must differ from the deployment issuer and from every other one",
                );
            }
        }
        Ok(())
    }

    /// The settings that verify the tokens of one tenant issuer. The audience, the clock and the key cache rules are
    /// the deployment's; the token type is always an access token's, so that an ID token is refused.
    pub(super) fn for_tenant_issuer(&self, item: &TenantIssuer) -> Self {
        Self {
            issuer: item.issuer.clone(),
            jwks_uri: item.jwks_uri.clone(),
            required_token_type: Some("at+jwt".to_owned()),
            tenant_issuers: Vec::new(),
            ..self.clone()
        }
    }
}

fn check_url(url: &str, allow_http: bool) -> Result<(), &'static str> {
    const REASON: &str = "a tenant issuer needs HTTPS URLs without credentials, query or fragment";
    if url.len() > MAX_URL_BYTES {
        return Err(REASON);
    }
    let parsed = reqwest::Url::parse(url).map_err(|_| REASON)?;
    let scheme_ok = parsed.scheme() == "https" || (allow_http && parsed.scheme() == "http");
    if !scheme_ok
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(REASON);
    }
    Ok(())
}
