//! What follows a change: writing it down, and clearing out files nothing
//! holds any more.
//!
//! The change is already saved, so a failure here is logged, not returned.

use std::collections::HashSet;

use serde_json::{Map, Value};

use super::Actor;
use crate::{
    history,
    resource::{
        relations,
        repeater::{every_field, split_address},
    },
    webhooks, Id, Resource, Rows,
};

impl Actor<'_> {
    /// Note that they did `action` to a record, if the app keeps a history.
    pub async fn note(
        &self,
        resource: &Resource,
        id: Id,
        action: &str,
        changes: Option<Map<String, Value>>,
    ) {
        self.write_history(resource, id, action, changes, None)
            .await;
    }

    /// Note an edit. Those of one autosave `session` share an entry.
    pub(super) async fn note_update(
        &self,
        resource: &Resource,
        id: Id,
        changes: Map<String, Value>,
        session: Option<&str>,
    ) {
        self.write_history(resource, id, "update", Some(changes), session)
            .await;
    }

    async fn write_history(
        &self,
        resource: &Resource,
        id: Id,
        action: &str,
        changes: Option<Map<String, Value>>,
        session: Option<&str>,
    ) {
        let Some(repo) = &self.active_admin.history else {
            return;
        };
        let event = history::Event {
            table: history::subject(self.active_admin.base(), resource.repo.table()),
            id,
            action,
            user_pid: self.pid,
            changes,
        };
        if let Err(error) = history::record(&**repo, &self.ctx.db, event, session).await {
            tracing::error!(target: "loco_rs::station", %error, "couldn't write to the admin history");
        }
    }

    /// Tell open panels that a record changed, if the app has `realtime`.
    pub fn publish(&self, resource: &Resource, id: Id) {
        if let Some(realtime) = &self.active_admin.realtime {
            // The person at the keyboard: whoever they are signed in as
            // is told of it like anyone else.
            let by = self.impersonator.unwrap_or(self.pid);
            realtime.publish(self.tenant, &resource.name, id, Some(by));
        }
    }

    /// Tell open panels and the webhooks about a committed change to a record of
    /// `resource`, which has every field; `action` is as the history words it.
    /// Sending happens elsewhere: this neither waits nor fails.
    pub(super) async fn announce(&self, resource: &Resource, id: Id, action: &str, record: &Value) {
        self.publish(resource, id);
        self.hook(resource, id, action, record).await;
    }

    /// Only the webhooks' part of [`Actor::announce`].
    async fn hook(&self, resource: &Resource, id: Id, action: &str, record: &Value) {
        let Some(sender) = &self.active_admin.webhook_sender else {
            return;
        };
        let change = webhooks::Change {
            resource,
            id,
            action,
            record,
            tenant: self.tenant,
        };
        // Roles gate every field, so say which ones really are for only some.
        let mut told = None;
        if let Some(roles) = &self.active_admin.roles {
            if let Some(withheld) = roles.withheld(self.ctx, &resource.name).await {
                let mut open = resource.clone();
                for field in &mut open.fields {
                    if !withheld.contains(&field.key) {
                        field.see = None;
                    }
                }
                told = Some(open);
            }
        }
        let change = webhooks::Change {
            resource: told.as_ref().unwrap_or(resource),
            ..change
        };
        webhooks::announce(&**sender, &self.active_admin.webhooks, change);
    }

    /// The same, reading the record as it is stored now.
    pub(super) async fn announce_stored(&self, resource: &Resource, id: Id, action: &str) {
        self.publish(resource, id);
        if self.active_admin.webhook_sender.is_none()
            || !webhooks::listening(&self.active_admin.webhooks, action)
        {
            return;
        }
        let read = async {
            let db = &self.ctx.db;
            let Some(mut row) = resource.repo.find(db, id, &Rows::All).await? else {
                return Ok(None);
            };
            relations::load_links(db, resource, std::slice::from_mut(&mut row)).await?;
            Ok::<_, sea_orm::DbErr>(Some(row))
        };
        match read.await {
            Ok(Some(row)) => self.hook(resource, id, action, &row).await,
            Ok(None) => {}
            Err(error) => {
                tracing::error!(target: "loco_rs::station", %error, "couldn't read a changed record for the webhooks");
            }
        }
    }

    /// Delete the files a record held `before` and no longer does `after` the
    /// change; `None` means the record is gone. Only files the panel uploaded
    /// are touched, and only once no row holds them.
    pub(super) async fn discard(&self, resource: &Resource, before: &Value, after: Option<&Value>) {
        // Every resource on this table, since each may show different columns.
        let table = resource.repo.table();
        let sharing = self
            .active_admin
            .resources
            .iter()
            .filter(|r| r.repo.table() == table);
        let mut done = HashSet::new();
        for resource in sharing {
            let fields = every_field(&resource.fields).into_iter();
            for (address, field) in fields.filter(|(_, f)| f.holds_files()) {
                let (column, rest) = split_address(&address);
                let Some(list) = resource.field_at(column) else {
                    continue;
                };
                let kept: HashSet<&str> = after
                    .map_or_else(Vec::new, |row| list.files_under(&row[column], rest))
                    .into_iter()
                    .collect();
                for path in list.files_under(&before[column], rest) {
                    if kept.contains(path)
                        || !resource.is_upload(&address, path)
                        || !done.insert(path)
                    {
                        continue;
                    }
                    let deleted = resource.delete_if_unused(self.ctx, &address, field, path);
                    if let Err(error) = deleted.await {
                        tracing::warn!(target: "loco_rs::station", %error, path, "couldn't delete an unused file");
                    }
                }
            }
        }
    }
}
