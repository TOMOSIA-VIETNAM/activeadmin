use crate::{Field, Resource};

impl Resource {
    /// Add a chronological list view grouped by day. The field must be a
    /// stored date or datetime on the resource's index.
    #[must_use]
    pub fn timeline(mut self, field: &str) -> Self {
        self.timeline = Some(field.to_owned());
        self
    }

    pub(crate) fn timeline_field(&self) -> Option<&Field> {
        let field = self.stored_list_date(self.timeline.as_deref()?)?;
        // Ordering must not disclose dates hidden on individual records or
        // substitute a custom sort expression for the stored value.
        (field.show_when.is_none() && field.field_order.is_none()).then_some(field)
    }

    pub(crate) fn check_timeline(&self, messages: &crate::i18n::Messages) -> Result<(), String> {
        let Some(key) = &self.timeline else {
            return Ok(());
        };
        if self.singleton
            || self.repo.custom()
            || self.view_types.iter().any(|key| key == "timeline")
        {
            return Err(messages.t("timeline_view.invalid_resource", &[]));
        }
        self.timeline_field()
            .map(|_| ())
            .ok_or_else(|| messages.t("timeline_view.invalid_field", &[("field", key)]))
    }
}
