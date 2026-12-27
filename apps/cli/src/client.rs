//! The platform's REST API, as the command line speaks it.
//!
//! One bearer token, one namespace header, a deadline on every call, and no redirect: a token is
//! sent where the person said and nowhere else. A failure carries the platform's own words (the
//! code, the reason, the message, what to do about it); the token is never printed.

use std::time::Duration;

use serde_json::Value;

/// What the platform answered when it refused.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub status: u16,
    pub code: String,
    pub reason: Option<String>,
    pub message: String,
    pub remediation: Option<String>,
    pub details: Value,
    pub trace_id: Option<String>,
}

impl Failure {
    #[must_use]
    pub fn is(&self, reason: &str) -> bool {
        self.reason.as_deref() == Some(reason)
    }

    fn from_body(status: u16, body: &Value) -> Self {
        let text = |key: &str| body.get(key).and_then(Value::as_str).map(str::to_owned);
        Self {
            status,
            code: text("code").unwrap_or_else(|| format!("HTTP_{status}")),
            reason: body
                .pointer("/details/reason")
                .and_then(Value::as_str)
                .map(str::to_owned),
            message: text("message")
                .unwrap_or_else(|| "the platform refused the request".to_owned()),
            remediation: text("remediation"),
            details: body.get("details").cloned().unwrap_or(Value::Null),
            trace_id: text("traceId"),
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({}",
            crate::one_line(&self.message),
            crate::one_line(&self.code)
        )?;
        if let Some(reason) = &self.reason {
            write!(f, ", {}", crate::one_line(reason))?;
        }
        // design 043: where the run input is refused and by which keyword of its schema (a pointer of declared names,
        // never a value)
        if let Some(field) = self.details.get("field").and_then(Value::as_str) {
            write!(f, ", at {}", crate::one_line(field))?;
        }
        if let Some(rule) = self.details.get("rule").and_then(Value::as_str) {
            write!(f, ", rule {}", crate::one_line(rule))?;
        }
        write!(f, ")")?;
        if let Some(todo) = &self.remediation {
            write!(f, ". {}", crate::one_line(todo))?;
        }
        if let Some(trace) = &self.trace_id {
            write!(f, " Trace {}.", crate::one_line(trace))?;
        }
        Ok(())
    }
}

/// Why a call did not give an answer to use.
#[derive(Debug, Clone, PartialEq)]
pub enum CallError {
    /// The platform could not be reached, or did not answer in time.
    Transport(String),
    /// The platform answered with a refusal.
    Refused(Box<Failure>),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(why) => write!(f, "the platform could not be reached ({why})"),
            Self::Refused(failure) => failure.fmt(f),
        }
    }
}

/// The most of an answer this tool reads: a page of drafts of the largest size the platform keeps.
const MAX_ANSWER: usize = 64 * 1024 * 1024;
/// The most a probe, a page of the Studio or the development provider answers with.
const MAX_PUBLIC_ANSWER: usize = 1024 * 1024;

/// The platform, a token and a namespace.
pub struct Client {
    http: reqwest::Client,
    base: String,
    token: String,
    namespace: String,
}

/// An `https` address, or an `http` one to this machine: a bearer token is never sent in the clear
/// across a network. The address is parsed the way the HTTP client will read it, so that what is
/// checked is where the request goes (`http://localhost:80@elsewhere` goes to `elsewhere`), and an
/// address with a user name or a password in it is refused.
pub(crate) fn is_safe_address(base: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(base) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() || url.host().is_none() {
        return false;
    }
    match url.scheme() {
        "https" => true,
        "http" => is_loopback(&url),
        _ => false,
    }
}

