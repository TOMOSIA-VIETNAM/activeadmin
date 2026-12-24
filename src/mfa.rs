//! Two-step sign-in: a code from an authenticator app (TOTP, RFC 6238), or one
//! of the recovery codes, kept in a table of the app's.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::kernel::error::{Error, Result};
use crate::repo::{Holds, TableSpec};
use crate::ActiveAdmin;

/// The table this feature keeps its records in.
pub(crate) const TABLE: TableSpec = TableSpec {
    what: "admin mfa",
    columns: &[
        ("pid", Holds::Text),
        ("secret", Holds::Text),
        ("enabled", Holds::Anything),
        ("recovery_codes", Holds::Json),
        ("last_step", Holds::Anything),
    ],
};

const STEP: u64 = 30;
const DIGITS: u32 = 6;
/// How many recovery codes a user is given.
pub(crate) const RECOVERY_CODES: usize = 10;
/// How long a verified sign-in is good for.
pub(crate) const TOKEN_LIFE: Duration = Duration::from_secs(12 * 60 * 60);
/// Wrong codes allowed before the user must wait, and how long.
const MOST_FAILURES: u32 = 5;
const LOCKED_FOR: Duration = Duration::from_secs(5 * 60);

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub(crate) fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("the system has no source of randomness");
    bytes
}

pub(crate) fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            out.push(ALPHABET[((buffer >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn unbase32(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|c| *c != b'=') {
        let value = ALPHABET.iter().position(|a| *a == c.to_ascii_uppercase())? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            out.push((buffer >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    Some(out)
}

/// A new secret, as the authenticator apps read it.
pub(crate) fn new_secret() -> String {
    base32(&random_bytes::<20>())
}

pub(crate) fn now_step() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        / STEP
}

/// The code for `step`.
fn code_at(secret: &str, step: u64) -> Option<String> {
    let key = unbase32(secret)?;
    let mut mac = Hmac::<Sha1>::new_from_slice(&key).ok()?;
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = (hash[19] & 15) as usize;
    let number = u32::from_be_bytes([hash[at] & 127, hash[at + 1], hash[at + 2], hash[at + 3]]);
    Some(format!(
        "{:0width$}",
        number % 10u32.pow(DIGITS),
        width = DIGITS as usize
    ))
}

fn same(a: &str, b: &str) -> bool {
    // Without stopping at the first difference.
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// The step `code` is right for, within a step either side of `at`, if it
/// is later than `last`: a code works once.
pub(crate) fn check(secret: &str, code: &str, at: u64, last: Option<u64>) -> Option<u64> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() != DIGITS as usize || !code.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    (at.saturating_sub(1)..=at + 1)
        .filter(|step| last.is_none_or(|last| *step > last))
        .find(|step| code_at(secret, *step).is_some_and(|right| same(&right, &code)))
}

/// What an authenticator app scans.
pub(crate) fn uri(issuer: &str, account: &str, secret: &str) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    format!(
        "otpauth://totp/{}:{}?secret={secret}&issuer={}&algorithm=SHA1&digits={DIGITS}&period={STEP}",
        encode(issuer),
        encode(account),
        encode(issuer)
    )
}

/// `uri` as a picture.
pub(crate) fn qr(uri: &str) -> Option<String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).ok()?;
    Some(
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(200, 200)
            .build(),
    )
}

/// New recovery codes, as the user is shown them (`abcde-fghij`).
pub(crate) fn new_recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODES)
        .map(|_| {
            let text = base32(&random_bytes::<7>()).to_lowercase();
            format!("{}-{}", &text[..5], &text[5..10])
        })
        .collect()
}

