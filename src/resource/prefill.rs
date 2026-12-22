//! Filling the form for a new record from its address. The interface does the
//! filling; saving is an ordinary create.

use super::{Kind, Resource};

impl Resource {
    /// Let a link fill these fields of the form for a new record, as in
    /// `/admin/products/new?v.status=draft&v.category_id=3`. Nothing is
    /// created until the user saves. Give many-to-many ids with commas between
    /// them, and a boolean as `true` or `false`.
    ///
    /// ```ignore
    /// products::resource().prefillable(&["status", "category_id"])
    /// ```
    ///
    /// Anyone can write such a link, so name only what's harmless to save
    /// without a second look.
    #[must_use]
    pub fn prefillable(mut self, fields: &[&str]) -> Self {
        self.prefilled = fields.iter().map(ToString::to_string).collect();
        self
    }

    /// The fields a link may fill.
    pub(crate) fn prefilled_fields(&self) -> impl Iterator<Item = &str> {
        self.prefilled.iter().map(String::as_str)
    }

    /// What's wrong with what may be prefilled, if anything.
    pub(crate) fn bad_prefill(&self) -> Option<String> {
        self.prefilled.iter().find_map(|key| {
            let Some(field) = self.fields.iter().find(|f| &f.key == key) else {
                return Some(format!("`{key}` can be prefilled but isn't a field"));
            };
            let why = match field.kind {
                Kind::Password => "is a password",
                Kind::File | Kind::Files => "is a file",
                _ if field.any_item(crate::Field::holds_files) => "holds files",
                // The editor would show a stranger's markup before it's cleaned.
                Kind::RichText => "is formatted text",
                _ if !field.writable() => "can't be written on the form",
                _ => return None,
            };
            Some(format!("`{key}` can't be prefilled: it {why}"))
        })
    }
}
