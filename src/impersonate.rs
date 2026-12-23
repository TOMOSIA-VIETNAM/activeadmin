//! Signing in as someone else, for a while, then going back.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

/// How long an impersonation token lasts.
pub(crate) const TOKEN_LIFE: u64 = 60 * 60;

const PREFIX: &str = "impersonate.";

/// Who is acting as whom, and which record started it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Token {
    pub until: u64,
    #[serde(default = "default_panel")]
    pub panel: String,
    pub admin: String,
    pub target: String,
    pub resource: String,
    pub id: String,
}

fn default_panel() -> String {
    crate::station::DEFAULT_PATH.to_string()
}

fn mac(key: &str, payload: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(format!("station-impersonate:{key}").as_bytes())
        .expect("a key of any length");
    mac.update(payload.as_bytes());
    mac
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn same(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |diff, (a, b)| diff | (a ^ b))
        == 0
}

/// A token that signs `admin` in as `target` until [`TOKEN_LIFE`] from now.
pub(crate) fn issue(
    key: &str,
    panel: &str,
    admin: &str,
    target: &str,
    resource: &str,
    id: &str,
) -> String {
    issue_until(key, panel, admin, target, resource, id, now() + TOKEN_LIFE)
}

fn issue_until(
    key: &str,
    panel: &str,
    admin: &str,
    target: &str,
    resource: &str,
    id: &str,
    until: u64,
) -> String {
    let token = Token {
        until,
        panel: panel.into(),
        admin: admin.to_string(),
        target: target.to_string(),
        resource: resource.to_string(),
        id: id.to_string(),
    };
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&token).expect("a token is JSON"));
    let tag = hex(&mac(key, &payload).finalize().into_bytes());
    format!("{PREFIX}{payload}.{tag}")
}

/// The token, if `text` is one this key signed and it hasn't expired.
pub(crate) fn valid(key: &str, text: &str) -> Option<Token> {
    let rest = text.strip_prefix(PREFIX)?;
    let (payload, tag) = rest.split_once('.')?;
    let right = hex(&mac(key, payload).finalize().into_bytes());
    if !same(&right, tag) {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let token: Token = serde_json::from_slice(&bytes).ok()?;
    if token.until <= now()
        || token.admin.trim().is_empty()
        || token.target.trim().is_empty()
        || token.resource.trim().is_empty()
        || token.id.trim().is_empty()
    {
        return None;
    }
    Some(token)
}

/// Whether `text` is shaped like an impersonation token, valid or not.
pub(crate) fn looks_like(text: &str) -> bool {
    text.starts_with(PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_read_back_until_it_expires() {
        let token = issue("secret", "/admin", "admin", "ann", "users", "3");
        let read = valid("secret", &token).expect("just issued");
        assert_eq!(read.panel, "/admin");
        assert_eq!(read.admin, "admin");
        assert_eq!(read.target, "ann");
        assert_eq!(read.resource, "users");
        assert_eq!(read.id, "3");
        assert!(valid("other", &token).is_none());
        let expired = issue_until(
            "secret",
            "/admin",
            "admin",
            "ann",
            "users",
            "3",
            now().saturating_sub(1),
        );
        assert!(valid("secret", &expired).is_none());
        assert!(looks_like(&token));
        assert!(!looks_like("aaa.bbb.ccc"));
    }
}
