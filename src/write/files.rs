//! Refusing to put files into a record, or take them out, for users a field's
//! rule says may not.

use std::collections::HashSet;

use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{
    direct_uploads::{is_direct_path, Scope},
    resource::repeater::{every_field, split_address},
    Field, FileAction, Resource,
};

impl Actor<'_> {
    /// There is no request that deletes a file: it goes when a save no longer
    /// holds it. So the rules are asked about what a save changes, whichever
    /// way it arrived. `resource` is as the user has it, `input` what they
    /// sent once checked.
    pub(super) async fn check_files(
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
            let held: HashSet<&str> = before
                .map_or_else(Vec::new, |row| list.files_under(&row[column], rest))
                .into_iter()
                .collect();
            let sent: HashSet<&str> = list.files_under(value, rest).into_iter().collect();
            let hidden = before
                .is_some_and(|row| list.show_when.as_ref().is_some_and(|when| !when.holds(row)));
            let message = if field.denies(FileAction::Delete) && !held.is_subset(&sent) {
                "errors.file_delete_not_allowed"
            } else if field.denies(FileAction::Upload) && !sent.is_subset(&held) {
                "errors.file_upload_not_allowed"
            } else if sent.iter().any(|path| {
                !held.contains(path)
                    && (field.direct_upload || is_direct_path(path))
                    && (hidden
                        || !self.active_admin.direct_uploads.permits(
                            path,
                            &Scope {
                                tenant: self.tenant.map(str::to_owned),
                                pid: self.pid.to_owned(),
                                resource: resource.name.clone(),
                                field: address.clone(),
                                record: before.and_then(|row| resource.row_id(row)),
                            },
                        ))
            }) {
                "direct_upload.invalid_key"
            } else if self.misshapen(field, &sent, &held).await {
                "errors.aspect_ratio"
            } else if self
                .takes_from_others(resource, field, column, &sent, &held)
                .await?
            {
                "errors.file_of_another_record"
            } else {
                continue;
            };
            let label = self.messages.address_label(resource, &address, field);
            let ratio = field.aspect_ratio.as_deref().unwrap_or_default();
            let params = [("field", label.as_str()), ("ratio", ratio)];
            // Said by the list: the item that held a file may be gone.
            errors.insert(column.to_string(), self.messages.t(message, &params).into());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(Failure::Invalid(errors))
        }
    }

    /// Whether a file new to the record is one that other records hold, none of
    /// which this user could download it from. Knowing a file's path isn't
    /// permission to have it: saved in a record of one's own, it could be
    /// fetched from there.
    async fn takes_from_others(
        &self,
        resource: &Resource,
        field: &Field,
        column: &str,
        sent: &HashSet<&str>,
        held: &HashSet<&str>,
    ) -> Result<bool, Failure> {
        // A source of the app's own can't be asked who holds a file.
        if resource.repo.custom() || sent.is_subset(held) {
            return Ok(false);
        }
        let (repo, db) = (&resource.repo, &self.ctx.db);
        let rows = self.rows(resource).await;
        for path in sent.difference(held) {
            if repo.count_containing(db, column, path).await? == 0 {
                continue;
            }
            if field.denies(FileAction::Download)
                || repo
                    .matching(db, column, path, &[], 1, &rows)
                    .await?
                    .is_empty()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a file new to the record isn't of the shape the field asks for.
    /// Uploading checks it too, but the same folder may be uploaded to through
    /// another resource on the table. A direct upload was checked for this
    /// very field when it was verified.
    async fn misshapen(&self, field: &Field, sent: &HashSet<&str>, held: &HashSet<&str>) -> bool {
        if field.aspect_ratio.is_none() || field.direct_upload {
            return false;
        }
        for path in sent {
            if !held.contains(path)
                && !is_direct_path(path)
                && !field.stored_fits_ratio(self.ctx, path).await
            {
                return true;
            }
        }
        false
    }
}
