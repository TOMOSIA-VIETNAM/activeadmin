use std::collections::HashSet;

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::{resource::Target, Field, Id, Kind, Resource};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Reference {
    #[serde(skip)]
    type_column: String,
    pub(crate) targets: Vec<Target>,
}

impl Reference {
    pub(crate) fn type_key(&self) -> &str {
        &self.type_column
    }

    pub(crate) fn selection<'a>(&'a self, value: &Value) -> Option<(&'a Target, Id)> {
        let kind = value.get("type")?.as_str()?;
        let target = self.targets.iter().find(|target| target.resource == kind)?;
        Some((target, Id::guess(value.get("id")?)?))
    }

    pub(super) fn parse(&self, value: &Value) -> Option<Value> {
        let (target, id) = self.selection(value)?;
        Some(json!({"type": target.resource, "id": id}))
    }

    pub(crate) fn value_at(&self, field: &Field, row: &Value) -> Value {
        // The id stays as the column holds it: nothing is guessed from it.
        let stored = json!({"type": row[&self.type_column], "id": row[&field.key]});
        match self.selection(&stored) {
            Some(_) => stored,
            None => Value::Null,
        }
    }
}

impl Field {
    /// Choose a target resource and a record, stored in a type and ID column.
    /// The type column stores the selected resource name.
    pub fn belongs_to_any(
        (type_column, id_column): (&str, &str),
        targets: &[(&str, &str)],
    ) -> Self {
        let mut field = Self::new(id_column, Kind::BelongsToAny);
        field.reference = Some(Reference {
            type_column: type_column.into(),
            targets: targets
                .iter()
                .map(|(resource, display)| Target {
                    resource: (*resource).into(),
                    display: (*display).into(),
                })
                .collect(),
        });
        field
    }
}

impl Resource {
    /// A submitted reference, with its id as `field`'s column holds it.
    pub(crate) fn typed_reference(&self, field: &Field, mut value: Value) -> Value {
        let kind = self.repo.id_kind(&field.key);
        if let Some(id) = kind.and_then(|kind| kind.read(&value["id"])) {
            value["id"] = id.into();
        }
        value
    }

    pub(crate) fn check_reference_fields(&self) -> Result<(), String> {
        let mut type_columns = HashSet::new();
        for field in &self.fields {
            let Some(reference) = &field.reference else {
                continue;
            };
            let other = &reference.type_column;
            let id = &field.key;
            if field.kind != Kind::BelongsToAny
                || other == id
                || id == "id"
                || !self.repo.is_text(other)
                || self.repo.nullable(other) != self.repo.nullable(id)
                || self.repo.id_kind(id).is_none()
                || !field.stored()
                || field.default.is_some()
                || field.sortable
                || field.searchable
                || field.filterable
                || field.inline_editable
                || field.derivation.is_some()
                || !type_columns.insert(other)
                || self.fields.iter().any(|field| field.column_name() == other)
                || self.title.as_deref() == Some(other)
            {
                return Err(format!("field `{id}`: belongs_to_any needs dedicated type text and ID columns with the same nullability"));
            }
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .any(|field| field.reference.is_some())
        {
            return Err("action input cannot use belongs_to_any".into());
        }
        Ok(())
    }

    pub(crate) fn check_reference_targets(&self, resources: &[Resource]) -> Result<(), String> {
        for field in &self.fields {
            let Some(reference) = &field.reference else {
                continue;
            };
            let mut seen = HashSet::new();
            if reference.targets.is_empty()
                || reference.targets.iter().any(|target| {
                    !seen.insert(&target.resource)
                        || !super::super::relations::find(resources, &target.resource).is_some_and(
                            |other| {
                                !other.singleton
                                    && !other.repo.custom()
                                    && other.repo.is_text(&target.display)
                                    && self.repo.id_kind(&field.key) == other.repo.id_kind("id")
                                    && !other.fields.iter().any(|field| {
                                        field.key == target.display
                                            && matches!(field.kind, Kind::Password | Kind::Hidden)
                                    })
                            },
                        )
                })
            {
                return Err(format!("field `{}`: belongs_to_any needs distinct registered resources with text display columns and matching ID types", field.key));
            }
        }
        Ok(())
    }

    pub(crate) fn store_references(&self, input: &mut Map<String, Value>) {
        for field in &self.fields {
            let Some(reference) = &field.reference else {
                continue;
            };
            let Some(value) = input.remove(&field.key) else {
                continue;
            };
            input.insert(reference.type_column.clone(), value["type"].clone());
            input.insert(field.key.clone(), value["id"].clone());
        }
    }
}
