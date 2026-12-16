use crate::{Field, Kind, Resource};

use super::rich_text;

impl Field {
    /// Add a heading to organize nearby fields.
    /// Its key starts with `heading_` followed by the text in lowercase,
    /// with word separators replaced by underscores.
    pub fn heading(text: &str) -> Self {
        let slug = text
            .split(|character: char| !character.is_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("_")
            .to_lowercase();
        Self::new(&format!("heading_{slug}"), Kind::Heading)
            .label(text)
            .readonly()
    }

    /// Give a heading formatted content, cleaned like rich text.
    #[must_use]
    pub fn heading_html(mut self, html: &str) -> Self {
        self.heading_html = Some(rich_text::clean(html));
        self
    }
}

impl Resource {
    pub(crate) fn check_headings(&self) -> Result<(), String> {
        for field in &self.fields {
            let html = field.heading_html.as_deref();
            if html.is_some_and(|html| {
                field.kind != Kind::Heading || rich_text::plain_text(html).trim().is_empty()
            }) {
                return Err(format!(
                    "field `{}`: `heading_html` needs nonblank text on a heading",
                    field.key
                ));
            }
            if field.kind == Kind::Heading
                && (field.label.trim().is_empty()
                    || field.key == "heading_"
                    || self.repo.nullable(&field.key).is_some()
                    || field.required
                    || field.sortable
                    || field.searchable
                    || field.filterable
                    || field.default.is_some()
                    || field.inline_editable
                    || field.virtual_input
                    || field.component.is_some()
                    || field.look.width.is_some()
                    || field.has_column_look()
                    || field.link_to_record
                    || field.toggleable)
            {
                return Err(format!(
                    "field `{}`: a heading needs a label and only takes display settings",
                    field.key
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.kind == Kind::Heading || field.heading_html.is_some())
        {
            return Err(format!(
                "action field `{}` cannot be a resource heading",
                field.key
            ));
        }
        Ok(())
    }
}
