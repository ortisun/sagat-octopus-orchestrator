//! Bearer-token verification (FR-001-007, NFR-001-SEC).
//!
//! Fails closed: anything that is not positively valid is rejected, and when the signing keys
//! cannot be obtained the result is "unavailable", never "accepted".

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, Validation, decode, decode_header};
use serde::Deserialize;
use tokio::sync::Semaphore;

use super::config::AuthConfig;
use super::jwks::{HttpJwksFetcher, JwksCache, JwksError, JwksFetcher, waiting_for_tenant_issuers};
use crate::limits::RateLimiter;

/// Tokens larger than this are rejected before any parsing.
const MAX_TOKEN_BYTES: usize = 8 * 1024;
const MAX_KID_BYTES: usize = 128;
const MAX_TENANT_BYTES: usize = 63;
const MAX_SUBJECT_BYTES: usize = 255;

/// Why a syntactically valid token was refused. Logged, never returned to the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidReason {
    Algorithm,
    /// The token `typ` is not the required one (see `AuthConfig::required_token_type`).
    TokenType,
    /// A `crit` header names extensions this verifier does not implement (RFC 7515 §4.1.11).
    CriticalHeader,
    MissingKeyId,
    UnknownKey,
    Signature,
    Issuer,
    Audience,
    MissingClaim,
    NotYetValid,
    Lifetime,
    TenantClaim,
    /// A claim that changes what the token means and that this API does not honour (`act`, `cnf`).
    UnsupportedClaim,
}

impl InvalidReason {
    /// Stable, low-cardinality name for metrics and logs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Algorithm => "algorithm",
            Self::TokenType => "token_type",
            Self::CriticalHeader => "critical_header",
            Self::MissingKeyId => "missing_key_id",
            Self::UnknownKey => "unknown_key",
            Self::Signature => "signature",
            Self::Issuer => "issuer",
            Self::Audience => "audience",
            Self::MissingClaim => "missing_claim",
            Self::NotYetValid => "not_yet_valid",
            Self::Lifetime => "lifetime",
            Self::TenantClaim => "tenant_claim",
            Self::UnsupportedClaim => "unsupported_claim",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    #[error("token is malformed")]
    Malformed,
    #[error("token has expired")]
    Expired,
    #[error("token is not valid ({0:?})")]
    Invalid(InvalidReason),
    /// The verification keys could not be obtained; the request is refused but may be retried.
    #[error("signing keys are unavailable")]
    Unavailable,
}

/// What the rest of the system may trust after a token verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedClaims {
    pub subject: String,
    /// Raw value of the tenant claim; resolved against the database by the application layer.
    pub tenant: String,
    /// When the token expires, in seconds since the Unix epoch. A connection that outlives one
    /// request (a stream) must not outlive the token that opened it.
    pub expires_at: u64,
    /// The issuer that signed the token, when it is one trusted for a single tenant.
    pub tenant_issuer: Option<String>,
}

impl VerifiedClaims {
    /// What the budget per subject is charged to. A subject of a tenant issuer is counted inside its tenant, so that
    /// one tenant's issuer cannot spend the budget of a subject of another tenant by repeating its name.
    #[must_use]
    pub fn budget_key(&self) -> String {
        if self.tenant_issuer.is_some() {
            // A slug never holds this separator, so two tenants can never build the same key.
            format!("{}\u{1f}{}", self.tenant, self.subject)
        } else if self.subject.contains('\u{1f}') {
            // No member has such a subject. It gets a key that no tenant issuer's subject can have.
            format!("\u{1f}{}", self.subject)
        } else {
            self.subject.clone()
        }
    }
}

/// Presence of `sub`/`exp` is enforced explicitly (not by serde) so that a missing claim is
/// reported as such instead of as a malformed token.
#[derive(Deserialize)]
struct Claims {
    sub: Option<String>,
    iat: Option<u64>,
    exp: Option<u64>,
    #[serde(flatten)]
    extra: HashMap<String, serde_json::Value>,
}

/// Only what chooses the verifier of a token. A second `iss` in the payload is an error, never a choice.
#[derive(Deserialize)]
struct UnverifiedIssuer {
    iss: String,
}

