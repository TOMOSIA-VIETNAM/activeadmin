use crate::{Field, Resource};

impl Field {
    /// Let users copy the displayed text from this field on Index and Show.
    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }
}

impl Resource {
    pub(crate) fn check_copyable(&self) -> Result<(), String> {
        if let Some(field) = self.fields.iter().find(|field| {
            field.copyable
                && (!(field.on_show || (field.on_index && !self.singleton))
                    || field.virtual_input
                    || field.component.is_some()
                    || !field.kind.can_be_copied())
        }) {
            return Err(format!(
                "field `{}`: `copyable` needs a plain-text value shown on Index or Show",
                field.key
            ));
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.copyable)
        {
            return Err(format!("action field `{}` cannot be `copyable`", field.key));
        }
        Ok(())
    }
}
