//! Starting a new record from an existing one. Nothing is copied here: the
//! interface fills the form for a new record, and saving it is an ordinary
//! create.

use super::{Kind, Resource};

impl Resource {
    /// Offer **Duplicate** on each record: the form for a new one, filled in
    /// from it. Nothing is created until the user saves.
    ///
    /// ```ignore
    /// products::resource().duplicable()
    /// ```
    ///
    /// Fields that are `unique`, passwords, read-only or left off the form
    /// aren't copied. Nor are the records of a `has_many`.
    #[must_use]
    pub fn duplicable(mut self) -> Self {
        self.duplicable = true;
        self
    }

    /// Leave these fields of a [`Resource::duplicable`] record out of the copy.
    ///
    /// ```ignore
    /// .duplicable()
    /// .duplicate_except(&["status"])
    /// ```
    #[must_use]
    pub fn duplicate_except(mut self, fields: &[&str]) -> Self {
        self.not_copied = fields.iter().map(ToString::to_string).collect();
        self
    }

    /// The fields a copy starts with, if records can be duplicated.
    pub(crate) fn copied_fields(&self) -> Option<Vec<&str>> {
        // A focal point goes only where its picture does.
        let left = |of: &String| {
            self.not_copied.contains(of)
                || self.fields.iter().any(|f| &f.key == of && f.direct_upload)
        };
        self.duplicable.then(|| {
            self.fields
                .iter()
                .filter(|f| {
                    f.writable()
                        && f.kind != Kind::Password
                        && f.constraints.unique.is_none()
                        && !self.not_copied.contains(&f.key)
                        && !f.focal_of.as_ref().is_some_and(left)
                })
                .map(|f| f.key.as_str())
                .collect()
        })
    }

    /// What's wrong with how duplicating is declared, if anything.
    pub(crate) fn bad_duplicate(&self) -> Option<String> {
        if !self.duplicable && !self.not_copied.is_empty() {
            return Some("`duplicate_except` needs `duplicable`".to_string());
        }
        let unknown = self
            .not_copied
            .iter()
            .find(|key| !self.fields.iter().any(|f| &f.key == *key))?;
        Some(format!(
            "`{unknown}` is left out of duplicates but isn't a field"
        ))
    }
}
