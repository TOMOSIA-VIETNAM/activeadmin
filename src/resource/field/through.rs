//! A column of the record a `belongs_to` field points at, shown as if it were
//! one of this resource's own.

use serde::Serialize;

use crate::resource::Field;

/// Where a [`Field::through`] gets its value.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Through {
    /// This resource's `belongs_to` field, the foreign key to follow.
    pub key: String,
    /// The column of the record it points at.
    pub column: String,
}

impl Field {
    /// Show `column` of the record the `belongs_to` field `key` points at, and
    /// let it be edited from here. The field's own name is only what it's
    /// called here; its kind says how the value is shown and checked, as for
    /// any column.
    ///
    /// ```ignore
    /// Field::text("author_bio").through("author_id", "bio")
    /// // Shown only:
    /// Field::text("author_name").through("author_id", "name").readonly()
    /// ```
    ///
    /// The user needs to be allowed to read the other resource and see that
    /// column of it; a record they can't reach shows nothing. The values of a
    /// whole page are fetched together. Not sortable, searchable or
    /// filterable: the value isn't in this resource's table.
    ///
    /// Saving changes the other record as its own resource would: it needs
    /// the user to be allowed to update it, the record's rules and the
    /// column's checks apply, and the change goes in its history. Both are
    /// saved in one transaction, or neither is. Only a value that differs from
    /// what's stored is sent on, and not together with a change of `key`
    /// itself. A new record can't set it, as there is nothing yet to follow.
    /// Neither resource may use `save_with`.
    #[must_use]
    pub fn through(mut self, key: &str, column: &str) -> Self {
        self.through = Some(Through {
            key: key.to_string(),
            column: column.to_string(),
        });
        self
    }
}
