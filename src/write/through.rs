//! `Field::through`: a column of the record another field points at, read and
//! written on behalf of a user.
//!
//! Reading fetches a whole page at once. Writing changes the other record the
//! way its own resource would, checks, hooks and history included, and saves
//! both together or neither (see [`Actor::update`]).

use std::{borrow::Cow, collections::HashMap};

use sea_orm::DbErr;
use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{
    resource::{relations, Through},
    Action, Field, Id, Resource,
};

/// What a save asks to change on the record a `through` field follows.
pub(super) struct Edit {
    /// The other resource.
    pub resource: String,
    pub id: Id,
    /// The new values, by its columns.
    pub values: Map<String, Value>,
    /// The fields asking for them: `(key, column)`.
    pub fields: Vec<(String, String)>,
}

impl Actor<'_> {
    /// The resource a `belongs_to` field of `resource` points at.
    fn followed(&self, resource: &Resource, through: &Through) -> Option<&Resource> {
        let target = resource
            .fields
            .iter()
            .find(|f| f.key == through.key)?
            .target
            .as_ref()?;
        relations::find(&self.station.resources, &target.resource)
    }

    /// `resource` without the `through` fields this user may not have: those of
    /// a resource they may not read, or a column of it they may not see. The
    /// rest can only be edited by one who may edit the other resource.
    pub(crate) async fn with_through<'r>(&self, resource: Cow<'r, Resource>) -> Cow<'r, Resource> {
        let mut denied = Vec::new();
        let mut locked = Vec::new();
        for field in &resource.fields {
            let Some(through) = &field.through else {
                continue;
            };
            let key = field.key.clone();
            let Some(linked) = self.followed(&resource, through) else {
                denied.push(key);
                continue;
            };
            let sees = linked.for_user(self.ctx, self.pid).await;
            if !self.may(linked, Action::Read).await
                || !sees.fields.iter().any(|f| f.key == through.column)
            {
                denied.push(key);
            } else if !field.readonly && !self.may(linked, Action::Update).await {
                locked.push(key);
            }
        }
        if denied.is_empty() && locked.is_empty() {
            return resource;
        }
        let mut theirs = resource.into_owned();
        theirs.fields.retain(|f| !denied.contains(&f.key));
        for field in &mut theirs.fields {
            field.readonly |= locked.contains(&field.key);
        }
        Cow::Owned(theirs)
    }

    /// Put each row's values of other records in it.
    pub(crate) async fn load_through(
        &self,
        resource: &Resource,
        rows: &mut [Value],
    ) -> Result<(), DbErr> {
        for field in &resource.fields {
            let Some(through) = &field.through else {
                continue;
            };
            let Some(linked) = self.followed(resource, through) else {
                continue;
            };
            let mut ids: Vec<Id> = rows
                .iter()
                .filter_map(|row| Id::from_json(&row[&through.key]))
                .collect();
            ids.sort_unstable();
            ids.dedup();
            if ids.is_empty() {
                continue;
            }
            // What the user may reach there, without what's in its trash.
            let reach = self.rows(linked).await;
            let among = linked.listed(linked.live(&reach));
            let limit = ids.len() as u64;
            let found: HashMap<Id, Value> = linked
                .repo
                .pick(&self.ctx.db, Some(ids), limit, &among)
                .await?
                .into_iter()
                .filter_map(|row| Some((Id::from_json(&row["id"])?, row[&through.column].clone())))
                .collect();
            for row in rows.iter_mut() {
                let value = Id::from_json(&row[&through.key]).and_then(|id| found.get(&id));
                row[&field.key] = value.cloned().unwrap_or(Value::Null);
            }
        }
        Ok(())
    }

    /// Take the values of other records out of validated `input`, which has
    /// them under fields of `resource` that aren't columns of its table, and
    /// say what to change where. Only what `sent` named and differs from
    /// `before`, as read with [`Actor::load_through`], counts: a form sends
    /// everything back.
    pub(super) fn take_through(
        &self,
        resource: &Resource,
        sent: &Map<String, Value>,
        input: &mut Map<String, Value>,
        before: &Value,
    ) -> Result<Vec<Edit>, Failure> {
        let mut edits: Vec<Edit> = Vec::new();
        let mut errors = Map::new();
        for field in resource.fields.iter().filter(|f| f.through.is_some()) {
            let Some(through) = &field.through else {
                continue;
            };
            let value = input.remove(&field.key);
            let (Some(value), Some(asked)) = (value, sent.get(&field.key)) else {
                continue;
            };
            let parsed = field.parsed(asked);
            if field.unchanged(parsed.as_ref().unwrap_or(asked), &before[&field.key]) {
                continue;
            }
            let label = |field: &Field| self.messages.field_label(resource, field);
            let follows = resource.fields.iter().find(|f| f.key == through.key);
            let link = follows.map(label).unwrap_or_default();
            let name = label(field);
            let words = [("field", name.as_str()), ("link", link.as_str())];
            // Which record it means would depend on the order things happen in.
            let moves = input
                .get(&through.key)
                .is_some_and(|new| Id::from_json(new) != Id::from_json(&before[&through.key]));
            if moves {
                errors.insert(
                    field.key.clone(),
                    self.messages.t("errors.through_moved", &words).into(),
                );
                continue;
            }
            let Some(id) = Id::from_json(&before[&through.key]) else {
                errors.insert(
                    field.key.clone(),
                    self.messages.t("errors.through_unavailable", &words).into(),
                );
                continue;
            };
            let Some(linked) = self.followed(resource, through) else {
                continue;
            };
            let at = match edits
                .iter()
                .position(|e| e.resource == linked.name && e.id == id)
            {
                Some(at) => at,
                None => {
                    edits.push(Edit {
                        resource: linked.name.clone(),
                        id,
                        values: Map::new(),
                        fields: Vec::new(),
                    });
                    edits.len() - 1
                }
            };
            edits[at].values.insert(through.column.clone(), value);
            edits[at]
                .fields
                .push((field.key.clone(), through.column.clone()));
        }
        if errors.is_empty() {
            Ok(edits)
        } else {
            Err(Failure::Invalid(errors))
        }
    }

    /// What went wrong changing the other record, as it concerns the fields
    /// that asked for it.
    pub(super) fn through_failure(
        &self,
        resource: &Resource,
        edit: &Edit,
        failure: Failure,
    ) -> Failure {
        let first = |why: &str| {
            let key = edit.fields.first().map(|(key, _)| key.clone());
            let field = key.and_then(|k| resource.fields.iter().find(|f| f.key == k));
            let label = field.map_or_else(String::new, |f| self.messages.field_label(resource, f));
            let through = field.and_then(|f| f.through.as_ref());
            let link = through
                .and_then(|t| resource.fields.iter().find(|f| f.key == t.key))
                .map_or_else(String::new, |f| self.messages.field_label(resource, f));
            let words = [("field", label.as_str()), ("link", link.as_str())];
            let message = self.messages.t(why, &words);
            Failure::Invalid(
                edit.fields
                    .iter()
                    .take(1)
                    .map(|(key, _)| (key.clone(), message.clone().into()))
                    .collect(),
            )
        };
        match failure {
            Failure::Invalid(errors) => Failure::Invalid(
                errors
                    .into_iter()
                    .map(|(column, message)| {
                        let key = edit
                            .fields
                            .iter()
                            .find(|(_, c)| *c == column)
                            .map_or(column, |(key, _)| key.clone());
                        (key, message)
                    })
                    .collect(),
            ),
            Failure::NotAllowed
            | Failure::NotFound
            | Failure::RecordNotAllowed
            | Failure::OutsideRows => first("errors.through_unavailable"),
            other => other,
        }
    }
}

/// Forget the values of other records in `input`, where there's no record yet
/// to have followed them.
pub(super) fn drop_through(resource: &Resource, input: &mut Map<String, Value>) {
    for field in resource.fields.iter().filter(|f| f.through.is_some()) {
        input.remove(&field.key);
    }
}