/// The verifier of one tenant issuer, and the tenant every token of it belongs to.
struct TenantVerifier {
    verifier: TokenVerifier,
    tenant: String,
    /// What this issuer spends on subjects that are no member. The budget per subject cannot bound them: the issuer
    /// chooses the subjects, and each new one brings a new budget.
    strangers: RateLimiter<()>,
}

/// Verifies the access tokens of the deployment issuer, and of the issuers trusted for one tenant each.
pub struct TokenVerifier {
    /// By exact `iss`. Empty unless the operator configured tenant issuers.
    tenant_issuers: HashMap<String, TenantVerifier>,
    cache: JwksCache,
    base: Validation,
    issuer: String,
    required_typ: Option<String>,
    tenant_claim: String,
    leeway: u64,
    max_lifetime: u64,
}

impl AuthError {
    /// Stable, low-cardinality name for metrics and logs.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::Expired => "expired",
            Self::Invalid(reason) => reason.label(),
            Self::Unavailable => "keys_unavailable",
        }
    }
}

impl TokenVerifier {
    /// The verifier of the deployment issuer alone, whose keys `fetcher` reads. It trusts no tenant issuer, whatever
    /// `config` lists: [`TokenVerifier::from_config`] builds those.
    #[must_use]
    pub fn new(fetcher: Arc<dyn JwksFetcher>, config: &AuthConfig) -> Self {
        Self::with_cache(JwksCache::new(fetcher, config), config)
    }

    fn with_cache(cache: JwksCache, config: &AuthConfig) -> Self {
        let mut base = Validation::new(Algorithm::ES256);
        base.set_issuer(&[&config.issuer]);
        base.set_audience(&[&config.audience]);
        // The library validates these only when present unless they are also *required*.
        base.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        base.validate_nbf = true;
        base.leeway = config.leeway.as_secs();
        Self {
            tenant_issuers: HashMap::new(),
            cache,
            base,
            issuer: config.issuer.clone(),
            // Trimmed because the value usually comes from a mounted file that ends in a newline;
            // normalised so the comparison is between media types, not between spellings.
            required_typ: config
                .required_token_type
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(media_type),
            tenant_claim: config.tenant_claim.clone(),
            leeway: config.leeway.as_secs(),
            max_lifetime: config.max_token_lifetime.as_secs(),
        }
    }

    /// Builds the verifier of the deployment issuer and of every tenant issuer, each with its own key cache. `slots` is
    /// how many requests the process serves at once: tenant issuers that hang may hold a quarter of them.
    ///
    /// # Errors
    /// [`JwksError::Unavailable`] when a key URL is not allowed or an HTTP client cannot be built.
    pub fn from_config(config: &AuthConfig, slots: usize) -> Result<Self, JwksError> {
        let mut verifier = Self::new(Arc::new(HttpJwksFetcher::new(config)?), config);
        let waiting = Arc::new(Semaphore::new(waiting_for_tenant_issuers(slots)));
        for item in &config.tenant_issuers {
            let own = config.for_tenant_issuer(item);
            let cache = JwksCache::for_tenant(
                Arc::new(HttpJwksFetcher::new(&own)?),
                &own,
                item.tenant.clone(),
                Arc::clone(&waiting),
            );
            let trusted = TenantVerifier {
                verifier: Self::with_cache(cache, &own),
                tenant: item.tenant.clone(),
                strangers: RateLimiter::from_valid(config.tenant_issuer_strangers),
            };
            verifier.tenant_issuers.insert(item.issuer.clone(), trusted);
        }
        Ok(verifier)
    }

    /// Verifies signature and claims and extracts the caller's identity.
    ///
    /// # Errors
    /// See [`AuthError`]. All variants except [`AuthError::Unavailable`] mean "not authenticated".
    pub async fn verify(&self, token: &str) -> Result<VerifiedClaims, AuthError> {
        self.verify_with(token, true).await
    }

