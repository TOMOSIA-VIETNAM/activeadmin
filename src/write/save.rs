//! Creating and editing.

use std::borrow::Cow;

use serde_json::{Map, Value};

use super::{through::Edit, Actor, Failure};
use crate::{
    resource::{
        relations::{self, HasMany},
        Write,
    },
    Field, Id, Resource, Rows,
};
use links::{saved_together, take_links, take_virtual};
use sea_orm::TransactionTrait;

mod apply;
mod choices;
mod identity;
mod links;
mod nested;
mod plan;
mod reorder;
mod step;
mod tree;

/// Many-to-many ids taken out of the input, by the link that stores them.
type Links<'a> = Vec<(&'a Field, Vec<Id>)>;

#[derive(Clone, Copy)]
enum UpdateScope<'a> {
    Link(&'a str, Option<Id>),
    Nested(&'a str, Id),
    /// Only while the fields still hold these.
    Holding(&'a [(String, Value)]),
}

struct New<'a> {
    resource: Cow<'a, Resource>,
    whole: &'a Resource,
    input: Map<String, Value>,
    inputs: Map<String, Value>,
    links: Links<'a>,
    reach: Rows,
    published: Option<&'static str>,
}

/// An edit that's been checked and is ready to be written.
struct Planned<'a> {
    /// As the user sees it.
    resource: Cow<'a, Resource>,
    whole: &'a Resource,
    id: Id,
    /// As stored, with the values it follows from other records.
    before: Value,
    /// The columns to write.
    input: Map<String, Value>,
    /// What was typed into inputs that aren't columns.
    inputs: Map<String, Value>,
    links: Links<'a>,
    reach: Rows,
    /// Columns and what they must still hold.
    expected: Vec<(String, Value)>,
    /// What to change on other records, to be planned next.
    edits: Vec<Edit>,
    /// `publish` or `unpublish`, if the save changes that.
    published: Option<&'static str>,
    /// The editing session, if the form saved by itself.
    session: Option<String>,
}

impl<'a> Actor<'a> {
    /// Create a record of the resource called `name`, and return it as stored.
    pub(crate) async fn create(
        &self,
        name: &str,
        input: &Map<String, Value>,
    ) -> Result<Value, Failure> {
        if let Some(nested) = input.get("_nested") {
            return self.create_with_children(name, input, nested).await;
        }
        let mut plan = self.plan_create(name, input, None).await?;
        if saved_together(&plan.resource, &plan.links) {
            let transaction = self.ctx.db.begin().await?;
            let row = self.create_in(&mut plan, &transaction).await?;
            transaction.commit().await?;
            return self.finish_create(plan, row).await;
        }
        let columns: Vec<String> = plan.input.keys().cloned().collect();
        let row = match plan
            .resource
            .saved_by_app(self.ctx, self.pid, None, &plan.input, &plan.inputs)
            .await
        {
            Some(id) => self.written(&plan.resource, id).await?,
            None => plan
                .resource
                .repo
                .create(&self.ctx.db, std::mem::take(&mut plan.input), &plan.reach)
                .await
                .map_err(|error| self.write_failed(plan.whole, &columns, error))?
                .ok_or(Failure::OutsideRows)?,
        };
        self.finish_create(plan, row).await
    }

    /// Edit record `id`, replacing it or patching it as `write` says, and
    /// return it as stored. A `_version` in the input is the version the user
    /// was looking at.
    ///
    /// Values for fields that follow another record (`Field::through`) are
    /// saved on that record, which is checked and recorded as if it were edited
    /// on its own. All the rows are written in one transaction, so either every
    /// one is saved or none is.
    pub(crate) async fn update(
        &self,
        name: &str,
        id: &str,
        input: &Map<String, Value>,
        write: Write,
    ) -> Result<Value, Failure> {
        self.update_scoped(name, id, input, write, None).await
    }

    /// Patch a record only while its fields still hold what `held` says.
    pub(crate) async fn update_holding(
        &self,
        name: &str,
        id: &str,
        input: &Map<String, Value>,
        held: &[(String, Value)],
    ) -> Result<Value, Failure> {
        let scope = Some(UpdateScope::Holding(held));
        self.update_scoped(name, id, input, Write::Patch, scope)
            .await
    }