fn is_loopback(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// What went wrong between this machine and the platform, in words that say what to look at. Only
/// the kind of failure is told (the chain of causes is read to find it, not printed): a message of
/// the transport can carry an address and a token must never be near one.
#[must_use]
pub fn describe(error: &reqwest::Error) -> String {
    let mut chain = String::new();
    let mut source: Option<&dyn std::error::Error> = Some(error);
    while let Some(cause) = source {
        chain.push_str(&cause.to_string().to_lowercase());
        chain.push(' ');
        source = cause.source();
    }
    let has = |needles: &[&str]| needles.iter().any(|n| chain.contains(n));
    if error.is_timeout() || has(&["timed out", "deadline has elapsed"]) {
        "it took too long".to_owned()
    } else if has(&[
        "dns error",
        "failed to lookup",
        "name or service not known",
        "nodename nor servname",
        "no such host",
        "temporary failure in name resolution",
    ]) {
        "the host name does not resolve (DNS)".to_owned()
    } else if has(&["connection refused"]) {
        "connection refused: nothing listens at that address and port".to_owned()
    } else if has(&["certificate", "tls", "handshake", "unknownissuer"]) {
        "the TLS handshake failed (a certificate that is not trusted, or a name that does not match)"
            .to_owned()
    } else if error.is_connect() {
        "could not connect".to_owned()
    } else {
        "a transport error".to_owned()
    }
}

/// A value as one path segment: everything but unreserved characters percent-encoded.
#[must_use]
pub fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A path with its query string, the values percent-encoded.
#[must_use]
pub fn with_query(path: &str, params: &[(&str, &str)]) -> String {
    let mut out = path.to_owned();
    for (i, (name, value)) in params.iter().enumerate() {
        out.push(if i == 0 { '?' } else { '&' });
        out.push_str(name);
        out.push('=');
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                out.push(char::from(byte));
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

/// The body of an answer, read chunk by chunk and refused past `cap` bytes: a server that never stops
/// sending is a transport failure, not memory.
async fn read_capped(mut response: reqwest::Response, cap: usize) -> Result<Vec<u8>, CallError> {
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| CallError::Transport("the answer was cut short".to_owned()))?
    {
        if bytes.len() + chunk.len() > cap {
            return Err(CallError::Transport(
                "the answer is larger than this tool reads".to_owned(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn install_crypto_provider() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        #[expect(
            deprecated,
            reason = "Keep the ring provider selected for this transport"
        )]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

impl Client {
    /// # Errors
    /// A message when the address is not an http(s) URL or the token cannot travel in a header.
    pub fn new(server: &str, token: &str, namespace: &str) -> Result<Self, String> {
        let base = server.trim_end_matches('/').to_owned();
        if !is_safe_address(&base) {
            return Err(
                "the server is an https URL (plain http only for localhost, 127.0.0.1 or [::1]): \
                 the token must not travel in the clear"
                    .to_owned(),
            );
        }
        if token.is_empty() || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(
                "the token is empty or has characters that cannot travel in a header".to_owned(),
            );
        }
        install_crypto_provider();
        let mut builder = reqwest::Client::builder();
        // A plain-http address is this machine's: a proxy configured in the environment must not
        // be handed a token that was promised never to travel in the clear.
        if base.starts_with("http://") {
            builder = builder.no_proxy();
        }
        let http = builder
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "the HTTP client could not be built".to_owned())?;
        Ok(Self {
            http,
            base,
            token: token.to_owned(),
            namespace: namespace.to_owned(),
        })
    }

    /// Sends a request; any status is an answer.
    async fn send_raw(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        key: Option<&str>,
    ) -> Result<(u16, Vec<u8>), CallError> {
        let method = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|_| CallError::Transport("a method".to_owned()))?;
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(&self.token);
        if let Some(traceparent) = crate::telemetry::current_traceparent() {
            request = request.header("traceparent", traceparent);
        }
        // Some operations are of the tenant and not of a namespace (a request is decided by its id).
        if !self.namespace.is_empty() {
            request = request.header("x-octopus-namespace", &self.namespace);
        }
        if let Some(key) = key {
            request = request.header("idempotency-key", key);
        }
        if let Some(body) = body {
            request = request
                .header("content-type", "application/json")
                .body(serde_json::to_vec(body).map_err(|e| CallError::Transport(e.to_string()))?);
        }
        let response = request
            .send()
            .await
            .map_err(|e| CallError::Transport(describe(&e)))?;
        let status = response.status().as_u16();
        let bytes = read_capped(response, MAX_ANSWER).await?;
        Ok((status, bytes))
    }

    async fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        key: Option<&str>,
    ) -> Result<(u16, Value), CallError> {
        let (status, bytes) = self.send_raw(method, path, body, key).await?;
        Ok((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }

    /// A GET that carries no credentials: the probes (`/health`, `/ready`) and the Studio. Any
    /// status is an answer.
    ///
    /// # Errors
    /// [`CallError::Transport`] when there is no answer.
    pub async fn public(&self, path: &str) -> Result<(u16, Value), CallError> {
        let mut request = self.http.get(format!("{}{path}", self.base));
        if let Some(traceparent) = crate::telemetry::current_traceparent() {
            request = request.header("traceparent", traceparent);
        }
        let response = request
            .send()
            .await
            .map_err(|e| CallError::Transport(describe(&e)))?;
        let status = response.status().as_u16();
        let bytes = read_capped(response, MAX_PUBLIC_ANSWER).await?;
        Ok((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }

    /// A POST that carries no credentials (the development identity provider's `/token`). Any
    /// status is an answer.
    ///
    /// # Errors
    /// [`CallError::Transport`] when there is no answer.
    pub async fn post_public(&self, path: &str, body: &Value) -> Result<(u16, Value), CallError> {
        let mut request = self
            .http
            .post(format!("{}{path}", self.base))
            .header("content-type", "application/json")
            .body(serde_json::to_vec(body).map_err(|e| CallError::Transport(e.to_string()))?);
        if let Some(traceparent) = crate::telemetry::current_traceparent() {
            request = request.header("traceparent", traceparent);
        }
        let response = request
            .send()
            .await
            .map_err(|e| CallError::Transport(describe(&e)))?;
        let status = response.status().as_u16();
        let bytes = read_capped(response, MAX_PUBLIC_ANSWER).await?;
        Ok((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }

    /// The address the platform was given, without a trailing slash (`doctor` shows it).
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Sends a request and gives the body of a success.
    ///
    /// # Errors
    /// [`CallError`] for no answer or a refusal.
    pub async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        key: Option<&str>,
    ) -> Result<(u16, Value), CallError> {
        let (status, value) = self.send(method, path, body, key).await?;
        if (200..300).contains(&status) {
            Ok((status, value))
        } else {
            Err(CallError::Refused(Box::new(Failure::from_body(
                status, &value,
            ))))
        }
    }

    /// Sends a request and preserves the exact JSON spelling of a successful answer. Callers must
    /// deserialize it into bounded typed fields and must never print the raw body.
    ///
    /// # Errors
    /// [`CallError`] for no answer or a refusal.
    pub async fn call_raw(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        key: Option<&str>,
    ) -> Result<(u16, Vec<u8>), CallError> {
        let (status, bytes) = self.send_raw(method, path, body, key).await?;
        if (200..300).contains(&status) {
            Ok((status, bytes))
        } else {
            let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            Err(CallError::Refused(Box::new(Failure::from_body(
                status, &value,
            ))))
        }
    }
}

#[cfg(test)]
mod run_input_tests {
    use super::*;

    /// Design 043 (T043-16): a refused start is shown with its reason, its field and its rule.
    #[test]
    fn a_refused_run_input_is_shown_with_its_field_and_its_rule() {
        let failure = Failure::from_body(
            422,
            &serde_json::json!({
                "code": "VALIDATION_FAILED",
                "message": "the run input does not match the workflow's input schema: RUN_INPUT_INVALID",
                "remediation": "Fix the input at `details.field`.",
                "details": {"reason": "RUN_INPUT_INVALID", "field": "/orderId", "rule": "type"},
                "traceId": "a".repeat(32),
            }),
        );
        let shown = failure.to_string();
        assert!(
            shown.contains("VALIDATION_FAILED, RUN_INPUT_INVALID, at /orderId, rule type)"),
            "{shown}"
        );
    }
}
