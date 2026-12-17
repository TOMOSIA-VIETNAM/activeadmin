use crate::{Field, Kind, Resource};

impl Resource {
    /// Let administrators arrange this list by changing an integer position column.
    /// The ascending position becomes the list's default order.
    #[must_use]
    pub fn reorderable(mut self, position: &str) -> Self {
        self.position = Some(position.to_owned());
        self
    }

    pub(crate) fn position_field(&self) -> Option<&Field> {
        let key = self.position.as_deref()?;
        self.fields.iter().find(|field| field.key == key)
    }

    pub(crate) fn check_reorder(&self) -> Result<(), String> {
        let Some(position) = self.position.as_deref() else {
            return Ok(());
        };
        if self.singleton || self.save_with.is_some() {
            return Err("reorderable requires a list and station-managed saves".into());
        }
        if position == "id" || self.repo.integer_range(position).is_none() {
            return Err(format!(
                "reorderable needs an integer position column, got `{position}`"
            ));
        }
        if self.lock.as_deref() == Some(position) {
            return Err("reorderable cannot use the version column as its position".into());
        }
        if !self.position_field().is_some_and(|field| {
            field.kind == Kind::Number
                && field.column_name() == position
                && field.writable()
                && field.constraints.unique.is_none()
                && field.field_order.is_none()
        }) {
            return Err(format!("reorderable needs a writable number field for `{position}` with no uniqueness rule or custom order"));
        }
        if !self.sort.is_empty()
            && !matches!(self.sort.as_slice(), [(column, false)] if column == position)
        {
            return Err("reorderable uses the position as its default sort".into());
        }
        Ok(())
    }
}
