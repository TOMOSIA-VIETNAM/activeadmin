//! Writing what was planned, and what follows once it is saved.

use sea_orm::{DatabaseTransaction, TransactionTrait};
use serde_json::Value;

use super::{New, Planned};
use crate::{
    repo::Written,
    write::{through::Edit, Actor, Failure},
    Id, Resource,
};

impl<'a> Actor<'a> {
    pub(super) async fn create_in(
        &self,
        plan: &mut New<'a>,
        transaction: &DatabaseTransaction,
    ) -> Result<Value, Failure> {
        let columns = plan.input.keys().cloned().collect::<Vec<_>>();
        let row = plan
            .resource
            .repo
            .create_in(transaction, std::mem::take(&mut plan.input), &plan.reach)
            .await
            .map_err(|error| self.write_failed(plan.whole, &columns, error))?
            .ok_or(Failure::OutsideRows)?;
        self.links_in(transaction, plan.whole, &row, &mut plan.links)
            .await?;
        Ok(row)
    }

    pub(super) async fn finish_create(&self, plan: New<'a>, row: Value) -> Result<Value, Failure> {
        let New {
            resource,
            whole,
            inputs,
            links,
            published,
            ..
        } = plan;
        let row = self.save_links(whole, row, links).await?;
        if let Some(id) = whole.row_id(&row) {
            self.note(&resource, id, "create", None).await;
            self.keep_version(whole, id, None, &row, None).await;
            if let Some(action) = published {
                self.note(&resource, id, action, None).await;
            }
            self.announce(whole, id, "create", &row).await;
        }
        resource.saved(self.ctx, self.pid, None, &row, inputs).await;
        Ok(row)
    }

    /// Write one record by itself.
    pub(super) async fn write_one(&self, plan: &Planned<'a>) -> Result<Value, Failure> {
        let Planned {
            resource,
            whole,
            id,
            input,
            ..
        } = plan;
        // A patch with nothing to change just returns the record.
        if input.is_empty() {
            return resource
                .repo
                .find(&self.ctx.db, *id, &plan.reach)
                .await?
                .ok_or(Failure::NotFound);
        }
        let by_app = resource
            .saved_by_app(self.ctx, self.pid, Some(&plan.before), input, &plan.inputs)
            .await;
        if let Some(id) = by_app {
            return self.written(resource, id).await;
        }
        let columns: Vec<String> = input.keys().cloned().collect();
        match resource
            .repo
            .update(
                &self.ctx.db,
                *id,
                input.clone(),
                &plan.reach,
                &plan.expected,
            )
            .await
            .map_err(|e| self.write_failed(whole, &columns, e))?
        {
            Written::Saved(row) => Ok(row),
            Written::NotFound => Err(Failure::NotFound),
            Written::Outside => Err(Failure::OutsideRows),
            Written::Stale => Err(Failure::Stale),
        }
    }

    /// Write several records in one transaction, and give each as stored. The
    /// first of `plans` are the ones `edits` asked for, one each, and the last
    /// is the record that asked.
    pub(super) async fn write_together(
        &self,
        plans: &mut [Planned<'a>],
        edits: &[Edit],
    ) -> Result<Vec<Value>, Failure> {
        let (asking, linked) = plans.split_last_mut().ok_or(Failure::NotFound)?;
        let transaction = self.ctx.db.begin().await?;
        let mut rows = Vec::new();
        for (plan, edit) in linked.iter_mut().zip(edits) {
            rows.push(
                self.update_in(plan, &transaction)
                    .await
                    .map_err(|failure| self.through_failure(&asking.resource, edit, failure))?,
            );
        }
        rows.push(self.update_in(asking, &transaction).await?);
        transaction.commit().await?;
        Ok(rows)
    }

    pub(super) async fn update_in(
        &self,
        plan: &mut Planned<'a>,
        transaction: &DatabaseTransaction,
    ) -> Result<Value, Failure> {
        if let Some(parent) = plan.reparents() {
            self.check_cycle(plan, parent, &[], transaction).await?;
        }
        let columns = plan.input.keys().cloned().collect::<Vec<_>>();
        if plan.expected.is_empty() && !plan.links.is_empty() {
            // Serialize link reads and callbacks for concurrent saves of the same record.
            plan.expected.push(("id".into(), plan.id.into()));
        }
        let saved = plan
            .resource
            .repo
            .update_in(
                transaction,
                plan.id,
                std::mem::take(&mut plan.input),
                &plan.reach,
                &plan.expected,
            )
            .await
            .map_err(|error| self.write_failed(plan.whole, &columns, error))?;
        let row = match saved {
            Written::Saved(row) => row,
            Written::NotFound => return Err(Failure::NotFound),
            Written::Outside => return Err(Failure::OutsideRows),
            Written::Stale => return Err(Failure::Stale),
        };
        self.links_in(transaction, plan.whole, &row, &mut plan.links)
            .await?;
        Ok(row)
    }

    /// What follows a saved edit: links, files let go of, history, hooks.
    pub(super) async fn finish_update(
        &self,
        plan: Planned<'a>,
        row: Value,
    ) -> Result<Value, Failure> {
        let Planned {
            resource,
            whole,
            id,
            before,
            inputs,
            links,
            published,
            session,
            ..
        } = plan;
        let row = self.save_links(whole, row, links).await?;
        self.discard(whole, &before, Some(&row)).await;
        let changes = whole.changes(&before, &row);
        if !changes.is_empty() || published.is_some() {
            self.announce(whole, id, "update", &row).await;
        } else if row != before {
            // A column no field shows, such as a position.
            self.publish(whole, id);
        }
        if !changes.is_empty() {
            self.note_update(&resource, id, changes, session.as_deref())
                .await;
        }
        if let Some(action) = published {
            self.note(&resource, id, action, None).await;
        }
        self.keep_version(whole, id, Some(&before), &row, session.as_deref())
            .await;
        resource
            .saved(self.ctx, self.pid, Some(before), &row, inputs)
            .await;
        Ok(row)
    }

    /// The record the app's `save_with` says it saved, as stored now.
    pub(super) async fn written(
        &self,
        resource: &Resource,
        saved: Result<Id, String>,
    ) -> Result<Value, Failure> {
        let id = saved.map_err(Failure::Rejected)?;
        let id = resource.cast(id).ok_or(Failure::NotFound)?;
        let reach = self.rows(resource).await;
        let row = resource.repo.find(&self.ctx.db, id, &reach).await?;
        row.ok_or_else(|| {
            tracing::warn!(target: "loco_rs::station", resource = %resource.name, ?id, "save_with wrote a record this user can't reach");
            Failure::OutsideRows
        })
    }
}
