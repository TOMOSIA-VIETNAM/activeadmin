//! Reading the input and checking it into what will be written.

use std::borrow::Cow;

use serde_json::{Map, Value};

use super::{take_links, take_virtual, New, Planned, UpdateScope};
use crate::{
    resource::{relations, Write},
    write::{through::drop_through, Actor, Failure},
    Action, Field, Kind, Resource,
};

impl<'a> Actor<'a> {
    pub(super) async fn plan_create(
        &self,
        name: &str,
        sent: &Map<String, Value>,
        pending_parent: Option<&str>,
        leaving: &[Value],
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
        self.check_unique(whole, &input, None, leaving).await?;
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

    /// Check an edit of record `id` and work out what to write, without
    /// writing anything.
    pub(super) async fn plan_update(
        &self,
        name: &str,
        id: &str,
        sent: &Map<String, Value>,
        write: Write,
        scope: Option<UpdateScope<'_>>,
        leaving: &[Value],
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
        self.check_unique(whole, &input, Some((id, &before)), leaving)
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

    /// Refuse to change what's locked on this record, and go on without those
    /// fields. Sending one back as it is does no harm.
    pub(super) fn unlocked<'r>(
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
}
