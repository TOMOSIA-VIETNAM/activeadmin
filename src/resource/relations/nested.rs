use serde::Serialize;

/// Edit the children of a `has_many` association in the parent's form.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Nested {
    pub(crate) limit: u16,
}

impl Nested {
    /// Show the editor on new and existing parent records.
    #[must_use]
    pub const fn on_form() -> Self {
        Self { limit: 20 }
    }

    /// Set the maximum number of child rows the editor works with at once.
    #[must_use]
    pub const fn limit(mut self, limit: u16) -> Self {
        self.limit = limit;
        self
    }
}
