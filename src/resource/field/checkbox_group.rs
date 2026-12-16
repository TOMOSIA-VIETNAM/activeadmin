use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::{Field, Kind};

use super::Choice;

/// A choice in a checkbox list, with optional supporting content.
#[derive(Clone, Debug)]
pub struct CheckboxOption {
    key: String,
    label: String,
    detail: Detail,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Detail {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CheckboxList {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    searchable: bool,
    pub(crate) details: BTreeMap<String, Detail>,
}

impl CheckboxOption {
    pub fn new(key: &str, label: &str) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            detail: Detail::default(),
        }
    }

    #[must_use]
    pub fn description(mut self, text: &str) -> Self {
        self.detail.description = Some(text.into());
        self
    }

    #[must_use]
    pub fn image(mut self, url: &str) -> Self {
        self.detail.image = Some(url.trim().into());
        self
    }
}

impl Field {
    /// Edit named booleans stored together in a JSON object.
    pub fn boolean_group(key: &str, options: &[(&str, &str)]) -> Self {
        let mut field = Self::new(key, Kind::BooleanGroup);
        field.options = options
            .iter()
            .map(|&(key, label)| Choice::new(key, label))
            .collect();
        field
    }

    /// Pick several labeled options, storing their keys in a JSON array.
    pub fn checkbox_list(key: &str, options: &[CheckboxOption]) -> Self {
        let mut field = Self::new(key, Kind::CheckboxList);
        field.options = options
            .iter()
            .map(|o| Choice::new(&o.key, &o.label))
            .collect();
        field.look.checkbox_list = Some(CheckboxList {
            details: options
                .iter()
                .map(|o| (o.key.clone(), o.detail.clone()))
                .collect(),
            searchable: false,
        });
        field
    }

    /// Add a search input to a checkbox list.
    #[must_use]
    pub fn inline_search(mut self) -> Self {
        self.look
            .checkbox_list
            .get_or_insert_with(CheckboxList::default)
            .searchable = true;
        self
    }

    pub(crate) fn coerce_boolean_group(
        &self,
        supplied: Option<&Value>,
    ) -> Result<Value, &'static str> {
        let known = |key: &str| self.options.iter().any(|option| option.value == key);
        let mut checked = HashSet::new();
        match supplied {
            None | Some(Value::Null) => {}
            Some(Value::Object(entries)) => {
                for (key, value) in entries {
                    let yes = value
                        .as_bool()
                        .filter(|_| known(key))
                        .ok_or("errors.checkbox_choice")?;
                    if yes {
                        checked.insert(key.as_str());
                    }
                }
            }
            Some(Value::Array(entries)) => {
                for value in entries {
                    let key = value
                        .as_str()
                        .filter(|key| known(key))
                        .ok_or("errors.checkbox_choice")?;
                    checked.insert(key);
                }
            }
            _ => return Err("errors.checkbox_choice"),
        }
        if self.required && checked.is_empty() {
            return Err("errors.required");
        }
        Ok(self
            .options
            .iter()
            .map(|option| {
                (
                    option.value.clone(),
                    Value::Bool(checked.contains(option.value.as_str())),
                )
            })
            .collect::<Map<_, _>>()
            .into())
    }

    pub(crate) fn bad_checkbox_group(&self) -> Option<&'static str> {
        if self.look.checkbox_list.is_some() && self.kind != Kind::CheckboxList {
            return Some("`inline_search` requires a `checkbox_list`");
        }
        if !matches!(self.kind, Kind::BooleanGroup | Kind::CheckboxList) {
            return None;
        }
        let mut keys = HashSet::new();
        if self.options.is_empty()
            || self.options.iter().any(|option| {
                option.value.trim().is_empty()
                    || option.value.trim() != option.value
                    || option.label.trim().is_empty()
                    || !keys.insert(&option.value)
            })
        {
            return Some(
                "checkbox groups and lists need nonblank labels and unique nonblank option keys",
            );
        }
        if self.sortable {
            return Some("checkbox groups and lists cannot be `sortable`");
        }
        if let Some(list) = &self.look.checkbox_list {
            if list
                .details
                .values()
                .filter_map(|detail| detail.image.as_ref())
                .any(|url| Self::image_url(&url.as_str().into()).is_none())
            {
                return Some("checkbox list images need HTTP or HTTPS URLs");
            }
        }
        if self.default.as_ref().is_some_and(|value| {
            let result = if self.kind == Kind::BooleanGroup {
                self.coerce_boolean_group(Some(value))
            } else {
                self.coerce_choices(Some(value), true)
            };
            result.is_err()
        }) {
            return Some("checkbox group or list has an invalid default");
        }
        None
    }
}
