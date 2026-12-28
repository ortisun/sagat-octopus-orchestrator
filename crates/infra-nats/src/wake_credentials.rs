//! Check the role before connecting. NATS verifies the signature and proof of possession.
use super::WAKE_SUBJECT_FILTER;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;

#[derive(Deserialize)]
struct User {
    nats: Permissions,
    #[serde(flatten)]
    metadata: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Permissions {
    r#type: String,
    payload: u32,
    r#pub: Subjects,
    sub: Subjects,
    #[serde(default)]
    bearer_token: bool,
    #[serde(flatten)]
    limits: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Subjects {
    #[serde(default)]
    allow: Vec<String>,
    #[serde(default)]
    deny: Vec<String>,
}

impl Subjects {
    fn wake_only(&self) -> bool {
        self.allow == [WAKE_SUBJECT_FILTER] && self.deny.is_empty()
    }
}

pub(super) fn wake_permissions(credentials: &str, subscribe: bool) -> bool {
    let Some(user) = user_claims(credentials) else {
        return false;
    };
    let permissions = user.nats;
    // Reject case aliases that another JSON decoder might treat as overrides.
    !user
        .metadata
        .keys()
        .any(|key| key.eq_ignore_ascii_case("nats"))
        && permissions.r#type == "user"
        && permissions.payload == 16
        && !permissions.bearer_token
        && permissions.limits.keys().all(|key| {
            matches!(
                key.as_str(),
                "subs"
                    | "data"
                    | "issuer_account"
                    | "version"
                    | "tags"
                    | "allowed_connection_types"
                    | "src"
                    | "times"
                    | "times_location"
            )
        })
        && permissions.r#pub.wake_only()
        && if subscribe {
            permissions.sub.wake_only()
        } else {
            permissions.sub.allow.is_empty() && permissions.sub.deny == [">"]
        }
}

fn user_claims(credentials: &str) -> Option<User> {
    // The first decorated block is the one consumed by async-nats.
    let mut lines = credentials.trim_start().lines();
    if lines.next()? != "-----BEGIN NATS USER JWT-----" {
        return None;
    }
    let token = lines.next()?;
    if lines.next()? != "------END NATS USER JWT------"
        || !token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
    {
        return None;
    }
    let mut fields = token.split('.');
    let header = fields.next()?;
    let payload = fields.next()?;
    let signature = fields.next()?;
    if header.is_empty() || signature.is_empty() || fields.next().is_some() {
        return None;
    }
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()
}
