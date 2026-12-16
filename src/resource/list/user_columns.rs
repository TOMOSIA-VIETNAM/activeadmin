//! Columns each user chooses to show, and the order they come in.
//!
//! The choice is the interface's: it keeps it in the browser, by user and
//! resource, so nothing here changes what the server sends.

use crate::resource::{Field, Resource};

impl Field {
    /// Lets each user hide this column of the list from a "Columns" menu above
    /// it. Only what is shown changes: the search, sort, filters and the
    /// export still have it.
    ///
    /// ```ignore
    /// Field::text("sku").toggleable()
    /// ```
    #[must_use]
    pub fn toggleable(mut self) -> Self {
        self.toggleable = true;
        self
    }

    /// [`toggleable`](Field::toggleable), and out of the list until a user turns
    /// it on.
    #[must_use]
    pub fn hidden_by_default(mut self) -> Self {
        self.toggleable = true;
        self.hidden_by_default = true;
        self
    }

    /// Why this can't be hidden from the list, if it can't.
    pub(crate) fn bad_toggle(&self) -> Option<&'static str> {
        if !(self.toggleable || self.hidden_by_default) {
            None
        } else if !self.on_index {
            Some("it isn't in the list, so there's no column to hide")
        } else {
            None
        }
    }
}

impl Resource {
    /// Lets each user drag the columns of the list into the order they like,
    /// from the "Columns" menu. The resource's own order is what they get back
    /// with "Reset".
    #[must_use]
    pub fn reorderable_columns(mut self) -> Self {
        self.reorderable_columns = true;
        self
    }

    /// Why the columns can't be chosen, if they can't.
    pub(crate) fn bad_user_columns(&self) -> Option<String> {
        let wrong = self.fields.iter().find_map(|f| {
            f.bad_toggle()
                .map(|why| format!("field `{}`: {why}", f.key))
        })?;
        Some(wrong)
    }
}
