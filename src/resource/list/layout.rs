use serde::Serialize;

use crate::{Field, Resource};

/// The smallest viewport that shows a column in the list table.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Breakpoint {
    /// 640px with standard browser font settings.
    Sm,
    /// 768px with standard browser font settings.
    Md,
    /// 1024px with standard browser font settings.
    Lg,
    /// 1280px with standard browser font settings.
    Xl,
    /// 1536px with standard browser font settings.
    TwoXl,
}

impl Field {
    /// Show this column in the list table from this viewport size up.
    /// Card fields are chosen separately with [`Resource::mobile_card`].
    #[must_use]
    pub fn visible_from(mut self, breakpoint: Breakpoint) -> Self {
        self.visible_from = Some(breakpoint);
        self
    }
}

impl Resource {
    /// Below 640px, show each record as a card with these list fields, in order.
    /// Give at least one distinct key of a field shown on the index.
    #[must_use]
    pub fn mobile_card(mut self, fields: &[&str]) -> Self {
        self.mobile_card = Some(fields.iter().map(|key| (*key).to_string()).collect());
        self
    }

    /// Use the fields left after applying this user's permissions.
    pub(crate) fn mobile_card_fields(&self) -> Option<Vec<&str>> {
        self.mobile_card.as_ref().map(|keys| {
            keys.iter()
                .filter(|key| self.fields.iter().any(|f| &f.key == *key && f.on_index))
                .map(String::as_str)
                .collect()
        })
    }

    pub(crate) fn check_list_layout(&self) -> Result<(), String> {
        if let Some(field) = self
            .fields
            .iter()
            .find(|f| f.visible_from.is_some() && !f.on_index)
            .or_else(|| {
                self.actions
                    .iter()
                    .flat_map(|a| &a.fields)
                    .find(|f| f.visible_from.is_some())
            })
        {
            return Err(format!(
                "field `{}` needs to be a list column to use `visible_from`",
                field.key
            ));
        }
        let Some(keys) = &self.mobile_card else {
            return Ok(());
        };
        if keys.is_empty() {
            return Err("`mobile_card` needs at least one list field".to_string());
        }
        for (at, key) in keys.iter().enumerate() {
            if !self.fields.iter().any(|f| &f.key == key && f.on_index) {
                return Err(format!("`mobile_card` field `{key}` is not a list column"));
            }
            if keys[..at].contains(key) {
                return Err(format!("`mobile_card` lists field `{key}` twice"));
            }
        }
        Ok(())
    }
}