    pub(crate) async fn update_nested(
        &self,
        name: &str,
        id: &str,
        input: &Map<String, Value>,
        write: Write,
        owner: (&str, Id),
    ) -> Result<Value, Failure> {
        self.update_scoped(
            name,
            id,
            input,
            write,
            Some(UpdateScope::Nested(owner.0, owner.1)),
        )
        .await
    }

    async fn update_scoped(
        &self,
        name: &str,
        id: &str,
        input: &Map<String, Value>,
        write: Write,
        scope: Option<UpdateScope<'_>>,
    ) -> Result<Value, Failure> {
        if let Some(nested) = input.get("_nested") {
            return self
                .update_with_children(name, id, input, write, nested, scope)
                .await;
        }
        let plan = self.plan_update(name, id, input, write, scope).await?;
        self.apply_update(plan).await
    }

    async fn apply_update(&self, mut plan: Planned<'a>) -> Result<Value, Failure> {
        let edits = std::mem::take(&mut plan.edits);
        if edits.is_empty() {
            let row = if plan.reparents().is_some() || saved_together(&plan.resource, &plan.links) {
                let transaction = self.ctx.db.begin().await?;
                let row = self.update_in(&mut plan, &transaction).await?;
                transaction.commit().await?;
                row
            } else {
                self.write_one(&plan).await?
            };
            return self.finish_update(plan, row).await;
        }
        let mut plans = Vec::new();
        for edit in &edits {
            let linked = Box::pin(
                self.plan_update(
                    &edit.resource,
                    &relations::find(&self.active_admin.resources, &edit.resource)
                        .map(|resource| resource.address(edit.id))
                        .unwrap_or_else(|| edit.id.to_string()),
                    &edit.values,
                    Write::Patch,
                    None,
                ),
            )
            .await
            .map_err(|failure| self.through_failure(&plan.resource, edit, failure))?;
            plans.push(Planned {
                session: plan.session.clone(),
                ..linked
            });
        }
        plans.push(plan);
        let rows = self.write_together(&mut plans, &edits).await?;
        let mut saved = None;
        for (plan, row) in plans.into_iter().zip(rows) {
            saved = Some(self.finish_update(plan, row).await?);
        }
        saved.ok_or(Failure::NotFound)
    }

    /// Change the foreign keys in one transaction, together with the
    /// callbacks for any links that actually change.
    pub(crate) async fn change_links(
        &self,
        relation: &HasMany,
        children: &[String],
        parent: Id,
        attach: bool,
    ) -> Result<(), Failure> {
        let key = &relation.key;
        let value = if attach { parent.into() } else { Value::Null };
        let input = Map::from_iter([(key.clone(), value)]);
        let mut plans = Vec::new();
        for child in children {
            plans.push(
                self.plan_update(
                    &relation.resource,
                    child,
                    &input,
                    Write::Patch,
                    Some(UpdateScope::Link(key, (!attach).then_some(parent))),
                )
                .await?,
            );
        }
        let transaction = self.ctx.db.begin().await?;
        let mut rows = Vec::new();
        for plan in &mut plans {
            let row = self.update_in(plan, &transaction).await?;
            let previous = plan.resource.repo.read_id(key, &plan.before);
            let current = plan.resource.repo.read_id(key, &row);
            if previous != current {
                if let Some(previous) = previous {
                    self.association_callback(
                        &transaction,
                        &relation.hooks,
                        key,
                        previous,
                        plan.id,
                        false,
                    )
                    .await?;
                }
                if let Some(current) = current {
                    self.association_callback(
                        &transaction,
                        &relation.hooks,
                        key,
                        current,
                        plan.id,
                        true,
                    )
                    .await?;
                }
            }
            rows.push(row);
        }
        transaction.commit().await?;
        for (plan, row) in plans.into_iter().zip(rows) {
            self.finish_update(plan, row).await?;
        }
        Ok(())
    }

    /// Check the form input without saving, running hooks or checking uniqueness
    /// against records the reader may not be allowed to see.
    pub(crate) async fn preview_create(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
    ) -> Result<(), Failure> {
        let mut checked = self.checked(resource, input, Write::Create, None).await?;
        self.check_new_id(resource, &mut checked)?;
        self.check_files(resource, &checked, None).await
    }
}
