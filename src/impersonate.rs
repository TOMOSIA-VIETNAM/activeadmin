//! Signing in as someone else, for a while, then going back.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;

/// How long an impersonation token lasts.
pub(crate) const TOKEN_LIFE: u64 = 60 * 60;

const PREFIX: &str = "impersonate.";

/// Who is acting as whom, and which record started it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Token {
    /// Tells this token from any other, to end it alone.
    pub key: String,
    pub until: u64,
    /// The tenant it began in, the only one it reaches.
    pub tenant: Option<String>,
    pub panel: String,
    pub admin: String,
    pub target: String,
    pub resource: String,
    pub id: String,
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

/// Who asks to act as whom, and from which record.
pub(crate) struct Start<'a> {
    pub panel: &'a str,
    pub tenant: Option<&'a str>,
    pub admin: &'a str,
    pub target: &'a str,
    pub resource: &'a str,
    pub id: &'a str,
}

/// A token that signs the admin in as the target until [`TOKEN_LIFE`] from now.
pub(crate) fn issue(key: &str, start: &Start<'_>) -> String {
    issue_until(key, start, now() + TOKEN_LIFE)
}

fn issue_until(key: &str, start: &Start<'_>, until: u64) -> String {
    let token = Token {
        key: Uuid::new_v4().to_string(),
        until,
        tenant: start.tenant.map(str::to_owned),
        panel: start.panel.into(),
        admin: start.admin.into(),
        target: start.target.into(),
        resource: start.resource.into(),
        id: start.id.into(),
    };
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&token).expect("a token is JSON"));
    let tag = hex(&mac(key, &payload).finalize().into_bytes());
    format!("{PREFIX}{payload}.{tag}")
}

/// Tokens given up before they expired. Known to this process only.
#[derive(Default)]
pub(crate) struct Ended(Mutex<HashMap<String, u64>>);

impl Ended {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<String, u64>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn add(&self, token: &Token) {
        let mut all = self.all();
        let now = now();
        all.retain(|_, until| *until > now);
        all.insert(token.key.clone(), token.until);
    }

    pub(crate) fn has(&self, token: &Token) -> bool {
        self.all().contains_key(&token.key)
    }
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

impl ActiveAdmin {
    pub(crate) fn check_impersonate(&self) -> Result<()> {
        if !self
            .resources
            .iter()
            .any(|resource| resource.impersonate.is_some())
        {
            return Ok(());
        }
        if self
            .signing_key
            .as_deref()
            .is_some_and(|key| !key.trim().is_empty())
        {
            Ok(())
        } else {
            Err(Error::Message(
                "activeadmin: `impersonate` needs a signing key: call \
                 `ActiveAdmin::signing_key`, or set a Loco JWT signing secret"
                    .into(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Start<'_> = Start {
        panel: "/admin",
        tenant: Some("north"),
        admin: "admin",
        target: "ann",
        resource: "users",
        id: "3",
    };

    #[test]
    fn a_token_is_read_back_until_it_expires() {
        let token = issue("secret", &START);
        let read = valid("secret", &token).expect("just issued");
        assert_eq!(read.panel, "/admin");
        assert_eq!(read.tenant.as_deref(), Some("north"));
        assert_eq!(read.admin, "admin");
        assert_eq!(read.target, "ann");
        assert_eq!(read.resource, "users");
        assert_eq!(read.id, "3");
        assert!(valid("other", &token).is_none());
        let expired = issue_until("secret", &START, now().saturating_sub(1));
        assert!(valid("secret", &expired).is_none());
        assert!(looks_like(&token));
        assert!(!looks_like("aaa.bbb.ccc"));
    }

    #[test]
    fn ending_one_leaves_the_others() {
        let read = |text: String| valid("secret", &text).unwrap();
        let (one, other) = (read(issue("secret", &START)), read(issue("secret", &START)));
        let ended = Ended::default();
        ended.add(&one);
        assert!(ended.has(&one));
        assert!(!ended.has(&other));
    }
}
