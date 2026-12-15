//! A moment in time. It's kept in UTC, and shown and typed in the browser's
//! own time zone.

use sea_orm::prelude::{DateTime, DateTimeWithTimeZone};
use serde_json::Value;

use crate::resource::{Field, Kind, Resource};

impl Field {
    /// Let a [`datetime`](Field::datetime) be typed, for columns such as
    /// `starts_at`. Without it, it's only shown.
    ///
    /// ```ignore
    /// Field::datetime("starts_at").editable()
    /// ```
    #[must_use]
    pub fn editable(mut self) -> Self {
        if self.kind == Kind::Datetime {
            self.readonly = false;
        } else {
            self.misused_editable = true;
        }
        self
    }

    /// Why `editable` was put where it was, if it shouldn't have been.
    pub(crate) fn bad_editable(&self) -> Option<&'static str> {
        self.misused_editable
            .then_some("only a `datetime` needs `editable`")
    }
}

impl Resource {
    /// `value`, checked for `field`, as its column takes it: one without a
    /// time zone holds UTC and can't be told so.
    pub(crate) fn as_column_takes(&self, field: &Field, value: Value) -> Value {
        let naive = matches!(field.kind, Kind::Datetime | Kind::Stamp)
            && self.repo.time_zoned(&field.key) == Some(false);
        match value {
            Value::String(text) if naive => text.trim_end_matches('Z').into(),
            value => value,
        }
    }
}

/// `text` as a UTC time, `2026-01-31T17:00:00Z`. Without an offset it's taken
/// to be UTC already.
pub(crate) fn utc(text: &str) -> Option<String> {
    let moment = match text.parse::<DateTimeWithTimeZone>() {
        Ok(moment) => moment.naive_utc(),
        // Seconds may be left out, as a browser's input does.
        Err(_) => text
            .parse::<DateTime>()
            .or_else(|_| DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M"))
            .ok()?,
    };
    Some(format!("{}Z", moment.format("%Y-%m-%dT%H:%M:%S%.f")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_time_in_any_zone_as_utc() {
        for (given, kept) in [
            ("2026-01-31T17:00:00Z", "2026-01-31T17:00:00Z"),
            ("2026-02-01T00:00:00+07:00", "2026-01-31T17:00:00Z"),
            ("2026-01-31T17:00:00", "2026-01-31T17:00:00Z"),
            ("2026-01-31T17:00", "2026-01-31T17:00:00Z"),
            ("2026-01-31T17:00:00.250Z", "2026-01-31T17:00:00.250Z"),
        ] {
            assert_eq!(utc(given).as_deref(), Some(kept), "{given}");
        }
        for bad in ["2026-02-30T10:00:00Z", "2026-01-31", "noon", ""] {
            assert_eq!(utc(bad), None, "{bad}");
        }
    }
}
