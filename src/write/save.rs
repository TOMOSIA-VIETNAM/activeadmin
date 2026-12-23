//! Creating and editing.

use std::{borrow::Cow, collections::HashMap};

use serde_json::{Map, Value};

use super::{
    through::{drop_through, Edit},
    Actor, Failure,
};
use crate::{
    id::IdKind,
    repo::Written,
    resource::{
        relations::{self, HasMany},
        Choices, Write,
    },
    Action, Field, Id, Kind, Resource, Rows,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

mod nested;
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

    async fn plan_create(
        &self,
        name: &str,
        sent: &Map<String, Value>,
        pending_parent: Option<&str>,
    ) -> Result<New<'a>, Failure> {
        let resource = self.resource(name, Action::Create).await?;
        let whole = self.whole(&resource)?;
        // Whoever may reach it, there's room for one only.
        if whole.singleton && whole.repo.count(&self.ctx.db, &whole.everything()).await? > 0 {
            return Err(Failure::Rejected(
                self.messages.t("errors.single_exists", &[]),
            ));
        }
        let form = match pending_parent {
            Some(key) => {
                if !resource
                    .fields
                    .iter()
                    .any(|field| field.key == key && field.writable())
                {
                    return Err(Failure::RecordNotAllowed);
                }
                let mut form = resource.clone().into_owned();
                form.fields.retain(|field| field.key != key);
                Cow::Owned(form)
            }
            None => Cow::Borrowed(&*resource),
        };
        let mut input = self.checked(&form, sent, Write::Create, None).await?;
        self.check_files(&form, &input, None).await?;
        let links = take_links(&self.active_admin.resources, whole, &mut input);
        let inputs = take_virtual(&resource, &mut input);
        // What another record holds isn't for a new one to set.
        drop_through(&resource, &mut input);
        if let Some(kind) = &whole.discriminator {
            input.insert(kind.column.clone(), kind.value.as_str().into());
        }
        let mut input = resource
            .saving(self.ctx, self.pid, None, input, &inputs)
            .await
            .map_err(|e| self.refused(&resource, e))?;
        self.check_new_id(whole, &mut input)?;
        self.check_type(whole, &input)?;
        self.check_unique(whole, &input, None).await?;
        if let Some(kind) = &whole.discriminator {
            input.insert(kind.column.clone(), kind.value.as_str().into());
        }
        let published = self.publishing(whole, sent, &mut input, None).await?;
        if let Some(column) = &whole.lock {
            input.insert(column.clone(), whole.next_version(column, None));
        }
        let reach = self.rows(&resource).await;
        Ok(New {
            resource,
            whole,
            input,
            inputs,
            links,
            reach,
            published,
        })
    }

    async fn create_in(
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

    async fn links_in(
        &self,
        transaction: &DatabaseTransaction,
        owner: &Resource,
        row: &Value,
        links: &mut Links<'_>,
    ) -> Result<(), Failure> {
        let id = owner.row_id(row).ok_or(Failure::NotFound)?;
        for (field, ids) in links.drain(..) {
            let link = field.link.as_ref().ok_or(Failure::NotFound)?;
            let changed = link.0.set_in(transaction, id, &ids).await?;
            for other in changed.removed {
                self.association_callback(
                    transaction,
                    &field.link_hooks,
                    &field.key,
                    id,
                    other,
                    false,
                )
                .await?;
            }
            for other in changed.added {
                self.association_callback(
                    transaction,
                    &field.link_hooks,
                    &field.key,
                    id,
                    other,
                    true,
                )
                .await?;
            }
        }
        Ok(())
    }

    async fn finish_create(&self, plan: New<'a>, row: Value) -> Result<Value, Failure> {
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
            self.announce(whole, id, "create", &row);
        }
        resource.saved(self.ctx, self.pid, None, &row, inputs).await;
        Ok(row)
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

    /// Check an edit of record `id` and work out what to write, without
    /// writing anything.
    async fn plan_update(
        &self,
        name: &str,
        id: &str,
        sent: &Map<String, Value>,
        write: Write,
        scope: Option<UpdateScope<'_>>,
    ) -> Result<Planned<'a>, Failure> {
        let base = self.resource(name, Action::Update).await?;
        // History and clean-up cover every field: a hook may write one the
        // user can't.
        let whole = self.whole(&base)?;
        let id = base.id(id).ok_or(Failure::NotFound)?;
        let reach = self.rows(&base).await;
        let reach = match scope {
            Some(UpdateScope::Nested(key, parent)) => {
                reach.and(relations::children_of(key, parent))
            }
            _ => reach,
        };
        let lookup = if matches!(scope, Some(UpdateScope::Link(_, None))) {
            Cow::Owned(base.listed(base.live(&reach)))
        } else {
            Cow::Borrowed(&reach)
        };
        // What the record held before: to note what changed, and to clear out
        // files it lets go of.
        let mut before = base
            .repo
            .find(&self.ctx.db, id, &lookup)
            .await?
            .ok_or(Failure::NotFound)?;
        // What's in the trash is restored before it's changed.
        if whole.trashed(&before) {
            return Err(Failure::RecordNotAllowed);
        }
        self.check_record(&base, Action::Update, &before).await?;
        self.check_not_held(&base, id).await?;
        let session = self.autosave_session(whole, sent, &before)?;
        relations::load_links(&self.ctx.db, whole, std::slice::from_mut(&mut before)).await?;
        self.load_through(&base, std::slice::from_mut(&mut before))
            .await?;
        let mut expected = Vec::new();
        if let Some(column) = &whole.lock {
            if let Some(seen) = sent.get("_version").filter(|v| !v.is_null()) {
                // Report a stale form before validating its submitted values.
                if before[column] != *seen {
                    return Err(Failure::Stale);
                }
                expected.push((column.clone(), seen.clone()));
            } else if scope.is_some() {
                expected.push((column.clone(), before[column].clone()));
            }
        }
        if let Some(UpdateScope::Link(key, parent)) = scope {
            if parent.is_some_and(|parent| base.repo.read_id(key, &before) != Some(parent)) {
                return Err(Failure::NotFound);
            }
            if !base.fields.iter().any(|field| {
                field.key == key
                    && field.writable()
                    && field
                        .show_when
                        .as_ref()
                        .is_none_or(|when| when.holds(&before))
            }) {
                return Err(Failure::RecordNotAllowed);
            }
            expected.push((key.to_string(), before[key].clone()));
        }
        if let Some(UpdateScope::Holding(held)) = scope {
            if held.iter().any(|(field, value)| before[field] != *value) {
                return Err(Failure::Outdated);
            }
            // Links are no columns, and were read just above.
            let columns = held
                .iter()
                .filter(|(field, _)| base.repo.nullable(field).is_some());
            expected.extend(columns.cloned());
        }
        let (mut input, narrowed) = self.unlocked(&base, sent, &before)?;
        let narrowed = match narrowed {
            Cow::Owned(resource) => Some(resource),
            Cow::Borrowed(_) => None,
        };
        let mut resource = narrowed.map_or(base, Cow::Owned);
        if let Some(UpdateScope::Nested(key, parent)) = scope {
            if input
                .remove(key)
                .is_some_and(|value| resource.repo.id_as(key, &value) != Some(parent))
            {
                return Err(Failure::RecordNotAllowed);
            }
            expected.push((key.to_string(), before[key].clone()));
            if let Some(field) = resource
                .to_mut()
                .fields
                .iter_mut()
                .find(|field| field.key == key)
            {
                field.readonly = true;
            }
        }
        let mut input = self
            .checked(&resource, &input, write, Some(&before))
            .await?;
        self.check_files(&resource, &input, Some(&before)).await?;
        self.unsuited_unseen(&resource, whole, &input, &before)
            .await?;
        let links = take_links(&self.active_admin.resources, whole, &mut input);
        let inputs = take_virtual(&resource, &mut input);
        let edits = self.take_through(&resource, sent, &mut input, &before)?;
        let mut input = resource
            .saving(self.ctx, self.pid, Some(&before), input, &inputs)
            .await
            .map_err(|e| self.refused(&resource, e))?;
        self.check_same_id(whole, &mut input, &before)?;
        self.check_type(whole, &input)?;
        if let Some(UpdateScope::Link(key, _)) = scope {
            if input.get(key).or_else(|| before.get(key)) != sent.get(key) {
                return Err(Failure::RecordNotAllowed);
            }
        }
        if let Some(UpdateScope::Nested(key, parent)) = scope {
            if input
                .get(key)
                .is_some_and(|value| resource.repo.id_as(key, value) != Some(parent))
            {
                return Err(Failure::RecordNotAllowed);
            }
        }
        self.check_unique(whole, &input, Some((id, &before)))
            .await?;
        let published = self
            .publishing(whole, sent, &mut input, Some(&before))
            .await?;
        if let Some(column) = &whole.lock {
            if !input.is_empty() || !links.is_empty() {
                input.insert(column.clone(), whole.next_version(column, Some(&before)));
            }
        }
        Self::keep_parent(whole, &before, &input, &mut expected);
        Ok(Planned {
            resource,
            whole,
            id,
            before,
            input,
            inputs,
            links,
            reach,
            expected,
            edits,
            published,
            session,
        })
    }

    /// Write one record by itself.
    async fn write_one(&self, plan: &Planned<'a>) -> Result<Value, Failure> {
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
    async fn write_together(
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

    async fn update_in(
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
    async fn finish_update(&self, plan: Planned<'a>, row: Value) -> Result<Value, Failure> {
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
            self.announce(whole, id, "update", &row);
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
    async fn written(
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

    /// Refuse to change what's locked on this record, and go on without those
    /// fields. Sending one back as it is does no harm.
    fn unlocked<'r>(
        &self,
        resource: &'r Resource,
        input: &Map<String, Value>,
        before: &Value,
    ) -> Result<(Map<String, Value>, Cow<'r, Resource>), Failure> {
        let locked: Vec<&Field> = resource.locked(before);
        if locked.is_empty() {
            return Ok((input.clone(), Cow::Borrowed(resource)));
        }
        let mut errors = Map::new();
        for field in &locked {
            let changed = input.get(&field.key).is_some_and(|sent| {
                let parsed = field.parsed(sent);
                if field.kind == Kind::Location {
                    return !field.same_location(parsed.as_ref().unwrap_or(sent), before);
                }
                if let Some(reference) = &field.reference {
                    let sent = parsed.clone().unwrap_or_else(|| sent.clone());
                    return !field.unchanged(
                        &resource.typed_reference(field, sent),
                        &reference.value_at(field, before),
                    );
                }
                !field.unchanged(parsed.as_ref().unwrap_or(sent), &before[&field.key])
            });
            if changed {
                let label = self.messages.field_label(resource, field);
                let message = self.messages.t("errors.locked", &[("field", &label)]);
                errors.insert(field.key.clone(), message.into());
            }
        }
        if !errors.is_empty() {
            return Err(Failure::Invalid(errors));
        }
        let keys: Vec<&str> = locked.iter().map(|f| f.key.as_str()).collect();
        let mut narrowed = resource.clone();
        for field in &mut narrowed.fields {
            field.readonly |= keys.contains(&field.key.as_str());
        }
        let mut input = input.clone();
        input.retain(|key, _| !keys.contains(&key.as_str()));
        Ok((input, Cow::Owned(narrowed)))
    }

    /// Errors, by field, for the choices in `input` that point at nothing on
    /// offer, or no longer suit what they depend on.
    async fn unsuited(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
        before: Option<&Value>,
    ) -> Result<Map<String, Value>, Failure> {
        let targets = self.target_rows(resource).await;
        let all = &self.active_admin.resources;
        // A choice that depends on a field being changed is checked again,
        // whether or not it was sent.
        let moved = before.map_or_else(Vec::new, |row| resource.moved(input, row));
        let mut checking = input.clone();
        if let Some(row) = before {
            for field in &moved {
                let value = || row[&field.key].clone();
                checking.entry(field.key.clone()).or_insert_with(value);
            }
        }
        // What may stay as it is. A choice that moved has to be made again,
        // except for links the user can't see, which are never dropped.
        let mut held = before.cloned();
        if let (Some(row), Some(held)) = (before, held.as_mut()) {
            for field in &moved {
                let db = &self.ctx.db;
                let unseen = relations::unseen(db, all, field, &targets, row).await?;
                held[&field.key] = match field.link {
                    Some(_) => unseen.into_iter().map(Value::from).collect(),
                    None => Value::Null,
                };
            }
        }
        let held = held.as_ref();
        let mut narrowed = HashMap::new();
        for field in &resource.fields {
            let has_to_suit = field.writable() || moved.iter().any(|f| f.key == field.key);
            if has_to_suit && checking.contains_key(&field.key) {
                let typed;
                let record = if field.depends_on.is_empty() {
                    before
                } else {
                    typed = Resource::chosen_for(field, before, &checking);
                    Some(&typed)
                };
                let condition = resource.offered(field, self.ctx, self.pid, record).await;
                if let Some(condition) = condition {
                    narrowed.insert(field.key.as_str(), condition);
                }
            }
        }
        let mut missing = relations::missing_references(
            &self.ctx.db,
            all,
            resource,
            &checking,
            &relations::Limits {
                rows: &targets,
                narrowed,
            },
            held,
            self.messages,
        )
        .await?;
        missing.extend(
            self.item_reference_errors(resource, input, before, &targets)
                .await?,
        );
        let saving = Choices {
            checking: &checking,
            stored: before,
            held,
            moved: &moved,
        };
        let unoffered = resource.unoffered(self.ctx, self.pid, saving, self.messages);
        missing.extend(unoffered.await);
        Ok(missing)
    }

    /// The same, for dependent choices this user doesn't see but would leave
    /// wrong. The errors name what they changed, not what they can't see.
    async fn unsuited_unseen(
        &self,
        resource: &Resource,
        whole: &Resource,
        input: &Map<String, Value>,
        before: &Value,
    ) -> Result<(), Failure> {
        let Some((narrow, followed)) = resource.unseen_dependents(whole) else {
            return Ok(());
        };
        let wrong = self.unsuited(&narrow, input, Some(before)).await?;
        let mut errors = Map::new();
        for (child, parent) in followed {
            if wrong.contains_key(&child) && input.contains_key(&parent) {
                if let Some(field) = resource.fields.iter().find(|f| f.key == parent) {
                    let label = self.messages.field_label(resource, field);
                    let message = self.messages.t("errors.invalid", &[("field", &label)]);
                    errors.insert(parent, message.into());
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(Failure::Invalid(errors))
        }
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

    /// Validate a submitted record, including what its foreign keys point to.
    /// `before` is the record being changed.
    async fn checked(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
        write: Write,
        before: Option<&Value>,
    ) -> Result<Map<String, Value>, Failure> {
        self.check_type(resource, input)?;
        let offering = before.map_or(Cow::Borrowed(resource), |row| resource.keeping(row));
        let mut input = offering
            .check_input(input, self.messages, write, before)
            .map_err(Failure::Invalid)?;
        let mut missing = self.unsuited(resource, &input, before).await?;
        missing.extend(self.reference_errors(resource, &input, before).await?);
        if !missing.is_empty() {
            return Err(Failure::Invalid(missing));
        }
        if let Some(before) = before {
            let targets = self.target_rows(resource).await;
            let all = &self.active_admin.resources;
            relations::keep_unseen(&self.ctx.db, all, resource, &targets, before, &mut input)
                .await?;
        }
        self.type_links(resource, &mut input);
        resource.store_locations(&mut input);
        resource.store_references(&mut input);
        // The app's rules about the record as a whole, once it makes sense.
        let errors = resource.run_checks(before, &input);
        if !errors.is_empty() {
            return Err(Failure::Invalid(resource.explain(errors, self.messages)));
        }
        Ok(input)
    }

    /// Write the ids chosen for each many-to-many as its target holds them.
    /// One that can't be an id there is left, to be refused as missing.
    fn type_links(&self, resource: &Resource, input: &mut Map<String, Value>) {
        for field in resource.fields.iter().filter(|field| field.link.is_some()) {
            let Some(kind) = field
                .target
                .as_ref()
                .and_then(|target| relations::find(&self.active_admin.resources, &target.resource))
                .map(Resource::id_kind)
            else {
                continue;
            };
            if let Some(Value::Array(ids)) = input.get_mut(&field.key) {
                for id in ids {
                    if let Some(typed) = kind.read(id) {
                        *id = typed.into();
                    }
                }
            }
        }
    }

    /// A string id typed for a new record, or set by a hook, has to be one the
    /// panel can use. A blank one is left for the app to fill in.
    fn check_new_id(
        &self,
        resource: &Resource,
        input: &mut Map<String, Value>,
    ) -> Result<(), Failure> {
        if !resource.repo.key_columns().is_empty() {
            return self.check_new_key(resource, input);
        }
        if resource.id_kind() != IdKind::Text {
            return Ok(());
        }
        let Some(value) = input.get("id") else {
            return Ok(());
        };
        if value.is_null() || value == "" {
            input.remove("id");
            return Ok(());
        }
        let usable = value
            .as_str()
            .is_some_and(|id| Id::text(id).is_some() && !id.chars().any(char::is_control));
        if usable {
            Ok(())
        } else {
            Err(self.id_error(resource, "errors.unusable_id"))
        }
    }

    /// The values of a new composite key have to make an id the panel can use.
    /// One that is left blank is left for the app, or the database, to fill in.
    fn check_new_key(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
    ) -> Result<(), Failure> {
        let key = resource.repo.key_columns();
        let odd = key.iter().find(|column| {
            input
                .get(column.as_str())
                .and_then(Value::as_str)
                .is_some_and(|text| text.chars().any(char::is_control))
        });
        if let Some(column) = odd {
            return Err(self.key_error(resource, column, "errors.unusable_id"));
        }
        // The database would fail on a UUID that isn't one, rather than refuse it.
        let not_uuid = key.iter().find(|column| {
            resource.repo.is_uuid(column)
                && input
                    .get(column.as_str())
                    .is_some_and(|v| !v.is_null() && resource.repo.id_as(column, v).is_none())
        });
        if let Some(column) = not_uuid {
            return Err(self.key_error(resource, column, "errors.invalid"));
        }
        let parts = key_parts(key, input);
        if parts.is_some_and(|parts| Id::from_parts(&parts).is_none()) {
            // Too long: any of them may be the one to shorten.
            return Err(self.key_errors(resource, "errors.unusable_id"));
        }
        Ok(())
    }

    /// The field that edits `column`, and what it's called.
    fn key_field(&self, resource: &Resource, column: &str) -> (String, String) {
        resource
            .fields
            .iter()
            .find(|field| field.column_name() == column)
            .map_or_else(
                || (column.to_string(), column.to_string()),
                |field| {
                    let label = self.messages.field_label(resource, field);
                    (field.key.clone(), label)
                },
            )
    }

    pub(super) fn key_error(&self, resource: &Resource, column: &str, message: &str) -> Failure {
        let (key, label) = self.key_field(resource, column);
        let message = self.messages.t(message, &[("field", &label)]);
        Failure::Invalid(Map::from_iter([(key, message.into())]))
    }

    /// The same complaint under each field of a composite key, naming them all.
    pub(super) fn key_errors(&self, resource: &Resource, message: &str) -> Failure {
        let (keys, labels): (Vec<_>, Vec<_>) = resource
            .repo
            .key_columns()
            .iter()
            .map(|column| self.key_field(resource, column))
            .unzip();
        let message = self.messages.t(message, &[("field", &labels.join(", "))]);
        Failure::Invalid(
            keys.into_iter()
                .map(|key| (key, message.clone().into()))
                .collect(),
        )
    }

    /// A string id stays what it was when the record was created.
    fn check_same_id(
        &self,
        resource: &Resource,
        input: &mut Map<String, Value>,
        before: &Value,
    ) -> Result<(), Failure> {
        // A hook may hand the columns of a composite key back, but not changed.
        for column in resource.repo.key_columns() {
            let changed = input.remove(column).is_some_and(|value| {
                resource.repo.id_as(column, &value) != resource.repo.read_id(column, before)
            });
            if changed {
                return Err(self.key_error(resource, column, "errors.locked"));
            }
        }
        if resource.id_kind() != IdKind::Text {
            return Ok(());
        }
        match input.remove("id") {
            Some(id) if id != before["id"] => Err(self.id_error(resource, "errors.locked")),
            _ => Ok(()),
        }
    }

    pub(super) fn id_error(&self, resource: &Resource, message: &str) -> Failure {
        let label = resource
            .fields
            .iter()
            .find(|field| field.key == "id")
            .map_or_else(
                || "ID".to_string(),
                |field| self.messages.field_label(resource, field),
            );
        let message = self.messages.t(message, &[("field", &label)]);
        Failure::Invalid(Map::from_iter([("id".to_string(), message.into())]))
    }

    fn check_type(&self, resource: &Resource, input: &Map<String, Value>) -> Result<(), Failure> {
        if let Some(kind) = &resource.discriminator {
            if input
                .get(&kind.column)
                .is_some_and(|value| value.as_str() != Some(kind.value.as_str()))
            {
                let message = self
                    .messages
                    .t("errors.discriminator", &[("field", &kind.column)]);
                return Err(Failure::Invalid(
                    [(kind.column.clone(), message.into())]
                        .into_iter()
                        .collect(),
                ));
            }
        }
        Ok(())
    }

    /// Write the links of a just-saved row, and return it with them.
    async fn save_links(
        &self,
        resource: &Resource,
        mut row: Value,
        links: Links<'_>,
    ) -> Result<Value, Failure> {
        if let Some(id) = resource.row_id(&row) {
            for (field, ids) in links {
                let link = field.link.as_ref().ok_or(Failure::NotFound)?;
                link.0.set(&self.ctx.db, id, &ids).await?;
            }
        }
        relations::load_links(&self.ctx.db, resource, std::slice::from_mut(&mut row)).await?;
        Ok(row)
    }
}

/// Whether a record and its links are written in one transaction, so that
/// neither is kept without the other. An app that writes the record itself
/// does so on a connection of its own.
fn saved_together(resource: &Resource, links: &Links<'_>) -> bool {
    links
        .iter()
        .any(|(field, _)| field.link_hooks.configured() || !resource.saves_itself())
}

/// What `input` holds for each column of a composite key, as text. `None`
/// unless it has them all.
fn key_parts(key: &[String], input: &Map<String, Value>) -> Option<Vec<String>> {
    key.iter()
        .map(|column| match input.get(column)? {
            Value::Null => None,
            Value::String(text) => Some(text.clone()),
            other => Some(other.to_string()),
        })
        .collect()
}

/// Pull what was typed into the inputs with no column out of validated input.
fn take_virtual(resource: &Resource, input: &mut Map<String, Value>) -> Map<String, Value> {
    resource
        .fields
        .iter()
        .filter(|field| field.virtual_input)
        .filter_map(|field| Some((field.key.clone(), input.remove(&field.key)?)))
        .collect()
}

/// Pull the many-to-many ids out of validated input: they aren't columns.
fn take_links<'a>(
    resources: &[Resource],
    resource: &'a Resource,
    input: &mut Map<String, Value>,
) -> Links<'a> {
    resource
        .fields
        .iter()
        .filter_map(|field| {
            field.link.as_ref()?;
            let value = input.remove(&field.key)?;
            let target = relations::find(resources, &field.target.as_ref()?.resource)?;
            let kind = target.id_kind();
            let ids = value
                .as_array()?
                .iter()
                .filter_map(|id| kind.read(id))
                .collect();
            Some((field, ids))
        })
        .collect()
}
