//! A field that shows a column of its own under another name, so one column can
//! be seen two ways: a `select` on the form, a `status` in the list.

use super::{Field, Kind};

impl Field {
    /// Shows `column` of the table in place of a column named after the key,
    /// for a way of seeing it that the field of that column doesn't give:
    ///
    /// ```ignore
    /// Field::select("status", OPTIONS).hide_on_index(),
    /// Field::status("status_badge").for_column("status").hide_on_form()
    /// ```
    ///
    /// It only shows. Nothing is written to it, it isn't on the forms, and it
    /// has no default, or column rules of its own; sorting, searching, filtering
    /// and the access rules go to the column it reads. `mount` refuses a column
    /// the table doesn't have, one that is itself a `for_column`, and kinds that
    /// aren't stored in a column.
    #[must_use]
    pub fn for_column(mut self, column: &str) -> Self {
        self.column = Some(column.to_string());
        self.readonly = true;
        self.on_form = false;
        self
    }

    /// The column its values are read from: its own, unless it shows another.
    pub(crate) fn column_name(&self) -> &str {
        self.column.as_deref().unwrap_or(&self.key)
    }

    /// Why this can't show `column`, if it can't. `others` are the fields of
    /// the resource, `exists` whether the table has the column.
    pub(crate) fn bad_alias(&self, exists: bool, others: &[Field]) -> Option<String> {
        let column = self.column.as_deref()?;
        let other = others.iter().find(|f| f.key == column);
        Some(if column == self.key {
            "`for_column` names the field itself, there's nothing to show".to_string()
        } else if !exists {
            format!("`for_column` names `{column}`, which isn't a column of the table")
        } else if other.is_some_and(|f| f.column.is_some()) {
            format!("`for_column` names `{column}`, which shows another column itself")
        } else if matches!(
            self.kind,
            Kind::Computed
                | Kind::ManyToMany
                | Kind::Aggregate
                | Kind::Preview
                | Kind::Password
                | Kind::BelongsTo
                | Kind::File
                | Kind::Files
        ) || self.through.is_some()
            || self.compute.is_some()
        {
            "its kind isn't stored in a column to read".to_string()
        } else if self.virtual_input || self.default.is_some() || self.inline_editable {
            "an input, default or inline edit has nothing to write to".to_string()
        } else if self.constraints.unique.is_some() {
            "it can't be `unique`, which is the column's own".to_string()
        } else {
            return None;
        })
    }
}
