//! How the panel writes dates and times, one rule for the screen and the CSV.
//!
//! Times are stored in UTC. By default the panel shows them in the browser's
//! time zone, in the browser's own style, and the CSV writes UTC. An app can
//! name a time zone and formats instead, and then everywhere agrees.

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;

/// What a format may hold: the same on the screen (`frontend/src/lib/datetime.ts`)
/// and in the CSV, and in every language.
const LETTERS: &str = "YymdeHMS";

#[derive(Clone, Debug, Default)]
pub(crate) struct Display {
    pub(crate) timezone: Option<Tz>,
    pub(crate) date: Option<String>,
    pub(crate) date_time: Option<String>,
}

/// Why `format` can't be used, if it can't: only `%Y %y %m %d %e %H %M %S` and
/// `%%` are understood, and it has to say something.
pub(crate) fn bad_format(format: &str) -> Option<String> {
    if format.trim().is_empty() {
        return Some("it is empty".into());
    }
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            continue;
        }
        match chars.next() {
            Some('%') => {}
            Some(letter) if LETTERS.contains(letter) => {}
            Some(other) => {
                return Some(format!(
                    "`%{other}` isn't understood; use %Y %y %m %d %e %H %M %S or %%"
                ))
            }
            None => return Some("it ends in a lone `%`".into()),
        }
    }
    None
}

impl Display {
    /// What the interface needs to write the same.
    pub(crate) fn json(&self) -> Value {
        json!({
            "timezone": self.timezone.map(|tz| tz.name()),
            "date_format": self.date,
            "date_time_format": self.date_time,
        })
    }

    /// `stored`, a moment as the column holds it, as the panel writes it; `None`
    /// where the app asked for nothing, which leaves the stored text.
    pub(crate) fn moment(&self, stored: &str) -> Option<String> {
        if self.timezone.is_none() && self.date_time.is_none() {
            return None;
        }
        let at = instant(stored)?;
        let tz = self.timezone.unwrap_or(Tz::UTC);
        let local = at.with_timezone(&tz).naive_local();
        let format = self.date_time.as_deref().unwrap_or("%Y-%m-%d %H:%M:%S");
        Some(write(format, &local))
    }

    /// A calendar day, `2026-01-31`, as the panel writes it.
    pub(crate) fn day(&self, stored: &str) -> Option<String> {
        Self::formatted_day(stored, self.date.as_deref()?)
    }

    pub(crate) fn formatted_day(stored: &str, format: &str) -> Option<String> {
        let day = NaiveDate::parse_from_str(stored, "%Y-%m-%d").ok()?;
        Some(write(format, &day.and_hms_opt(0, 0, 0)?))
    }
}

/// A stored moment: with an offset, or without one, which is UTC.
fn instant(text: &str) -> Option<DateTime<Utc>> {
    if let Ok(at) = DateTime::parse_from_rfc3339(text) {
        return Some(at.with_timezone(&Utc));
    }
    let naive = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").ok()?;
    Some(Utc.from_utc_datetime(&naive))
}

/// `format`, already checked by [`bad_format`], filled in from `at`.
fn write(format: &str, at: &NaiveDateTime) -> String {
    use chrono::{Datelike, Timelike};
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('Y') => out.push_str(&format!("{:04}", at.year())),
            Some('y') => out.push_str(&format!("{:02}", at.year().rem_euclid(100))),
            Some('m') => out.push_str(&format!("{:02}", at.month())),
            Some('d') => out.push_str(&format!("{:02}", at.day())),
            Some('e') => out.push_str(&format!("{:>2}", at.day())),
            Some('H') => out.push_str(&format!("{:02}", at.hour())),
            Some('M') => out.push_str(&format!("{:02}", at.minute())),
            Some('S') => out.push_str(&format!("{:02}", at.second())),
            Some('%') | None => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

impl ActiveAdmin {
    pub(crate) fn check_display(&self) -> Result<()> {
        if let Some(name) = &self.timezone {
            if name.parse::<chrono_tz::Tz>().is_err() {
                return Err(Error::Message(format!(
                    "activeadmin: `timezone` `{name}` isn't a time zone name such as `Asia/Ho_Chi_Minh`"
                )));
            }
        }
        for (what, format) in [
            ("date_format", &self.date_format),
            ("date_time_format", &self.date_time_format),
        ] {
            if let Some(wrong) = format.as_deref().and_then(crate::display::bad_format) {
                return Err(Error::Message(format!("activeadmin: `{what}`: {wrong}")));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(zone: &str, date_time: Option<&str>) -> Display {
        Display {
            timezone: Some(zone.parse().unwrap()),
            date: None,
            date_time: date_time.map(String::from),
        }
    }

    #[test]
    fn a_moment_is_written_in_the_zone_asked_for() {
        let vn = display("Asia/Ho_Chi_Minh", None);
        assert_eq!(
            vn.moment("2026-01-31T17:00:00Z").as_deref(),
            Some("2026-02-01 00:00:00")
        );
        // A column without a zone holds UTC.
        assert_eq!(
            vn.moment("2026-01-31T17:00:00").as_deref(),
            Some("2026-02-01 00:00:00")
        );
    }

    #[test]
    fn summer_time_is_followed() {
        let ny = display("America/New_York", Some("%d/%m/%Y %H:%M"));
        assert_eq!(
            ny.moment("2026-01-15T12:00:00Z").as_deref(),
            Some("15/01/2026 07:00")
        );
        assert_eq!(
            ny.moment("2026-07-15T12:00:00Z").as_deref(),
            Some("15/07/2026 08:00")
        );
    }

    #[test]
    fn a_day_has_no_zone() {
        let shown = Display {
            date: Some("%e.%m.%y".into()),
            ..Display::default()
        };
        assert_eq!(shown.day("2026-01-05").as_deref(), Some(" 5.01.26"));
        assert_eq!(Display::default().day("2026-01-05"), None);
    }

    #[test]
    fn nothing_asked_for_leaves_the_stored_text() {
        assert_eq!(Display::default().moment("2026-01-31T17:00:00Z"), None);
    }

    #[test]
    fn only_what_both_sides_write_alike_is_allowed() {
        assert_eq!(bad_format("%d/%m/%Y %H:%M:%S 100%%"), None);
        for wrong in ["", "  ", "%B", "%A %d", "%-d", "%", "%Z"] {
            assert!(bad_format(wrong).is_some(), "{wrong:?}");
        }
    }
}
