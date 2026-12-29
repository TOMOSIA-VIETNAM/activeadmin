//! Deleting, and bringing back what's in the trash.

use sea_orm::{DbErr, SqlErr, TransactionTrait};
use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{repo::Written, resource::relations, Action, Id, Resource, Rows};

impl<'a> Actor<'a> {
    /// Delete record `id` of the resource called `name`. With a trash, it goes
    /// there, unless `forever`.
    pub async fn delete(&self, name: &str, id: &str, forever: bool) -> Result<(), Failure> {
        let (target, id, reach, before) = self.doomed(name, id, Action::Delete).await?;
        self.check_not_held(target, id).await?;
        if target.trash.is_some() && !forever {
            // It's there already.
            if target.trashed(&before) {
                return Err(Failure::NotFound);
            }
            target
                .deleting(self.ctx, self.pid, &before)
                .await
                .map_err(Failure::Rejected)?;
            self.mark(target, id, &reach, &before, true).await?;
            self.note(target, id, "delete", None).await;
            self.announce(target, id, "delete", &before).await;
            target.deleted(self.ctx, self.pid, &before).await;
            return Ok(());
        }
        // Refuse to leave other rows pointing at nothing.
        let all = &self.active_admin.resources;
        self.check_unused(target, id).await?;
        target
            .deleting(self.ctx, self.pid, &before)
            .await
            .map_err(Failure::Rejected)?;
        if let Some(done) = target.destroyed_by_app(self.ctx, self.pid, &before).await {
            done.map_err(Failure::Rejected)?;
            return self.after_destroy_with(target, id, before).await;
        }
        // Together: if the database refuses the delete, the links stay.
        let deleted = if target.repo.custom() {
            target.repo.delete_source(id, &reach).await?
        } else {
            let transaction = self.ctx.db.begin().await?;
            relations::unlink(&transaction, all, target, id).await?;
            let deleted = target
                .repo
                .delete(&transaction, id, &reach)
                .await
                .map_err(still_used)?;
            if deleted {
                transaction.commit().await.map_err(still_used)?;
            } else {
                transaction.rollback().await?;
            }
            deleted
        };
        if !deleted {
            return Err(Failure::NotFound);
        }
        self.gone(target, id, &before).await;
        Ok(())
    }

    /// The app did the deleting. It may have kept the record, cancelled say.
    async fn after_destroy_with(
        &self,
        target: &Resource,
        id: Id,
        before: Value,
    ) -> Result<(), Failure> {
        match target.repo.find(&self.ctx.db, id, &Rows::All).await? {
            None => self.gone(target, id, &before).await,
            Some(after) => {
                self.discard(target, &before, Some(&after)).await;
                let changes = target.changes(&before, &after);
                if !changes.is_empty() {
                    self.announce(target, id, "update", &after).await;
                    self.note(target, id, "update", Some(changes)).await;
                }
            }
        }
        Ok(())
    }

    /// What follows a record being removed for good.
    pub(super) async fn gone(&self, target: &Resource, id: Id, before: &Value) {
        self.discard(target, before, None).await;
        let done = if target.trash.is_some() {
            "force_delete"
        } else {
            "delete"
        };
        let kept = self
            .active_admin
            .keep_deleted_values
            .then(|| target.changes(before, &Value::Object(Map::new())));
        self.note(target, id, done, kept).await;
        self.announce(target, id, done, before).await;
        target.deleted(self.ctx, self.pid, before).await;
    }

    pub(super) async fn check_unused(&self, target: &Resource, id: Id) -> Result<(), Failure> {
        let all = &self.active_admin.resources;
        if let Some((by, field, count)) = relations::used_by(&self.ctx.db, all, target, id).await? {
            // The count covers every row, so only say it to someone who sees them all.
            let sees_all = matches!(self.rows(by).await, Rows::All);
            let readable = sees_all && self.may(by, Action::Read).await;
            let visible = readable
                && by
                    .for_user(self.ctx, self.pid)
                    .await
                    .fields
                    .iter()
                    .any(|candidate| candidate.key == field.key);
            return Err(if visible {
                Failure::InUse {
                    by: Box::new(by.clone()),
                    count,
                }
            } else {
                Failure::InUseHidden
            });
        }
        Ok(())
    }

    /// Take record `id` of the resource called `name` out of the trash.
    pub async fn restore(&self, name: &str, id: &str) -> Result<(), Failure> {
        let (target, id, reach, before) = self.doomed(name, id, Action::Update).await?;
        if !target.trashed(&before) {
            return Err(Failure::NotFound);
        }
        self.mark(target, id, &reach, &before, false).await?;
        self.note(target, id, "restore", None).await;
        self.announce_stored(target, id, "restore").await;
        Ok(())
    }

    /// The record to delete or restore, if they may do `action` with it: its
    /// resource with every field, since this takes along what they can't see.
    pub(super) async fn doomed(
        &self,
        name: &str,
        id: &str,
        action: Action,
    ) -> Result<(&'a Resource, Id, Rows, Value), Failure> {
        let seen = self.resource(name, action).await?;
        let target = self.whole(&seen)?;
        let id = target.id(id).ok_or(Failure::NotFound)?;
        let reach = self.rows(target).await;
        let record = target
            .repo
            .find(&self.ctx.db, id, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        self.check_record(target, action, &record).await?;
        Ok((target, id, reach, record))
    }

    /// Put a record in the trash, or take it out.
    async fn mark(
        &self,
        target: &Resource,
        id: Id,
        reach: &Rows,
        before: &Value,
        trashed: bool,
    ) -> Result<(), Failure> {
        let Some(column) = &target.trash else {
            return Err(Failure::NotFound);
        };
        let mut values = Map::new();
        let value = if trashed {
            target.now(column)
        } else {
            Value::Null
        };
        values.insert(column.clone(), value);
        // Whoever has it open for editing is looking at an old version.
        if let Some(lock) = &target.lock {
            values.insert(lock.clone(), target.next_version(lock, Some(before)));
        }
        match target
            .repo
            .update(&self.ctx.db, id, values, reach, &[])
            .await?
        {
            Written::Saved(_) => Ok(()),
            Written::Outside => Err(Failure::OutsideRows),
            Written::NotFound | Written::Stale => Err(Failure::NotFound),
        }
    }
}

/// A table the panel doesn't know may point at the record: say so, rather than
/// that the database failed.
fn still_used(error: DbErr) -> Failure {
    let refused = matches!(
        error.sql_err(),
        Some(SqlErr::ForeignKeyConstraintViolation(_))
    )
        // `ON DELETE RESTRICT` has codes of its own in SQLite and Postgres.
        || error
            .to_string()
            .to_lowercase()
            .contains("foreign key constraint");
    if refused {
        Failure::InUseHidden
    } else {
        Failure::Database(error)
    }
}
