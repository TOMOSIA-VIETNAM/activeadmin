//! Refusing to put files into a record, or take them out, for users a field's
//! rule says may not.

use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{FileAction, Resource};

impl Actor<'_> {
    /// There is no request that deletes a file: it goes when a save no longer
    /// holds it. So the rules are asked about what a save changes, whichever
    /// way it arrived. `resource` is as the user has it, `input` what they
    /// sent once checked.
    pub(super) fn check_files(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
        before: Option<&Value>,
    ) -> Result<(), Failure> {
        let mut errors = Map::new();
        for field in resource.fields.iter().filter(|f| f.holds_files()) {
            let Some(value) = input.get(&field.key) else {
                continue;
            };
            let held = before.map_or_else(Vec::new, |row| field.files_in(&row[&field.key]));
            let sent = field.files_in(value);
            let message = if field.denies(FileAction::Delete)
                && held.iter().any(|path| !sent.contains(path))
            {
                "errors.file_delete_not_allowed"
            } else if field.denies(FileAction::Upload)
                && sent.iter().any(|path| !held.contains(path))
            {
                "errors.file_upload_not_allowed"
            } else {
                continue;
            };
            let label = self.messages.field_label(resource, field);
            errors.insert(
                field.key.clone(),
                self.messages.t(message, &[("field", &label)]).into(),
            );
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(Failure::Invalid(errors))
        }
    }
}
