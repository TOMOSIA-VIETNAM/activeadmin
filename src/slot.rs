//! A place on a resource page where the app's script draws its own content.

use std::collections::HashSet;

use crate::{ActiveAdmin, Resource};

/// Where a [`Resource::slot`](crate::Resource::slot) is drawn.
///
/// The panel keeps its own fields, list and form. A slot adds content beside
/// them. It does not replace a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// Above the list, once it has loaded. Not drawn inside a related list.
    IndexBefore,
    /// Below the list, once it has loaded. Not drawn inside a related list.
    IndexAfter,
    /// Above the fields on a record's page.
    ShowBeforeFields,
    /// Below the fields on a record's page, above its related lists.
    ShowAfterFields,
    /// Above the fields on the new and edit forms. The record is the one the
    /// form opened with, and later keystrokes do not draw the slot again.
    FormBeforeFields,
    /// Below the fields on the new and edit forms.
    FormAfterFields,
}

impl Slot {
    pub(crate) fn place(self) -> &'static str {
        match self {
            Self::IndexBefore => "index_before",
            Self::IndexAfter => "index_after",
            Self::ShowBeforeFields => "show_before_fields",
            Self::ShowAfterFields => "show_after_fields",
            Self::FormBeforeFields => "form_before_fields",
            Self::FormAfterFields => "form_after_fields",
        }
    }

    pub(crate) fn on_index(self) -> bool {
        matches!(self, Self::IndexBefore | Self::IndexAfter)
    }
}

impl ActiveAdmin {
    pub(crate) fn check_slots(&self, resource: &Resource) -> std::result::Result<(), String> {
        let mut seen = HashSet::new();
        for (place, key) in &resource.slots {
            let plain = !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !plain {
                return Err(format!(
                    "slot `{key}` needs a key of letters, digits, `-` and `_`"
                ));
            }
            if !seen.insert((*place, key.as_str())) {
                return Err(format!("slot `{key}` is added twice"));
            }
            if resource.singleton && place.on_index() {
                return Err(format!(
                    "slot `{key}` is for a list, and this resource is a singleton"
                ));
            }
            if self.scripts.is_empty() {
                return Err(format!(
                    "slot `{key}` has nothing to draw it: add a script with `ActiveAdmin::script`"
                ));
            }
        }
        Ok(())
    }
}
