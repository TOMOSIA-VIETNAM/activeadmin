//! Changing one value right in the list. The save itself is a `PATCH` like any
//! other; all there is to do here is refuse fields a cell can't hold.

use crate::resource::{Kind, Resource};

impl Resource {
    /// What's wrong with the fields marked [`Field::inline_editable`], if
    /// anything.
    ///
    /// [`Field::inline_editable`]: crate::Field::inline_editable
    pub(crate) fn bad_inline(&self) -> Option<String> {
        self.fields
            .iter()
            .filter(|f| f.inline_editable)
            .find_map(|field| {
                let wrong = if field.kind == Kind::Computed || !field.writable() {
                    "it can't be edited"
                } else if !field.on_index {
                    "it isn't shown in the list"
                } else if matches!(
                    field.kind,
                    Kind::Password
                        | Kind::File
                        | Kind::Files
                        | Kind::MultiSelect
                        | Kind::Textarea
                        | Kind::Code
                        | Kind::Markdown
                        | Kind::KeyValue
                        | Kind::Repeater
                        | Kind::Json
                        | Kind::RichText
                        | Kind::ManyToMany
                ) {
                    "its kind is edited on the form"
                } else {
                    return None;
                };
                Some(format!("`{}` can't be edited inline: {wrong}", field.key))
            })
    }
}
