//! Ids of records, and the errors about them and about composite keys.

use serde_json::{Map, Value};

use crate::{
    id::IdKind,
    write::{Actor, Failure},
    Id, Resource,
};

impl Actor<'_> {
    /// A string id typed for a new record, or set by a hook, has to be one the
    /// panel can use. A blank one is left for the app to fill in.
    pub(super) fn check_new_id(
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

    pub(in crate::write) fn key_error(
        &self,
        resource: &Resource,
        column: &str,
        message: &str,
    ) -> Failure {
        let (key, label) = self.key_field(resource, column);
        let message = self.messages.t(message, &[("field", &label)]);
        Failure::Invalid(Map::from_iter([(key, message.into())]))
    }

    /// The same complaint under each field of a composite key, naming them all.
    pub(in crate::write) fn key_errors(&self, resource: &Resource, message: &str) -> Failure {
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
    pub(super) fn check_same_id(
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

    pub(in crate::write) fn id_error(&self, resource: &Resource, message: &str) -> Failure {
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
