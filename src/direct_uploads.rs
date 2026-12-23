//! Short-lived grants for staged uploads and the verified paths they produce.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use uuid::Uuid;

use crate::kernel::error::{Error, Result};
use crate::resource::repeater::every_field;
use crate::ActiveAdmin;
use crate::Id;

pub(crate) const URL_LIFE: Duration = Duration::from_secs(15 * 60);
const RECEIPT_LIFE: Duration = Duration::from_secs(60 * 60);
const MAX_GRANTS: usize = 1024;
/// One user's share: uploads under way, and those together with verified ones.
const MAX_USER_PENDING: usize = 64;
const MAX_USER_GRANTS: usize = 256;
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

    /// Make room among the uploads `user` has under way, by forgetting their
    /// oldest, and say whether they may have another grant. What was stored for
    /// a forgotten one is left as for one that expired: to the bucket's rule.
    fn make_room(&mut self, user: &Scope) -> bool {
        let theirs = |scope: &Scope| scope.tenant == user.tenant && scope.pid == user.pid;
        let pending: Vec<(Instant, Uuid)> = self
            .pending
            .iter()
            .filter(|(_, (_, grant))| theirs(&grant.scope))
            .map(|(token, (expires, _))| (*expires, *token))
            .collect();
        let mut under_way = pending.len();
        if under_way >= MAX_USER_PENDING {
            if let Some((_, oldest)) = pending.iter().min_by_key(|(expires, _)| *expires) {
                self.pending.remove(oldest);
                under_way -= 1;
            }
        }
        let verified = self
            .ready
            .values()
            .filter(|(_, scope)| theirs(scope))
            .count();
        under_way + verified < MAX_USER_GRANTS
    }
}

#[derive(Default)]
pub(crate) struct Grants(Mutex<Entries>);

impl Grants {
    pub(crate) fn begin(&self, token: Uuid, grant: Pending) -> Option<()> {
        let mut entries = self.0.lock().ok()?;
        let now = Instant::now();
        entries.prune(now);
        if !entries.make_room(&grant.scope) || entries.full() {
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

impl ActiveAdmin {
    pub(crate) fn check_direct_uploads(&self, context: &crate::Context) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let unavailable = self.tenancy.as_ref().map_or_else(
            || context.storage.direct_uploads().is_none(),
            |tenancy| {
                tenancy
                    .tenants
                    .iter()
                    .any(|tenant| tenant.app.storage.direct_uploads().is_none())
            },
        );
        for resource in &self.resources {
            let fields = every_field(&resource.fields).into_iter();
            for (address, field) in fields.filter(|(_, field)| field.direct_upload) {
                let message = if !field.holds_files()
                    || !field.writable()
                    || field.column.is_some()
                    || field.through.is_some()
                    || field.virtual_input
                    || field.size_limit() > crate::direct_uploads::MAX_DIRECT_BYTES
                {
                    "direct_upload.invalid_field"
                } else if unavailable {
                    "direct_upload.unavailable"
                } else {
                    continue;
                };
                return Err(Error::Message(format!(
                    "admin resource `{}`: {}",
                    resource.name,
                    messages.t(message, &[("field", &address)])
                )));
            }
            if let Some(field) = resource
                .actions
                .iter()
                .flat_map(|action| &action.fields)
                .find(|field| field.direct_upload)
            {
                return Err(Error::Message(format!(
                    "admin resource `{}`: {}",
                    resource.name,
                    messages.t("direct_upload.invalid_field", &[("field", &field.key)])
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(pid: &str) -> Scope {
        Scope {
            tenant: None,
            pid: pid.into(),
            resource: "documents".into(),
            field: "attachment".into(),
            record: None,
        }
    }

    fn begin(grants: &Grants, pid: &str) -> Option<Uuid> {
        let token = Uuid::new_v4();
        let pending = Pending {
            scope: scope(pid),
            name: "a.pdf".into(),
            size: 1,
        };
        grants.begin(token, pending).map(|()| token)
    }

    #[test]
    fn one_user_cannot_use_up_everyones_uploads() {
        let grants = Grants::default();
        let first = begin(&grants, "ann").unwrap();
        for _ in 0..MAX_GRANTS {
            begin(&grants, "ann").unwrap();
        }
        // Their oldest made way, and someone else can still begin.
        assert!(grants.take(first, &scope("ann")).is_none());
        let theirs = begin(&grants, "bob").unwrap();
        assert!(grants.take(theirs, &scope("bob")).is_some());
    }

    #[test]
    fn verified_uploads_count_toward_a_users_share() {
        let grants = Grants::default();
        for at in 0..MAX_USER_GRANTS {
            let token = begin(&grants, "ann").unwrap();
            grants.take(token, &scope("ann")).unwrap();
            grants.verified(at.to_string(), scope("ann")).unwrap();
        }
        assert!(begin(&grants, "ann").is_none());
        assert!(begin(&grants, "bob").is_some());
    }
}
