//! Saving the Edit form by itself while it's being filled in.

use std::time::Duration;

use super::Resource;
use crate::{Field, Kind};

/// The longest wait a browser timer can hold.
const LONGEST: u128 = i32::MAX as u128;

impl Resource {
    /// Save the Edit form by itself, `after` the user stops typing. The form
    /// says when it last saved, and why if it couldn't. **Save** still works.
    ///
    /// ```ignore
    /// posts::resource().autosave(Duration::from_secs(3))
    /// ```
    ///
    /// Each autosave is an ordinary update of the fields that changed: the
    /// same checks, hooks and webhooks. The history keeps one entry for what
    /// one person changed while the form was open. Passwords and
    /// [`virtual_input`](crate::Field::virtual_input)s wait for **Save**, and
    /// so does a record published with [`drafts`](Resource::drafts).
    #[must_use]
    pub fn autosave(mut self, after: Duration) -> Self {
        self.autosave = Some(after);
        self
    }

    /// Whether the Edit form may save this field by itself. A half-typed
    /// password mustn't be stored, and what a virtual input asks for mustn't
    /// happen on its own.
    pub(crate) fn autosaves(field: &Field) -> bool {
        field.writable()
            && field.on_form
            && !field.virtual_input
            && field.derivation.is_none()
            && !matches!(field.kind, Kind::Password | Kind::Heading)
    }

    /// What's wrong with the declared autosave, if anything.
    pub(crate) fn bad_autosave(&self) -> Option<String> {
        let after = self.autosave?.as_millis();
        let wrong = if after == 0 || after > LONGEST {
            "`autosave` needs a delay between one millisecond and 24 days"
        } else if self.confirm_on_save {
            "`autosave` can't be used with `confirm_on_save`, which asks before each save"
        } else if self.has_many.iter().any(|many| many.nested.is_some()) {
            "`autosave` can't be used with nested forms"
        } else if !self.fields.iter().any(Self::autosaves) {
            "`autosave` has no field it can save"
        } else {
            return None;
        };
        Some(wrong.to_string())
    }
}
