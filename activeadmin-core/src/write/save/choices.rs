//! Checking that what was chosen and typed is allowed.

use std::{borrow::Cow, collections::HashMap};

use serde_json::{Map, Value};

use crate::{
    resource::{relations, Choices, Write},
    write::{Actor, Failure},
    Resource,
};

impl Actor<'_> {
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
    pub(super) async fn unsuited_unseen(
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

    /// Validate a submitted record, including what its foreign keys point to.
    /// `before` is the record being changed.
    pub(super) async fn checked(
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

    pub(super) fn check_type(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
    ) -> Result<(), Failure> {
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
}
