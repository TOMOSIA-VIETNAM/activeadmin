use serde_json::Value;

use crate::{Field, Kind, Resource};

use super::Target;

impl Field {
    /// Link to a record in the named resource, whose id is computed from the row.
    /// The target resource's title supplies the link text.
    pub fn record_link<F>(key: &str, resource: &str, resolve: F) -> Self
    where
        F: Fn(&Value) -> Value + Send + Sync + 'static,
    {
        let mut field = Self::computed(key, resolve);
        field.kind = Kind::RecordLink;
        field.target = Some(Target {
            resource: resource.to_string(),
            display: "id".to_string(),
        });
        field
    }

    /// Open a record link in a new tab.
    #[must_use]
    pub fn open_in_new_tab(mut self) -> Self {
        self.open_in_new_tab = true;
        self
    }
}

impl Resource {
    pub(crate) fn check_record_links(&self) -> Result<(), String> {
        for field in &self.fields {
            if field.open_in_new_tab && field.kind != Kind::RecordLink {
                return Err(format!(
                    "field `{}`: `open_in_new_tab` needs a record link",
                    field.key
                ));
            }
            if field.kind == Kind::RecordLink
                && (field.key.trim().is_empty()
                    || field.key.starts_with('_')
                    || self.repo.nullable(&field.key).is_some()
                    || field.required
                    || field.sortable
                    || field.searchable
                    || field.filterable
                    || field.default.is_some()
                    || field.inline_editable
                    || field.virtual_input
                    || field.link_to_record)
            {
                return Err(format!(
                    "field `{}`: a record link needs its own key and is read-only",
                    field.key
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.kind == Kind::RecordLink || field.open_in_new_tab)
        {
            return Err(format!(
                "action field `{}` cannot be a record link",
                field.key
            ));
        }
        Ok(())
    }
}
