//! The table a feature keeps its own records in, and the columns it needs.
//!
//! Each feature (history, versions, saved views, edit locks, two-step sign-in,
//! roles) declares its [`TableSpec`] once; `mount` checks the app's table
//! against it, so a wrong table stops the boot rather than a later request.

use super::Repo;

/// What a column must hold, beyond being there.
#[derive(Clone, Copy)]
pub(crate) enum Holds {
    Anything,
    Text,
    Json,
    /// A timestamp that keeps its time zone.
    Zoned,
}

/// The columns a feature's table needs, besides `id`.
pub(crate) struct TableSpec {
    /// Names the feature in what is refused, such as `admin history`.
    pub what: &'static str,
    pub columns: &'static [(&'static str, Holds)],
}

impl TableSpec {
    /// Why this table won't do, if it won't.
    pub(crate) fn check(&self, table: &dyn Repo) -> Result<(), String> {
        let missing = std::iter::once("id")
            .chain(self.columns.iter().map(|(column, _)| *column))
            .find(|column| table.nullable(column).is_none());
        if let Some(column) = missing {
            return Err(format!("{}: no column `{column}`", self.what));
        }
        for (column, holds) in self.columns {
            let needs = match holds {
                Holds::Anything => continue,
                Holds::Text if !table.is_text(column) => "a text",
                Holds::Json if !table.is_json(column) => "a JSON",
                Holds::Zoned if table.time_zoned(column) != Some(true) => {
                    "a timestamp with a time zone"
                }
                _ => continue,
            };
            return Err(format!("{}: `{column}` needs {needs} column", self.what));
        }
        Ok(())
    }
}
