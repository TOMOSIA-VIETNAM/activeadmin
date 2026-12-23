//! Noticing that a record changed while someone was editing it.

use sea_orm::entity::prelude::ChronoUtc;
use serde_json::Value;

use super::Resource;

impl Resource {
    /// Refuse to save over changes the user hasn't seen: if the record was
    /// saved by someone else while they were editing it, they're asked whether
    /// to reload or overwrite.
    ///
    /// `column` is an integer, counted up by every save, or a timestamp such
    /// as `updated_at`, set to the time of every save. The panel writes it, so
    /// it can't be a field the form edits.
    ///
    /// ```ignore
    /// products::resource().lock_version("updated_at")
    /// ```
    ///
    /// Over the API, a record comes with `_version`. Send it back with a
    /// `PUT` or `PATCH` to be told, with status 409, that it's out of date.
    /// Without it nothing is checked.
    ///
    /// Only changes that move the column are noticed: code of yours that
    /// writes the table, custom actions included, has to move it too.
    #[must_use]
    pub fn lock_version(mut self, column: &str) -> Self {
        self.lock = Some(column.to_string());
        self
    }

    /// What's wrong with the declared lock column, if anything.
    pub(crate) fn bad_lock(&self) -> Option<String> {
        let column = self.lock.as_deref()?;
        if self.repo.integer_range(column).is_none() && self.repo.time_zoned(column).is_none() {
            return Some(format!(
                "`{column}` can't be its version, it needs an integer or timestamp column"
            ));
        }
        self.fields
            .iter()
            .any(|f| f.key == column && f.writable())
            .then(|| format!("`{column}` is its version, so no field may edit it"))
    }

    /// What the version column gets on a save. `before` is the record being
    /// changed.
    pub(crate) fn next_version(&self, column: &str, before: Option<&Value>) -> Value {
        if self.repo.time_zoned(column).is_some() {
            return self.now(column);
        }
        let was = before.and_then(|row| row[column].as_i64());
        let next = was.map_or(0, |n| i128::from(n) + 1);
        let largest = self.repo.integer_range(column).map_or(0, |(_, max)| max);
        // Back to the start rather than past what the column holds.
        i64::try_from(next)
            .ok()
            .filter(|_| next <= largest)
            .unwrap_or(0)
            .into()
    }

    /// The time now, written the way timestamp `column` takes it.
    pub(crate) fn now(&self, column: &str) -> Value {
        let now = ChronoUtc::now();
        if self.repo.time_zoned(column) == Some(false) {
            let naive = now.naive_utc().format("%Y-%m-%dT%H:%M:%S%.6f");
            naive.to_string().into()
        } else {
            now.to_rfc3339().into()
        }
    }
}

impl Resource {
    /// Keep two people from editing a record at once. Opening a record's form
    /// takes a lock on it, kept while the form is open; whoever opens it next
    /// is told who is editing, can't save, and may **take over**. A lock
    /// lapses after `time` without a sign of life from the form, so a closed
    /// laptop doesn't keep the record. Lists mark the records that are locked.
    ///
    /// Saving through the API is refused, too, while someone else holds a live
    /// lock; the one who took it over is the one who can save. It needs
    /// [`ActiveAdmin::locks`](crate::ActiveAdmin::locks). The time is from ten seconds
    /// to a day.
    ///
    /// ```ignore
    /// products::resource().lockable(std::time::Duration::from_secs(300))
    /// ```
    ///
    /// This is a different thing from [`lock_version`](Resource::lock_version),
    /// which notices a record changed under someone after they opened it.
    #[must_use]
    pub fn lockable(mut self, time: std::time::Duration) -> Self {
        self.lockable = Some(time);
        self
    }
}
