use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;

use crate::{Field, Kind, Resource};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ArrayTable {
    pub(crate) columns: Vec<Column>,
    rows_per_page: usize,
}

impl Default for ArrayTable {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            rows_per_page: 10,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Column {
    pub(crate) key: String,
    pub(crate) label: String,
}

impl Field {
    /// Show a table of objects supplied by a function of the record.
    /// A computed array is read-only. Use `array_columns` to select its columns.
    pub fn array<F>(key: &str, rows: F) -> Self
    where
        F: Fn(&Value) -> Value + Send + Sync + 'static,
    {
        let mut field = Self::computed(key, rows);
        field.kind = Kind::Array;
        field.array = Some(ArrayTable::default());
        field
    }

    /// Edit and display an array of objects held in a JSON column.
    pub fn array_column(key: &str) -> Self {
        let mut field = Self::new(key, Kind::Array);
        field.array = Some(ArrayTable::default());
        field
    }

    /// Pick the table columns and their labels. By default every key is shown.
    #[must_use]
    pub fn array_columns(mut self, columns: &[(&str, &str)]) -> Self {
        self.array.get_or_insert_with(ArrayTable::default).columns = columns
            .iter()
            .map(|(key, label)| Column {
                key: (*key).into(),
                label: (*label).into(),
            })
            .collect();
        self
    }

    /// Choose how many array rows the panel displays at once, from 1 to 100.
    #[must_use]
    pub fn array_page_size(mut self, size: usize) -> Self {
        self.array
            .get_or_insert_with(ArrayTable::default)
            .rows_per_page = size;
        self
    }

    pub(crate) fn present_array(&self, value: Value) -> Value {
        let Value::Array(mut rows) = value else {
            return Value::Array(Vec::new());
        };
        if !rows.iter().all(Value::is_object) {
            return Value::Array(Vec::new());
        }
        if let Some(table) = self
            .array
            .as_ref()
            .filter(|table| !table.columns.is_empty())
        {
            for row in &mut rows {
                if let Some(object) = row.as_object_mut() {
                    object.retain(|key, _| table.columns.iter().any(|column| column.key == *key));
                }
            }
        }
        Value::Array(rows)
    }
}

impl Resource {
    pub(crate) fn check_arrays(&self) -> Result<(), String> {
        for field in &self.fields {
            let Some(table) = &field.array else {
                continue;
            };
            let wrong = |why| Err(format!("field `{}`: {why}", field.key));
            if field.kind != Kind::Array {
                return wrong("array table options need an array field");
            }
            if !(1..=100).contains(&table.rows_per_page) {
                return wrong("`array_page_size` must be between 1 and 100");
            }
            let mut keys = HashSet::new();
            if table.columns.iter().any(|column| {
                column.key.trim().is_empty()
                    || column.label.trim().is_empty()
                    || !keys.insert(&column.key)
            }) {
                return wrong("`array_columns` needs distinct nonblank keys and nonblank labels");
            }
            let computed = field.compute.is_some();
            if field.key.trim().is_empty()
                || field.key.starts_with('_')
                || field.key == "id"
                || field.virtual_input
                || field.through.is_some()
                || field.column.is_some()
                || field.sortable
                || field.searchable
                || field.filterable
                || field.inline_editable
                || field.derivation.is_some()
                || (computed
                    && (!field.readonly
                        || field.default.is_some()
                        || self.repo.nullable(&field.key).is_some()))
                || (!computed && !self.repo.is_json(&field.key))
            {
                return wrong("an array needs its own computed key or a JSON column");
            }
            if let Some(default) = &field.default {
                if field
                    .check_value(
                        Some(default),
                        self.repo.nullable(&field.key) == Some(true),
                        None,
                    )
                    .is_err()
                {
                    return wrong("invalid default array");
                }
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.array.is_some())
        {
            return Err(format!(
                "action field `{}` cannot use a resource array",
                field.key
            ));
        }
        Ok(())
    }
}

fn objects(value: &Value) -> Option<&Vec<Value>> {
    value
        .as_array()
        .filter(|items| items.iter().all(Value::is_object))
}

pub(super) fn checked(value: &Value) -> Option<Value> {
    if let Some(text) = value.as_str() {
        let parsed = serde_json::from_str(text).ok()?;
        objects(&parsed)?;
        Some(parsed)
    } else {
        objects(value)?;
        Some(value.clone())
    }
}

pub(crate) fn words(field: &Field, value: &Value) -> String {
    let Some(rows) = objects(value) else {
        return String::new();
    };
    let columns = field
        .array
        .as_ref()
        .map(|table| table.columns.as_slice())
        .unwrap_or_default();
    rows.iter()
        .filter_map(Value::as_object)
        .map(|row| {
            let text = |label: &str, value: &Value| {
                format!(
                    "{label}={}",
                    match value {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    }
                )
            };
            let cells = if columns.is_empty() {
                row.iter()
                    .map(|(key, value)| text(key, value))
                    .collect::<Vec<_>>()
            } else {
                columns
                    .iter()
                    .filter_map(|column| Some(text(&column.label, row.get(&column.key)?)))
                    .collect()
            };
            cells.join(", ")
        })
        .collect::<Vec<_>>()
        .join("; ")
}