    /// [`Self::verify`]. With `may_wait` off, a token of a tenant issuer whose keys are not cached is refused as
    /// [`AuthError::Unavailable`] at once: for a class of calls with few places, which one tenant's issuer that hangs
    /// would otherwise fill.
    pub(crate) async fn verify_with(
        &self,
        token: &str,
        may_wait: bool,
    ) -> Result<VerifiedClaims, AuthError> {
        let (claims, tenant, tenant_issuer) = match self.tenant_issuer_of(token) {
            Some(trusted) => {
                let claims = trusted.verifier.verify_claims(token, may_wait).await?;
                refuse_unsupported(&claims)?;
                (
                    claims,
                    trusted.tenant.clone(),
                    Some(trusted.verifier.issuer.clone()),
                )
            }
            None => {
                let claims = self.verify_claims(token, may_wait).await?;
                let tenant = self.tenant_of(&claims)?;
                (claims, tenant, None)
            }
        };
        Ok(VerifiedClaims {
            subject: claims
                .sub
                .ok_or(AuthError::Invalid(InvalidReason::MissingClaim))?,
            tenant,
            expires_at: claims
                .exp
                .ok_or(AuthError::Invalid(InvalidReason::MissingClaim))?,
            tenant_issuer,
        })
    }

    /// Whether the database may be asked who the caller is. Always, except for an issuer trusted for one tenant that
    /// named too many subjects that are no member of it.
    ///
    /// # Errors
    /// How long to wait.
    pub(crate) fn may_look_up(&self, claims: &VerifiedClaims) -> Result<(), Duration> {
        self.strangers_of(claims)
            .map_or(Ok(()), |strangers| strangers.peek(&()))
    }

    /// Records that the caller turned out to be no member.
    pub(crate) fn was_a_stranger(&self, claims: &VerifiedClaims) {
        if let Some(strangers) = self.strangers_of(claims) {
            let _ = strangers.check(());
        }
    }

    fn strangers_of(&self, claims: &VerifiedClaims) -> Option<&RateLimiter<()>> {
        let issuer = claims.tenant_issuer.as_ref()?;
        self.tenant_issuers
            .get(issuer)
            .map(|trusted| &trusted.strangers)
    }

    /// Verify an external webhook sender without treating it as a platform member.
    /// Issuer, audience, signature, algorithm and lifetime checks are identical to API tokens.
    ///
    /// # Errors
    /// [`AuthError`] when any required identity claim or signature fails verification.
    pub async fn verify_identity(&self, token: &str) -> Result<String, AuthError> {
        self.verify_claims(token, true)
            .await?
            .sub
            .ok_or(AuthError::Invalid(InvalidReason::MissingClaim))
    }

    async fn verify_claims(&self, token: &str, may_wait: bool) -> Result<Claims, AuthError> {
        if token.len() > MAX_TOKEN_BYTES {
            return Err(AuthError::Malformed);
        }
        let header = decode_header(token).map_err(|_| AuthError::Malformed)?;
        // Algorithm confusion is blocked by three independent layers, kept on purpose: (1) this closed
        // allowlist (no HMAC, no `none`), (2) the key dictating its single algorithm below, and
        // (3) the library validating against that algorithm, never the token header's. Removing
        // all three is caught by `hmac_tokens_signed_with_the_public_key_are_refused`.
        if !matches!(header.alg, Algorithm::RS256 | Algorithm::ES256) {
            return Err(AuthError::Invalid(InvalidReason::Algorithm));
        }
        if let Some(required) = &self.required_typ {
            let ok = header
                .typ
                .as_deref()
                .is_some_and(|t| media_type(t) == *required);
            if !ok {
                return Err(AuthError::Invalid(InvalidReason::TokenType));
            }
        }
        // We implement no JWS extensions, so a token that declares any as critical must be refused.
        if header.crit.is_some() {
            return Err(AuthError::Invalid(InvalidReason::CriticalHeader));
        }
        let kid = header
            .kid
            .as_deref()
            .filter(|k| !k.is_empty() && k.len() <= MAX_KID_BYTES)
            .ok_or(AuthError::Invalid(InvalidReason::MissingKeyId))?;

        let key = self
            .cache
            .key_for(kid, may_wait)
            .await
            .map_err(|error| match error {
                JwksError::UnknownKey => AuthError::Invalid(InvalidReason::UnknownKey),
                JwksError::Unavailable(_) | JwksError::Malformed => AuthError::Unavailable,
            })?;
        // The key dictates the algorithm: an RSA key can never be used to check an ES256 token.
        if key.algorithm != header.alg {
            return Err(AuthError::Invalid(InvalidReason::Algorithm));
        }

        let mut validation = self.base.clone();
        validation.algorithms = vec![key.algorithm];
        let claims = decode::<Claims>(token, &key.decoding_key, &validation)
            .map_err(|e| classify(e.kind()))?
            .claims;

        // `iss` is a string by definition (RFC 7519); the library also accepts an array that contains
        // the issuer, which this API never wants.
        if claims.extra.get("iss").and_then(serde_json::Value::as_str) != Some(self.issuer.as_str())
        {
            return Err(AuthError::Invalid(InvalidReason::Issuer));
        }
        self.check_lifetime(&claims)?;
        if !claims
            .sub
            .as_ref()
            .is_some_and(|subject| !subject.is_empty() && subject.len() <= MAX_SUBJECT_BYTES)
        {
            return Err(AuthError::Invalid(InvalidReason::MissingClaim));
        }
        Ok(claims)
    }

