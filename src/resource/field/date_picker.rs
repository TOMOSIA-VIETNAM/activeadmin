use chrono::{NaiveDate, Utc};
use serde::Serialize;

use crate::{Field, Kind};

/// Limits and the week layout for a date field's calendar.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DatePickerOptions {
    min_date: Option<String>,
    max_date: Option<String>,
    disabled_dates: Vec<String>,
    first_day_of_week: Option<u8>,
}

impl DatePickerOptions {
    /// The earliest selectable date, as YYYY-MM-DD or `today` in UTC.
    #[must_use]
    pub fn min_date(mut self, date: &str) -> Self {
        self.min_date = Some(date.into());
        self
    }

    /// The latest selectable date, as YYYY-MM-DD or `today` in UTC.
    #[must_use]
    pub fn max_date(mut self, date: &str) -> Self {
        self.max_date = Some(date.into());
        self
    }

    /// Calendar dates that cannot be submitted, as YYYY-MM-DD.
    #[must_use]
    pub fn disabled_dates(mut self, days: &[&str]) -> Self {
        self.disabled_dates = days.iter().map(|day| (*day).into()).collect();
        self
    }

    pub(super) fn allows(&self, day: &str) -> bool {
        let today = Utc::now().date_naive();
        let Some(date) = parse(day) else {
            return false;
        };
        let bound = |text: &str| {
            if text == "today" {
                Some(today)
            } else {
                parse(text)
            }
        };
        self.min_date
            .as_deref()
            .and_then(bound)
            .is_none_or(|min| date >= min)
            && self
                .max_date
                .as_deref()
                .and_then(bound)
                .is_none_or(|max| date <= max)
            && !self.disabled_dates.iter().any(|disabled| disabled == day)
    }

    pub(super) fn bad(&self) -> Option<&'static str> {
        let min = self.min_date.as_deref();
        let max = self.max_date.as_deref();
        if self.first_day_of_week.is_some_and(|day| day > 6)
            || min
                .into_iter()
                .chain(max)
                .any(|day| day != "today" && parse(day).is_none())
            || self.disabled_dates.iter().any(|day| parse(day).is_none())
        {
            return Some(
                "picker options need valid calendar dates and a first weekday from 0 to 6",
            );
        }
        if matches!((min.and_then(parse), max.and_then(parse)), (Some(min), Some(max)) if min > max)
        {
            return Some("minimum date follows the maximum date");
        }
        None
    }
}

fn parse(day: &str) -> Option<NaiveDate> {
    super::validation::is_date(day)
        .then(|| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
        .flatten()
}

impl Field {
    /// Format this date on the list, record page, history and CSV.
    #[must_use]
    pub fn date_format(mut self, format: &str) -> Self {
        self.date_format = Some(format.into());
        self
    }

    /// Open a calendar whose first day is Sunday (0) through Saturday (6).
    #[must_use]
    pub fn first_day_of_week(mut self, day: u8) -> Self {
        self.date_picker
            .get_or_insert_with(DatePickerOptions::default)
            .first_day_of_week = Some(day);
        self
    }

    /// Set the calendar's date bounds and disabled dates.
    #[must_use]
    pub fn picker_options(mut self, mut options: DatePickerOptions) -> Self {
        if let Some(current) = &self.date_picker {
            options.first_day_of_week = current.first_day_of_week;
        }
        self.date_picker = Some(options);
        self
    }

    pub(super) fn bad_date_picker(&self) -> Option<&'static str> {
        if self.date_picker.is_none() && self.date_format.is_none() {
            return None;
        }
        if self.kind != Kind::Date {
            return Some("calendar options and date_format need a date field");
        }
        if self
            .date_format
            .as_deref()
            .is_some_and(|format| crate::display::bad_format(format).is_some())
        {
            return Some("invalid date format");
        }
        self.date_picker.as_ref().and_then(DatePickerOptions::bad)
    }
}
