use sea_orm::ColumnType;

use crate::{Field, Kind, Resource};

#[derive(Clone)]
pub(crate) struct Calendar {
    start: String,
    end: Option<String>,
}

impl Resource {
    /// Add a read-only calendar to the resource index. Use a date column for
    /// all-day events or a datetime column for timed events shown in UTC.
    /// An optional end column of the same kind marks the exclusive end.
    #[must_use]
    pub fn calendar(mut self, start: &str, end: Option<&str>) -> Self {
        self.calendar = Some(Calendar {
            start: start.to_owned(),
            end: end.map(str::to_owned),
        });
        self
    }

    pub(crate) fn check_calendar(&self, messages: &crate::i18n::Messages) -> Result<(), String> {
        let Some(calendar) = &self.calendar else {
            return Ok(());
        };
        if self.singleton
            || self.repo.custom()
            || self.view_types.iter().any(|key| key == "calendar")
        {
            return Err(messages.t("calendar_view.invalid_resource", &[]));
        }
        let invalid = |key: &str| messages.t("calendar_view.invalid_field", &[("field", key)]);
        let start = self
            .stored_list_date(&calendar.start)
            .ok_or_else(|| invalid(&calendar.start))?;
        if let Some(key) = &calendar.end {
            if key == &calendar.start
                || !self
                    .stored_list_date(key)
                    .is_some_and(|end| end.kind == start.kind)
            {
                return Err(invalid(key));
            }
        }
        Ok(())
    }

    pub(super) fn stored_list_date(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|field| {
            field.key == key
                && field.on_index
                && field.through.is_none()
                && field.column.is_none()
                && field.compute.is_none()
                && !field.virtual_input
                && matches!(
                    (&field.kind, self.repo.column_type(key)),
                    (Kind::Date, Some(ColumnType::Date))
                        | (
                            Kind::Datetime,
                            Some(
                                ColumnType::DateTime
                                    | ColumnType::Timestamp
                                    | ColumnType::TimestampWithTimeZone
                            )
                        )
                )
        })
    }

    /// Available only when the reader may see both configured fields.
    pub(crate) fn calendar_fields(&self) -> Option<(&Field, Option<&Field>)> {
        let calendar = self.calendar.as_ref()?;
        let start = self.stored_list_date(&calendar.start)?;
        let end = match &calendar.end {
            Some(key) => Some(self.stored_list_date(key)?),
            None => None,
        };
        Some((start, end))
    }
}
