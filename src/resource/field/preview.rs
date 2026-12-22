use crate::{Field, Kind, Resource};

impl Field {
    /// A list control that opens a record's preview. Mark the values to
    /// include with [`Field::show_on_preview`].
    pub fn preview() -> Self {
        Self::new("preview", Kind::Preview)
            .label("")
            .readonly()
            .hide_on_show()
            .hide_on_form()
    }

    /// Include this value in the record's preview. Other views keep their
    /// own visibility settings.
    #[must_use]
    pub fn show_on_preview(mut self) -> Self {
        self.on_preview = true;
        self
    }

    pub(crate) fn only_on_preview(&self) -> bool {
        self.on_preview && !(self.on_index || self.on_show || self.on_form)
    }
}

impl Resource {
    /// Show these declared fields on demand below a row in the resource list.
    #[must_use]
    pub fn expand_row(mut self, fields: &[&str]) -> Self {
        self.expanded_fields = fields.iter().map(|key| (*key).to_owned()).collect();
        self
    }

    pub(crate) fn has_expanded_fields(&self) -> bool {
        self.fields
            .iter()
            .any(|field| self.expanded_fields.contains(&field.key))
    }

    pub(crate) fn expansion_only(&self, field: &Field) -> bool {
        self.expanded_fields.contains(&field.key)
            && !(field.on_index || field.on_show || field.on_form)
    }

    pub(crate) fn check_preview(&self) -> Result<(), String> {
        if self.misplaced_expansion {
            return Err("`expandable_on_index` must follow a has_many once".into());
        }
        if self.singleton
            && (!self.expanded_fields.is_empty()
                || self
                    .has_many
                    .iter()
                    .any(|relation| relation.expandable_on_index))
        {
            return Err("a singleton has no index for row expansion".into());
        }
        for (index, key) in self.expanded_fields.iter().enumerate() {
            if self.expanded_fields[..index].contains(key) {
                return Err(format!("`expand_row` lists field `{key}` twice"));
            }
            if !self.fields.iter().any(|field| {
                &field.key == key
                    && !matches!(
                        field.kind,
                        Kind::Hidden | Kind::Password | Kind::Heading | Kind::Preview
                    )
                    && !field.virtual_input
            }) {
                return Err(format!(
                    "`expand_row` needs a declared readable field `{key}`"
                ));
            }
        }
        let trigger = self.fields.iter().find(|field| field.kind == Kind::Preview);
        let has_fields = self.fields.iter().any(|field| field.on_preview);
        if !has_fields && trigger.is_some() {
            return Err("`preview` needs a field with `show_on_preview`".into());
        }
        if has_fields && trigger.is_none() {
            return Err("`show_on_preview` needs a `Field::preview()` control".into());
        }
        for field in &self.fields {
            if field.on_preview
                && (matches!(field.kind, Kind::Preview | Kind::Password) || field.virtual_input)
            {
                return Err(format!("field `{}` can't use `show_on_preview`", field.key));
            }
        }
        if let Some(field) = trigger {
            if self.singleton {
                return Err("a singleton has no list for a record preview".into());
            }
            if self.title.as_deref() == Some(field.key.as_str())
                || self.sort.iter().any(|(key, _)| key == &field.key)
            {
                return Err("`preview` cannot be the title or default sort column".into());
            }
            if !field.on_index
                || field.on_show
                || field.on_form
                || !field.readonly
                || field.sortable
                || field.searchable
                || field.required
                || field.default.is_some()
                || field.component.is_some()
                || field.hide_if_blank
            {
                return Err("`preview` is a list control and has no value to configure".into());
            }
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .any(|field| field.on_preview || field.kind == Kind::Preview)
        {
            return Err("a preview belongs to a resource, outside its action form fields".into());
        }
        Ok(())
    }
}
