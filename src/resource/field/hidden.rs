use sea_orm::prelude::Uuid;
use serde_json::Value;

use crate::{Field, Kind, Resource};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HiddenValue {
    Text,
    Integer,
    Boolean,
    Uuid,
}

impl HiddenValue {
    pub(super) fn accept(self, value: &Value) -> Option<Value> {
        match self {
            Self::Text => value.as_str().map(Value::from),
            Self::Integer => match value {
                Value::Number(number) if number.is_i64() || number.is_u64() => Some(value.clone()),
                Value::String(text) => text
                    .trim()
                    .parse::<i64>()
                    .map(Value::from)
                    .ok()
                    .or_else(|| text.trim().parse::<u64>().ok().map(Value::from)),
                _ => None,
            },
            Self::Boolean => value
                .as_bool()
                .or_else(|| value.as_str()?.parse().ok())
                .map(Value::from),
            Self::Uuid => Uuid::parse_str(value.as_str()?)
                .ok()
                .map(|id| id.to_string().into()),
        }
    }
}

impl Field {
    /// Submit a stored value through a hidden New/Edit input. Supports text,
    /// integers, booleans and UUIDs. Use a save hook for values that must be
    /// assigned by the server.
    pub fn hidden(key: &str) -> Self {
        Self::new(key, Kind::Hidden).hide_on_index().hide_on_show()
    }
}

impl Resource {
    pub(crate) fn check_hidden_inputs(&self) -> Result<(), String> {
        for field in self
            .fields
            .iter()
            .filter(|field| field.kind == Kind::Hidden)
        {
            if field.key == "id" || self.title.as_deref() == Some(&field.key) {
                return Err(format!(
                    "field `{}`: a record identifier or title cannot be a hidden input",
                    field.key
                ));
            }
            if field.hidden_value.is_none()
                || !field.writable()
                || field.virtual_input
                || field.on_index
                || field.on_show
                || field.on_preview
                || field.sortable
                || field.searchable
                || field.filterable
                || field.component.is_some()
                || field.derivation.is_some()
            {
                return Err(format!(
                    "field `{}`: a hidden input needs a writable text, integer, boolean or UUID column and belongs on the form",
                    field.key
                ));
            }
            if let Some(default) = &field.default {
                let parsed = field.parse_input(None, Some(default));
                if field
                    .check_value(
                        parsed.as_ref().or(Some(default)),
                        self.repo.nullable(&field.key) == Some(true),
                        self.repo.integer_range(&field.key),
                    )
                    .is_err()
                {
                    return Err(format!(
                        "field `{}`: invalid hidden input default",
                        field.key
                    ));
                }
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.kind == Kind::Hidden)
        {
            return Err(format!(
                "action field `{}` cannot be a hidden record input",
                field.key
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hidden_inputs_accept_the_column_scalar_without_coercing_objects() {
        assert_eq!(
            HiddenValue::Text.accept(&json!("test")),
            Some(json!("test"))
        );
        assert_eq!(
            HiddenValue::Boolean.accept(&json!("false")),
            Some(json!(false))
        );
        assert_eq!(HiddenValue::Integer.accept(&json!({"value": 1})), None);
        assert_eq!(HiddenValue::Uuid.accept(&json!("not-a-uuid")), None);
        let id = json!("f832981c-0bca-4f6f-b1a0-4dd359e3bb67");
        assert_eq!(HiddenValue::Uuid.accept(&id), Some(id));
    }
}
