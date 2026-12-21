use std::borrow::Cow;
use std::collections::HashSet;

use sea_orm::{sea_query::sea_value_to_json_value, ActiveEnum, ColumnType, Value as SqlValue};
use serde::Serialize;
use serde_json::Value;

use crate::{Field, Kind, Resource};

use super::Choice;

#[derive(Clone, Debug, Default)]
pub(crate) struct BooleanMapping {
    yes: Option<Value>,
    no: Option<Value>,
}

impl BooleanMapping {
    fn active(&self) -> bool {
        self.yes.is_some() || self.no.is_some()
    }

    fn stored(&self, checked: bool) -> Value {
        let value = if checked { &self.yes } else { &self.no };
        value.clone().unwrap_or(Value::Bool(checked))
    }

    fn displayed(&self, stored: &Value) -> Option<bool> {
        if stored == &self.stored(true) {
            Some(true)
        } else if stored == &self.stored(false) {
            Some(false)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ModelEnum {
    column: ColumnType,
    variants: Vec<Variant>,
}

#[derive(Clone, Debug)]
struct Variant {
    key: String,
    json: Option<Value>,
    sql: SqlValue,
}

impl Field {
    /// Store the checked state as a text or integer value.
    #[must_use]
    pub fn true_value(mut self, value: impl Into<Value>) -> Self {
        self.boolean_mapping.yes = Some(value.into());
        self
    }

    /// Store the unchecked state as a text or integer value.
    #[must_use]
    pub fn false_value(mut self, value: impl Into<Value>) -> Self {
        self.boolean_mapping.no = Some(value.into());
        self
    }

    /// Draw a distinct indicator when an optional Boolean has no saved value.
    #[must_use]
    pub fn nil_as_indeterminate(mut self) -> Self {
        self.nil_as_indeterminate = true;
        self
    }

    /// Render text as cleaned HTML in the list and Show.
    #[must_use]
    pub fn as_html(mut self) -> Self {
        self.as_html = true;
        self
    }

    /// Give the empty option its own label.
    #[must_use]
    pub fn blank_label(mut self, label: &str) -> Self {
        self.select_blank = Some(true);
        self.select_blank_label = Some(label.into());
        self
    }

    /// Show the option's stored key instead of its label in output.
    #[must_use]
    pub fn display_value(mut self) -> Self {
        self.select_display_value = true;
        self
    }

    /// Build a select from a SeaORM active enum. Its serializer is used when
    /// passing a selected variant to the entity's active model.
    pub fn select_enum<E: ActiveEnum + Serialize>(key: &str) -> Self {
        let mut field = Self::new(key, Kind::Select);
        let variants: Vec<_> = E::iter()
            .map(|variant| {
                let sql = variant.to_value().into();
                let raw = sea_value_to_json_value(&sql);
                let key = raw.as_str().map_or_else(|| raw.to_string(), str::to_owned);
                Variant {
                    key,
                    json: serde_json::to_value(variant).ok(),
                    sql,
                }
            })
            .collect();
        field.options = variants
            .iter()
            .map(|variant| {
                let label = variant
                    .json
                    .as_ref()
                    .and_then(Value::as_str)
                    .unwrap_or(&variant.key);
                Choice::new(&variant.key, super::humanize(label))
            })
            .collect();
        field.model_enum = Some(ModelEnum {
            column: E::db_type().get_column_type().clone(),
            variants,
        });
        field
    }

    pub(crate) fn default_for_form(&self) -> Option<Value> {
        let default = self.default.clone()?;
        Some(self.option_value(&self.storage_value(default)).into_owned())
    }

    pub(crate) fn has_value_mapping(&self) -> bool {
        self.boolean_mapping.active() || self.model_enum.is_some()
    }

    pub(crate) fn option_value<'a>(&self, value: &'a Value) -> Cow<'a, Value> {
        if self.boolean_mapping.active() {
            return Cow::Owned(self.boolean_mapping.displayed(value).into());
        }
        if let Some(model) = &self.model_enum {
            if let Some(variant) = model
                .variants
                .iter()
                .find(|variant| variant.json.as_ref() == Some(value))
            {
                return Cow::Owned(variant.key.clone().into());
            }
        }
        Cow::Borrowed(value)
    }

    pub(super) fn boolean_value(&self, value: &Value) -> Option<bool> {
        value.as_bool().or_else(|| {
            self.boolean_mapping
                .active()
                .then(|| self.boolean_mapping.displayed(value))
                .flatten()
        })
    }

    pub(super) fn select_key<'a>(&'a self, value: &'a Value) -> Option<&'a str> {
        if let Some(model) = &self.model_enum {
            return model
                .variants
                .iter()
                .find(|variant| {
                    value.as_str() == Some(&variant.key) || variant.json.as_ref() == Some(value)
                })
                .map(|variant| variant.key.as_str());
        }
        value.as_str()
    }

    pub(super) fn storage_value(&self, value: Value) -> Value {
        if self.boolean_mapping.active() {
            return self
                .boolean_value(&value)
                .map_or(value, |yes| self.boolean_mapping.stored(yes));
        }
        if let Some(model) = &self.model_enum {
            if let Some(variant) = self
                .select_key(&value)
                .and_then(|key| model.variants.iter().find(|variant| variant.key == key))
            {
                return variant.json.clone().unwrap_or(value);
            }
        }
        value
    }

    pub(crate) fn boolean_filter(&self, checked: bool) -> SqlValue {
        let value = self.boolean_mapping.stored(checked);
        if let Some(text) = value.as_str() {
            text.into()
        } else if let Some(number) = value.as_i64() {
            number.into()
        } else if let Some(number) = value.as_u64() {
            number.into()
        } else {
            checked.into()
        }
    }

    pub(crate) fn select_filter(&self, key: &str) -> SqlValue {
        self.model_enum
            .as_ref()
            .and_then(|model| model.variants.iter().find(|variant| variant.key == key))
            .map_or_else(|| key.into(), |variant| variant.sql.clone())
    }

    pub(crate) fn bad_extended_options(&self, resource: Option<&Resource>) -> Option<&'static str> {
        if let Some(wrong) = self.bad_date_picker() {
            return Some(wrong);
        }
        if self.as_html
            && (self.kind != Kind::Text
                || self.look.protocol.is_some()
                || self.link_to_record
                || resource.is_none())
        {
            return Some("as_html needs a resource text field without a link or protocol");
        }
        let boolean = &self.boolean_mapping;
        if (boolean.active() || self.nil_as_indeterminate) && self.kind != Kind::Boolean {
            return Some("boolean options need a boolean field");
        }
        if boolean.active() {
            let invalid = |resource: &Resource| {
                let yes = boolean.stored(true);
                let no = boolean.stored(false);
                let column = self.column_name();
                let number = |value: &Value| {
                    value
                        .as_i64()
                        .map(i128::from)
                        .or_else(|| value.as_u64().map(i128::from))
                };
                let fits = |value: &Value| {
                    resource
                        .repo
                        .integer_range(column)
                        .zip(number(value))
                        .is_some_and(|((min, max), n)| (min..=max).contains(&n))
                };
                yes == no
                    || self.through.is_some()
                    || self.virtual_input
                    || !(resource.repo.is_text(column)
                        && yes.is_string()
                        && no.is_string()
                        && yes != ""
                        && no != ""
                        || fits(&yes) && fits(&no))
            };
            if resource.is_none_or(invalid) {
                return Some(
                    "true_value and false_value need distinct values of a text or integer column",
                );
            }
        }
        if self.select_blank.is_some() || self.select_display_value || self.model_enum.is_some() {
            if self.kind != Kind::Select {
                return Some("select options need a single select");
            }
            if self.select_blank == Some(true) && self.required {
                return Some("a required select cannot include a blank choice");
            }
            if self
                .select_blank_label
                .as_ref()
                .is_some_and(|label| label.trim().is_empty())
            {
                return Some("a blank choice label cannot be empty");
            }
        }
        if let Some(model) = &self.model_enum {
            let mut keys = HashSet::new();
            if self.source.is_some()
                || self.through.is_some()
                || self.virtual_input
                || model.variants.is_empty()
                || model
                    .variants
                    .iter()
                    .any(|variant| variant.json.is_none() || !keys.insert(&variant.key))
                || resource.is_none_or(|resource| {
                    resource.repo.column_type(self.column_name()) != Some(model.column.clone())
                })
            {
                return Some("select_enum needs a matching model enum column and unique variants");
            }
        }
        None
    }
}

impl Resource {
    pub(crate) fn check_extended_options(&self) -> Result<(), String> {
        for field in &self.fields {
            if let Some(wrong) = field.bad_extended_options(Some(self)) {
                return Err(format!("field `{}`: {wrong}", field.key));
            }
            if field.has_value_mapping()
                || field.date_picker.is_some()
                || field.select_blank.is_some()
            {
                if let Some(default) = &field.default {
                    let nullable = self.repo.nullable(field.column_name()) == Some(true);
                    if field
                        .check_value(
                            Some(default),
                            nullable,
                            self.repo.integer_range(field.column_name()),
                        )
                        .is_err()
                    {
                        return Err(format!("field `{}`: invalid default", field.key));
                    }
                }
            }
        }
        for field in self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .chain(self.fields.iter().flat_map(|field| &field.look.list.fields))
        {
            if let Some(wrong) = field.bad_extended_options(None) {
                return Err(format!("field `{}`: {wrong}", field.key));
            }
        }
        Ok(())
    }
}
