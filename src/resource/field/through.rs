//! A column of the record a `belongs_to` field points at, shown as if it were
//! one of this resource's own.

use crate::resource::Field;

/// Where a [`Field::through`] gets its value.
#[derive(Clone, Debug)]
pub(crate) struct Through {
    /// This resource's `belongs_to` field, the foreign key to follow.
    pub key: String,
    /// The column of the record it points at.
    pub column: String,
}

impl Field {
    /// Show `column` of the record the `belongs_to` field `key` points at. The
    /// field's own name is only what it's called here; its kind says how the
    /// value is shown, as for any column.
    ///
    /// It's read-only, and not sortable, searchable or filterable: the value
    /// isn't in this resource's table. The user needs to be allowed to read
    /// the other resource, and to see that column of it; a record they can't
    /// reach shows nothing. The values of a whole page are fetched together.
    ///
    /// ```ignore
    /// Field::text("author_bio").through("author_id", "bio")
    /// ```
    #[must_use]
    pub fn through(mut self, key: &str, column: &str) -> Self {
        self.readonly = true;
        self.through = Some(Through {
            key: key.to_string(),
            column: column.to_string(),
        });
        self
    }
}
