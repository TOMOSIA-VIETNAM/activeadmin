use serde::Serialize;

use crate::{Field, Resource};

/// Horizontal alignment of a column on the Index table.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Field {
    /// Set the horizontal alignment of the Index header and cells.
    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }

    /// Add CSS classes to the Index header and cells.
    #[must_use]
    pub fn index_class(mut self, classes: &str) -> Self {
        self.index_class = Some(classes.trim().to_string());
        self
    }

    /// Add a `data-column-*` attribute to the Index header and cells.
    /// The name is the lowercase, hyphenated part after the prefix.
    #[must_use]
    pub fn index_data(mut self, name: &str, value: &str) -> Self {
        self.index_data.insert(name.to_string(), value.to_string());
        self
    }

    pub(crate) fn has_column_look(&self) -> bool {
        self.align.is_some() || self.index_class.is_some() || !self.index_data.is_empty()
    }
}

impl Resource {
    pub(crate) fn check_column_looks(&self) -> Result<(), String> {
        for field in self.fields.iter().filter(|field| field.has_column_look()) {
            if self.singleton || !field.on_index || field.virtual_input {
                return Err(format!(
                    "field `{}`: column customization needs an index column",
                    field.key
                ));
            }
            if field.index_class.as_ref().is_some_and(|classes| {
                classes.is_empty()
                    || classes
                        .chars()
                        .any(|c| c.is_control() && !c.is_ascii_whitespace())
            }) {
                return Err(format!(
                    "field `{}`: `index_class` needs nonblank classes",
                    field.key
                ));
            }
            if let Some(name) = field.index_data.keys().find(|name| !valid_data_name(name)) {
                return Err(format!(
                    "field `{}`: invalid `index_data` name `{name}`",
                    field.key
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.has_column_look())
        {
            return Err(format!(
                "action field `{}` has no index column to customize",
                field.key
            ));
        }
        Ok(())
    }
}

fn valid_data_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}
