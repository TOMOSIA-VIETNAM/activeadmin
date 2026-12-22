//! Refusing to put files into a record, or take them out, for users a field's
//! rule says may not.

use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{
    direct_uploads::{is_direct_path, Scope},
    resource::repeater::{every_field, split_address},
    FileAction, Id, Resource,
};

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
        for (address, field) in every_field(&resource.fields) {
            if !field.holds_files() {
                continue;
            }
            let (column, rest) = split_address(&address);
            let (Some(value), Some(list)) = (input.get(column), resource.field_at(column)) else {
                continue;
            };
            // Over the whole list, so putting items in another order changes
            // no files.
            let held = before.map_or_else(Vec::new, |row| field.files_under(&row[column], rest));
            let sent = field.files_under(value, rest);
            let hidden = before
                .is_some_and(|row| list.show_when.as_ref().is_some_and(|when| !when.holds(row)));
            let message = if field.denies(FileAction::Delete)
                && held.iter().any(|path| !sent.contains(path))
            {
                "errors.file_delete_not_allowed"
            } else if field.denies(FileAction::Upload)
                && sent.iter().any(|path| !held.contains(path))
            {
                "errors.file_upload_not_allowed"
            } else if sent.iter().any(|path| {
                !held.contains(path)
                    && (field.direct_upload || is_direct_path(path))
                    && (hidden
                        || !self.station.direct_uploads.permits(
                            path,
                            &Scope {
                                tenant: self.tenant.map(str::to_owned),
                                pid: self.pid.to_owned(),
                                resource: resource.name.clone(),
                                field: address.clone(),
                                record: before.and_then(|row| Id::from_json(&row["id"])),
                            },
                        ))
            }) {
                "direct_upload.invalid_key"
            } else {
                continue;
            };
            let label = self.messages.address_label(resource, &address, field);
            // Said by the list: the item that held a file may be gone.
            errors.insert(
                column.to_string(),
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