    fn check_lifetime(&self, claims: &Claims) -> Result<(), AuthError> {
        let missing = AuthError::Invalid(InvalidReason::MissingClaim);
        let iat = claims.iat.ok_or(missing)?;
        let exp = claims.exp.ok_or(missing)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if iat > now.saturating_add(self.leeway) {
            return Err(AuthError::Invalid(InvalidReason::NotYetValid));
        }
        let lifetime = exp
            .checked_sub(iat)
            .ok_or(AuthError::Invalid(InvalidReason::Lifetime))?;
        if lifetime > self.max_lifetime {
            return Err(AuthError::Invalid(InvalidReason::Lifetime));
        }
        Ok(())
    }

    /// The tenant issuer a token names, read before anything is verified. It only chooses whose keys check the token:
    /// that verifier then requires the same `iss` in the signed claims.
    fn tenant_issuer_of(&self, token: &str) -> Option<&TenantVerifier> {
        if self.tenant_issuers.is_empty() || token.len() > MAX_TOKEN_BYTES {
            return None;
        }
        let payload = URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
        let named = serde_json::from_slice::<UnverifiedIssuer>(&payload).ok()?;
        self.tenant_issuers.get(&named.iss)
    }

    fn tenant_of(&self, claims: &Claims) -> Result<String, AuthError> {
        claims
            .extra
            .get(&self.tenant_claim)
            .and_then(serde_json::Value::as_str)
            .filter(|t| !t.is_empty() && t.len() <= MAX_TENANT_BYTES)
            .map(str::to_owned)
            .ok_or(AuthError::Invalid(InvalidReason::TenantClaim))
    }
}

/// Refuses a token whose meaning this API would lose. `act` says that someone else acts for the subject, which no audit
/// record here can hold; `cnf` binds the token to a key whose proof this API does not ask for, so that a stolen token
/// would work.
fn refuse_unsupported(claims: &Claims) -> Result<(), AuthError> {
    if ["act", "cnf"]
        .iter()
        .any(|name| claims.extra.contains_key(*name))
    {
        return Err(AuthError::Invalid(InvalidReason::UnsupportedClaim));
    }
    Ok(())
}

/// The JOSE `typ` as a lowercase media type. RFC 7515 4.1.9: a `typ` without a '/' is read as if
/// `application/` were prepended, so `at+jwt` and `application/at+jwt` are the same type (and
/// RFC 9068 expects resource servers to accept both). Media types are case-insensitive.
fn media_type(typ: &str) -> String {
    let lower = typ.to_ascii_lowercase();
    if lower.contains('/') {
        lower
    } else {
        format!("application/{lower}")
    }
}

fn classify(kind: &ErrorKind) -> AuthError {
    match kind {
        ErrorKind::ExpiredSignature => AuthError::Expired,
        ErrorKind::ImmatureSignature => AuthError::Invalid(InvalidReason::NotYetValid),
        ErrorKind::InvalidIssuer => AuthError::Invalid(InvalidReason::Issuer),
        ErrorKind::InvalidAudience => AuthError::Invalid(InvalidReason::Audience),
        ErrorKind::MissingRequiredClaim(_) => AuthError::Invalid(InvalidReason::MissingClaim),
        ErrorKind::InvalidSignature => AuthError::Invalid(InvalidReason::Signature),
        ErrorKind::InvalidAlgorithm
        | ErrorKind::InvalidAlgorithmName
        | ErrorKind::MissingAlgorithm => AuthError::Invalid(InvalidReason::Algorithm),
        _ => AuthError::Malformed,
    }
}
