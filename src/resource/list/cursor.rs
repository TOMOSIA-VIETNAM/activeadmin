//! The cursors of a list paged by them: where a page starts, sealed.
//!
//! A cursor holds the sort values and id of the row next to the page, so it
//! still works when that row has since been changed or deleted. Those values
//! may be of columns the user can't see, so it is encrypted, and the server
//! takes back only what it wrote for the same resource and the same order.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use sea_orm::{DatabaseConnection, DbErr};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{paging::Pagination, search::RELEVANCE};
use crate::{
    repo::{Keyset, Query, UNREADABLE},
    resource::Resource,
};

const NONCE: usize = 24;
/// Longer than the addresses servers take.
const LONGEST: usize = 16 * 1024;

/// A page of a list paged by cursor.
pub(crate) struct CursorPage {
    pub rows: Vec<Value>,
    pub next: Option<String>,
    pub previous: Option<String>,
}

pub(crate) enum CursorError {
    /// Not a cursor of this list in this order.
    Invalid,
    Database(DbErr),
}

impl From<DbErr> for CursorError {
    fn from(error: DbErr) -> Self {
        match &error {
            DbErr::Custom(reason) if reason == UNREADABLE => Self::Invalid,
            _ => Self::Database(error),
        }
    }
}

struct Seal {
    cipher: XChaCha20Poly1305,
    /// What a cursor was made for: it opens for nothing else.
    context: Vec<u8>,
}

impl Seal {
    fn new(key: &str, context: Vec<u8>) -> Self {
        let key = Sha256::digest(format!("station-cursor:{key}").as_bytes());
        Self {
            cipher: XChaCha20Poly1305::new(chacha20poly1305::Key::from_slice(&key)),
            context,
        }
    }

    fn seal(&self, place: &Keyset) -> Result<String, DbErr> {
        let failed = || DbErr::Custom("couldn't write a cursor".into());
        let mut nonce = [0; NONCE];
        getrandom::fill(&mut nonce).map_err(|_| failed())?;
        let text = json!([place.backward, place.values]).to_string();
        let payload = Payload {
            msg: text.as_bytes(),
            aad: &self.context,
        };
        let sealed = self
            .cipher
            .encrypt(XNonce::from_slice(&nonce), payload)
            .map_err(|_| failed())?;
        Ok(URL_SAFE_NO_PAD.encode([&nonce[..], &sealed].concat()))
    }

    fn open(&self, token: &str) -> Option<Keyset> {
        if token.len() > LONGEST {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(token).ok()?;
        if bytes.len() < NONCE {
            return None;
        }
        let (nonce, sealed) = bytes.split_at(NONCE);
        let payload = Payload {
            msg: sealed,
            aad: &self.context,
        };
        let text = self
            .cipher
            .decrypt(XNonce::from_slice(nonce), payload)
            .ok()?;
        let (backward, values) = serde_json::from_slice(&text).ok()?;
        Some(Keyset { backward, values })
    }
}

impl Resource {
    /// Whether `query` is paged by cursor. Search relevance is no column, so
    /// rows in that order are paged by number.
    pub(crate) fn seeks(&self, query: &Query) -> bool {
        self.pagination == Pagination::Cursor && !query.sort.iter().any(|(key, _)| key == RELEVANCE)
    }

    /// The resource and the order a cursor belongs to.
    fn cursor_context(&self, query: &Query) -> Vec<u8> {
        let order: Vec<_> = query
            .sort
            .iter()
            .map(|(key, descending)| {
                let column = query.columns.get(key).unwrap_or(key);
                let kind = format!("{:?}", self.repo.column_type(column));
                (column, descending, kind)
            })
            .collect();
        json!([self.name, self.repo.table(), order])
            .to_string()
            .into_bytes()
    }

    /// The page of `query` the cursor `token` points at, or the first one
    /// without a token. `key` is the panel's signing key.
    pub(crate) async fn cursor_page(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        token: Option<&str>,
        key: &str,
    ) -> Result<CursorPage, CursorError> {
        let seal = Seal::new(key, self.cursor_context(query));
        let mut from = match token.filter(|token| !token.is_empty()) {
            Some(token) => Some(seal.open(token).ok_or(CursorError::Invalid)?),
            None => None,
        };
        let size = usize::try_from(query.per_page).unwrap_or(usize::MAX);
        let (mut found, over) = loop {
            let mut found = self
                .repo
                .seek(db, query, from.as_ref(), query.per_page + 1)
                .await?;
            let over = found.len() > size;
            found.truncate(size);
            // Back at the start with less than a page: that's the first page.
            let short = !over && found.len() < size;
            if short && from.as_ref().is_some_and(|from| from.backward) {
                from = None;
                continue;
            }
            break (found, over);
        };
        let backward = from.as_ref().is_some_and(|from| from.backward);
        if backward {
            found.reverse();
        }
        let (has_previous, has_next) = if backward {
            (over, true)
        } else {
            (from.is_some(), over)
        };
        let cursor = |row: Option<&(Value, Vec<Option<String>>)>, backward| {
            row.map(|(_, values)| {
                seal.seal(&Keyset {
                    backward,
                    values: values.clone(),
                })
            })
            .transpose()
        };
        let previous = cursor(found.first().filter(|_| has_previous), true)?;
        let next = cursor(found.last().filter(|_| has_next), false)?;
        Ok(CursorPage {
            rows: found.into_iter().map(|(row, _)| row).collect(),
            next,
            previous,
        })
    }
}