fn normal(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// What is kept of a recovery code: never the code.
pub(crate) fn hash_recovery(code: &str) -> String {
    Sha256::digest(normal(code).as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// If `code` is among the `hashes`, the rest of them.
pub(crate) fn use_recovery(hashes: &[String], code: &str) -> Option<Vec<String>> {
    let wanted = hash_recovery(code);
    let at = hashes.iter().position(|h| same(h, &wanted))?;
    let mut rest = hashes.to_vec();
    rest.remove(at);
    Some(rest)
}

fn mac(key: &str, pid: &str, until: u64, session: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(format!("station-mfa:{key}").as_bytes())
        .expect("a key of any length");
    mac.update(format!("{pid}|{until}|{session}").as_bytes());
    mac
}

/// Something to tell a sign-in by, that isn't the credentials themselves.
pub(crate) fn fingerprint(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Proof that `pid`, signed in with the token that expires at `session`,
/// gave the second step. Signed with the app's JWT secret.
pub(crate) fn issue(key: &str, pid: &str, session: &str) -> String {
    let until = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        + TOKEN_LIFE.as_secs();
    let tag = hex(&mac(key, pid, until, session).finalize().into_bytes());
    format!("{until}.{tag}")
}

pub(crate) fn valid(key: &str, pid: &str, session: &str, token: &str) -> bool {
    let Some((until, tag)) = token.split_once('.') else {
        return false;
    };
    let Ok(until) = until.parse::<u64>() else {
        return false;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let right = hex(&mac(key, pid, until, session).finalize().into_bytes());
    until > now && same(&right, tag)
}

/// Wrong codes, by user: too many and they wait.
#[derive(Default)]
pub(crate) struct Attempts(Mutex<HashMap<String, (u32, Instant)>>);

impl Attempts {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<String, (u32, Instant)>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether `pid` may try a code now. It counts as a wrong one until
    /// [`passed`](Self::passed), so trying many at once gains nothing.
    pub(crate) fn take(&self, pid: &str) -> bool {
        let mut all = self.all();
        let (tries, since) = all.entry(pid.to_string()).or_insert((0, Instant::now()));
        if *tries >= MOST_FAILURES {
            if since.elapsed() < LOCKED_FOR {
                return false;
            }
            *tries = 0;
        }
        *tries += 1;
        *since = Instant::now();
        true
    }

    pub(crate) fn passed(&self, pid: &str) {
        self.all().remove(pid);
    }
}

impl ActiveAdmin {
    pub(crate) fn check_mfa(&self) -> Result<()> {
        match &self.mfa {
            Some(mfa) => Self::check_table(&crate::mfa::TABLE, &**mfa),
            None if self.mfa_required => Err(Error::Message(
                "activeadmin: `require_mfa` needs `mfa`, the table to keep the secrets in"
                    .to_string(),
            )),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_codes_of_rfc_6238() {
        // The RFC's SHA-1 secret, "12345678901234567890", at the times it lists.
        let secret = base32(b"12345678901234567890");
        assert_eq!(code_at(&secret, 59 / 30).as_deref(), Some("287082"));
        assert_eq!(
            code_at(&secret, 1_111_111_109 / 30).as_deref(),
            Some("081804")
        );
        assert_eq!(
            code_at(&secret, 20_000_000_000 / 30).as_deref(),
            Some("353130")
        );
    }

    #[test]
    fn a_code_works_within_a_step_and_once() {
        let secret = new_secret();
        let code = code_at(&secret, 100).unwrap();
        assert_eq!(check(&secret, &code, 100, None), Some(100));
        assert_eq!(check(&secret, &code, 101, None), Some(100));
        assert_eq!(check(&secret, &code, 103, None), None);
        // Used already.
        assert_eq!(check(&secret, &code, 100, Some(100)), None);
        assert_eq!(check(&secret, "12345", 100, None), None);
        assert_eq!(check(&secret, "abcdef", 100, None), None);
    }

    #[test]
    fn base32_goes_both_ways() {
        let bytes = random_bytes::<20>();
        assert_eq!(unbase32(&base32(&bytes)).unwrap(), bytes);
    }

    #[test]
    fn a_recovery_code_is_used_once_whatever_its_writing() {
        let codes = new_recovery_codes();
        let hashes: Vec<_> = codes.iter().map(|c| hash_recovery(c)).collect();
        assert_eq!(codes.len(), RECOVERY_CODES);
        assert!(!hashes.iter().any(|h| codes.contains(h)));
        let shouted = codes[3].to_uppercase().replace('-', " ");
        let rest = use_recovery(&hashes, &shouted).unwrap();
        assert_eq!(rest.len(), RECOVERY_CODES - 1);
        assert!(use_recovery(&rest, &codes[3]).is_none());
    }

    #[test]
    fn a_token_is_for_one_user_and_one_sign_in() {
        let token = issue("key", "ann", "s7");
        assert!(valid("key", "ann", "s7", &token));
        assert!(!valid("key", "bob", "s7", &token));
        assert!(!valid("key", "ann", "s8", &token));
        assert!(!valid("other", "ann", "s7", &token));
        assert!(!valid("key", "ann", "s7", "1.abc"));
    }

    #[test]
    fn too_many_wrong_codes_lock_the_user_out() {
        let attempts = Attempts::default();
        for _ in 0..MOST_FAILURES {
            assert!(attempts.take("ann"));
        }
        assert!(!attempts.take("ann"));
        assert!(attempts.take("bob"));
        attempts.passed("ann");
        assert!(attempts.take("ann"));
    }
}
