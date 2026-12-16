use serde_json::Value;

use crate::{Field, Resource};

impl Field {
    /// Let blank text and JSON null clear this optional database column.
    #[must_use]
    pub fn nullable(mut self) -> Self {
        self.null_values.get_or_insert_with(Vec::new);
        self
    }

    /// Enable `nullable` and recognize additional exact strings as null.
    #[must_use]
    pub fn null_values(mut self, values: &[&str]) -> Self {
        self.null_values = Some(values.iter().map(|value| (*value).to_string()).collect());
        self
    }

    pub(crate) fn clears_value(&self, value: &Value) -> bool {
        self.null_values.as_ref().is_some_and(|values| {
            value.is_null()
                || value.as_str().is_some_and(|text| {
                    text.trim().is_empty() || values.iter().any(|marker| marker == text)
                })
        })
    }
}

impl Resource {
    pub(crate) fn check_null_values(&self) -> Result<(), String> {
        for field in &self.fields {
            let Some(values) = &field.null_values else {
                continue;
            };
            if !field.stored()
                || !field.writable()
                || field.required
                || !field.translations.is_empty()
                || !field.kind.allows_null_values()
                || self.repo.nullable(&field.key) != Some(true)
            {
                return Err(format!(
                    "field `{}`: `nullable` and `null_values` need an optional editable value in a nullable column of this resource",
                    field.key
                ));
            }
            if values
                .iter()
                .enumerate()
                .any(|(index, value)| values[..index].contains(value))
            {
                return Err(format!(
                    "field `{}`: `null_values` contains duplicate strings",
                    field.key
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.null_values.is_some())
        {
            return Err(format!(
                "action field `{}` has no column for `nullable` or `null_values`",
                field.key
            ));
        }
        Ok(())
    }
}
