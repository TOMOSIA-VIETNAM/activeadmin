//! File fields. The column holds a file's path in the app's storage, or a JSON
//! array of paths.
//!
//! Which files a value holds is asked of [`Field::files_in`] only, so that
//! uploading, downloading and clearing out can't disagree.

use std::{collections::HashSet, path::Path, time::SystemTime};

use crate::Context;
use serde_json::Value;

use crate::resource::{Field, Kind, Resource};

use super::repeater::split_address;

/// Most files one record may hold in a field.
const MOST: usize = 100;

impl Field {
    /// A file kept in the app's Loco storage. The column holds its path.
    ///
    /// ```ignore
    /// Field::file("attachment")
    /// ```
    pub fn file(key: &str) -> Self {
        Self::new(key, Kind::File)
    }

    /// Several [`file`](Field::file)s, for a JSON column holding an array of
    /// their paths. [`accept`](Field::accept) and
    /// [`max_size`](Field::max_size) apply to each.
    ///
    /// ```ignore
    /// Field::files("attachments").accept(&[".pdf", "image/*"])
    /// ```
    pub fn files(key: &str) -> Self {
        Self::new(key, Kind::Files)
    }

    /// Upload this file field directly to storage when the driver supports it.
    #[must_use]
    pub fn direct_upload(mut self) -> Self {
        self.direct_upload = true;
        self
    }

    pub(crate) fn holds_files(&self) -> bool {
        matches!(self.kind, Kind::File | Kind::Files)
    }

    /// The paths in `value`, one of this field's.
    pub(crate) fn files_in<'a>(&self, value: &'a Value) -> Vec<&'a str> {
        let paths = match (self.kind, value) {
            (Kind::File, path) => path.as_str().into_iter().collect(),
            (Kind::Files, Value::Array(paths)) => paths.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        paths.into_iter().filter(|p| !p.is_empty()).collect()
    }

    /// The paths sent for [`files`](Field::files), without repeats.
    pub(crate) fn coerce_files(
        &self,
        value: Option<&Value>,
        nullable: bool,
    ) -> Result<Value, &'static str> {
        let items = match value {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(items)) => items,
            Some(_) => return Err("errors.invalid"),
        };
        let mut paths: Vec<&str> = Vec::new();
        let mut seen = HashSet::new();
        for item in items {
            let path = item.as_str().filter(|p| !p.is_empty());
            let path = path.ok_or("errors.invalid")?;
            if seen.insert(path) {
                paths.push(path);
            }
        }
        match (paths.is_empty(), self.required) {
            (true, true) => Err("errors.required"),
            (true, false) if nullable => Ok(Value::Null),
            _ if paths.len() > MOST => Err("errors.invalid"),
            _ => Ok(paths.into()),
        }
    }
}

impl Resource {
    /// Where uploads for `field` go. Only paths under here can be saved in
    /// it, so nobody can point a record at some other file and download it.
    pub(crate) fn upload_folder(&self, field: &str) -> String {
        format!("station/{}/{field}/", self.repo.table())
    }

    /// Whether `path` has the shape of one this panel made for `field`:
    /// the folder, then one directory, then the file's name.
    pub(crate) fn is_upload(&self, field: &str, path: &str) -> bool {
        path.strip_prefix(&self.upload_folder(field))
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(id, name)| {
                !id.is_empty()
                    && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && safe_name(name) == name
            })
    }
}

impl Resource {
    /// Delete the file at `path` unless a row holds it in `field`, the one at
    /// `address`. Says whether it did.
    pub(crate) async fn delete_if_unused(
        &self,
        ctx: &Context,
        address: &str,
        field: &Field,
        path: &str,
    ) -> Result<bool, String> {
        let (column, rest) = split_address(address);
        let holders = if field.kind == Kind::Files || !rest.is_empty() {
            // As the JSON writes it, quotes and all, so a longer path that
            // starts the same way doesn't count.
            let written = Value::from(path).to_string();
            self.repo.count_containing(&ctx.db, column, &written).await
        } else {
            self.repo.count_where(&ctx.db, column, path.into()).await
        };
        let holders = holders.map_err(|e| e.to_string())?;
        if holders > 0 {
            return Ok(false);
        }
        ctx.storage
            .delete(Path::new(path))
            .await
            .map_err(|e| e.to_string())?;
        super::thumbnail::forget(ctx, path).await;
        Ok(true)
    }

    /// Delete uploads for `field` that no row holds and that were stored
    /// before `cutoff`. Returns how many went.
    pub(crate) async fn sweep_uploads(
        &self,
        ctx: &Context,
        address: &str,
        field: &Field,
        cutoff: SystemTime,
    ) -> Result<usize, String> {
        let folder = self.upload_folder(address);
        let entries = ctx
            .storage
            .list(Path::new(&folder), true)
            .await
            .map_err(|e| e.to_string())?;
        let mut deleted = 0;
        for entry in entries {
            // A file of unknown age might be seconds old, so it stays.
            let old = entry
                .last_modified
                .is_some_and(|at| SystemTime::from(at) <= cutoff);
            if !entry.is_dir
                && old
                && self.is_upload(address, &entry.path)
                && self
                    .delete_if_unused(ctx, address, field, &entry.path)
                    .await?
            {
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}

/// A file name that can't climb out of its folder or upset a file system.
pub(crate) fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Keep the end, where the extension is.
    let skip = cleaned.chars().count().saturating_sub(80);
    let short: String = cleaned.chars().skip(skip).collect();
    let short = short.trim_start_matches('.');
    if short.is_empty() {
        "file".to_string()
    } else {
        short.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_file_names_safe() {
        assert_eq!(safe_name("report.pdf"), "report.pdf");
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\temp\\a b.txt"), "a_b.txt");
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name(".env"), "env");
        assert_eq!(safe_name("ảnh.png"), "ảnh.png");
        let long = format!("{}.png", "a".repeat(200));
        assert_eq!(safe_name(&long).len(), 80);
        assert!(safe_name(&long).ends_with(".png"));
    }
}
