//! Grouping a record's fields on its page and form.

use serde::Serialize;

use super::{Field, Resource};

/// A named group of fields.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Section {
    pub label: String,
    /// Behind a tab, rather than always shown.
    pub tab: bool,
    /// Beside the other fields, in a narrow column of its own. It has no
    /// label.
    pub side: bool,
}

impl Resource {
    /// Add a section menu to record pages and forms. It jumps to visible panels
    /// and tabs, and on the record page it also links to related lists.
    #[must_use]
    pub fn section_nav(mut self) -> Self {
        self.section_nav = true;
        self
    }

    /// Add fields under their own heading, on a record's page and in its form.
    ///
    /// ```ignore
    /// .field(Field::text("name"))
    /// .panel("Pricing", [Field::number("price"), Field::number("cost")])
    /// ```
    #[must_use]
    pub fn panel(self, label: &str, fields: impl IntoIterator<Item = Field>) -> Self {
        self.section(label, false, false, fields)
    }

    /// Add fields behind a tab. All of a resource's tabs share one tab bar,
    /// below its other fields.
    ///
    /// ```ignore
    /// .tab("Description", [Field::textarea("description")])
    /// .tab("Media", [Field::file("photo")])
    /// ```
    #[must_use]
    pub fn tab(self, label: &str, fields: impl IntoIterator<Item = Field>) -> Self {
        self.section(label, true, false, fields)
    }

    /// Add fields in a narrow column beside the others, such as the ones that
    /// say where a record stands rather than what it is. A resource has one
    /// sidebar, and its fields take the whole column, so they can't have a
    /// [`width`](Field::width).
    ///
    /// ```ignore
    /// .sidebar([Field::select("status", &[("draft", "Draft")]), Field::datetime("created_at")])
    /// ```
    #[must_use]
    pub fn sidebar(self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.section("", false, true, fields)
    }

    fn section(
        mut self,
        label: &str,
        tab: bool,
        side: bool,
        fields: impl IntoIterator<Item = Field>,
    ) -> Self {
        let index = self.sections.len();
        self.sections.push(Section {
            label: label.to_string(),
            tab,
            side,
        });
        fields.into_iter().fold(self, |resource, mut field| {
            field.section = Some(index);
            resource.field(field)
        })
    }
}
