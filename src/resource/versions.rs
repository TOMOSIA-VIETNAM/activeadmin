//! Keeping what a record held after each save.

use serde_json::{Map, Value};

use super::{Field, Kind, Resource};

impl Resource {
    /// Keep the last `most` versions of each record, to compare and to go
    /// back to; the table is [`ActiveAdmin::versions`](crate::ActiveAdmin::versions).
    ///
    /// ```ignore
    /// posts::resource().versions(50)
    /// ```
    ///
    /// A version is what the form's fields held after a save. Files,
    /// passwords and fields the form doesn't edit aren't in it, and a record
    /// saved with nothing changed adds none. Going back to one is saved like
    /// any edit, with its hooks and validation, as a version of its own.
    #[must_use]
    pub fn versions(mut self, most: usize) -> Self {
        self.versions = Some(most);
        self
    }

    /// The fields a version holds.
    pub(crate) fn versioned(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(|f| {
            f.writable()
                && f.through.is_none()
                && !f.virtual_input
                && !f.holds_files()
                && !f.any_item(Field::holds_files)
                && !matches!(
                    f.kind,
                    Kind::Password | Kind::Computed | Kind::Aggregate | Kind::Preview
                )
        })
    }

    /// What `row` holds of the fields a version holds.
    pub(crate) fn snapshot_of(&self, row: &Value) -> Map<String, Value> {
        self.versioned()
            .filter_map(|f| {
                let value = if f.kind == Kind::Location {
                    f.location_at(row)
                } else if let Some(reference) = &f.reference {
                    reference.value_at(f, row)
                } else {
                    row.get(&f.key)?.clone()
                };
                Some((f.key.clone(), value))
            })
            .collect()
    }
}
