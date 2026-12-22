//! Short-lived grants for staged uploads and the verified paths they produce.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use uuid::Uuid;

use crate::Id;

pub(crate) const URL_LIFE: Duration = Duration::from_secs(15 * 60);
const RECEIPT_LIFE: Duration = Duration::from_secs(60 * 60);
const MAX_GRANTS: usize = 1024;
pub(crate) const PREFIX_BYTES: usize = 16 * 1024;
pub(crate) const MAX_DIRECT_BYTES: u64 = 5 * 1024 * 1024 * 1024;

#[derive(PartialEq, Eq)]
pub(crate) struct Scope {
    pub(crate) tenant: Option<String>,
    pub(crate) pid: String,
    pub(crate) resource: String,
    pub(crate) field: String,
    pub(crate) record: Option<Id>,
}

pub(crate) struct Pending {
    pub(crate) scope: Scope,
    pub(crate) name: String,
    pub(crate) size: u64,
}

#[derive(Default)]
struct Entries {
    pending: HashMap<Uuid, (Instant, Pending)>,
    ready: HashMap<String, (Instant, Scope)>,
}

impl Entries {
    fn prune(&mut self, now: Instant) {
        self.pending.retain(|_, (expires, _)| *expires > now);
        self.ready.retain(|_, (expires, _)| *expires > now);
    }

    fn full(&self) -> bool {
        self.pending.len() + self.ready.len() >= MAX_GRANTS
    }
}

#[derive(Default)]
pub(crate) struct Grants(Mutex<Entries>);

impl Grants {
    pub(crate) fn begin(&self, token: Uuid, grant: Pending) -> Option<()> {
        let mut entries = self.0.lock().ok()?;
        let now = Instant::now();
        entries.prune(now);
        if entries.full() {
            return None;
        }
        entries.pending.insert(token, (now + URL_LIFE, grant));
        Some(())
    }

    pub(crate) fn forget(&self, token: Uuid) {
        if let Ok(mut entries) = self.0.lock() {
            entries.pending.remove(&token);
        }
    }

    pub(crate) fn take(&self, token: Uuid, scope: &Scope) -> Option<Pending> {
        let mut entries = self.0.lock().ok()?;
        let (expires, pending) = entries.pending.get(&token)?;
        if *expires <= Instant::now() || &pending.scope != scope {
            return None;
        }
        entries.pending.remove(&token).map(|(_, grant)| grant)
    }

    pub(crate) fn verified(&self, path: String, scope: Scope) -> Option<()> {
        let mut entries = self.0.lock().ok()?;
        let now = Instant::now();
        entries.prune(now);
        if entries.full() {
            return None;
        }
        entries.ready.insert(path, (now + RECEIPT_LIFE, scope));
        Some(())
    }

    pub(crate) fn permits(&self, path: &str, scope: &Scope) -> bool {
        self.0.lock().ok().is_some_and(|entries| {
            entries
                .ready
                .get(path)
                .is_some_and(|(expires, stored)| *expires > Instant::now() && stored == scope)
        })
    }
}

pub(crate) fn staged(token: Uuid) -> String {
    format!("station-pending/{token}")
}

/// Recognize direct paths even if another resource serves the same table.
pub(crate) fn is_direct_path(path: &str) -> bool {
    path.rsplit('/')
        .nth(1)
        .is_some_and(|folder| folder.starts_with("direct-"))
}
