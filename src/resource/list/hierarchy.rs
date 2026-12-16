//! Narrowing a list by year, then month, then day.

use serde_json::{json, Value};

use super::filter::instant;
use crate::resource::{Kind, Resource};

/// What `2026`, `2026-03` or `2026-03-15` stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) year: i32,
    pub(crate) month: Option<u32>,
    pub(crate) day: Option<u32>,
}

impl Span {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let number = |part: &str, length: usize| {
            (part.len() == length && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse::<u32>().ok())
                .flatten()
        };
        let parts: Vec<&str> = text.split('-').collect();
        let year = number(parts.first()?, 4)?;
        // Years nobody keeps records in are a typo.
        if !(1000..=9999).contains(&year) || parts.len() > 3 {
            return None;
        }
        let month = match parts.get(1) {
            Some(part) => Some(number(part, 2)?),
            None => None,
        };
        let day = match parts.get(2) {
            Some(part) => Some(number(part, 2)?),
            None => None,
        };
        if month.is_some_and(|m| !(1..=12).contains(&m)) {
            return None;
        }
        if let (Some(m), Some(d)) = (month, day) {
            if !(1..=days_in(year as i32, m)).contains(&d) {
                return None;
            }
        }
        Some(Self {
            year: year as i32,
            month,
            day,
        })
    }

    /// The first and last day it covers, as `YYYY-MM-DD`.
    pub(crate) fn days(&self) -> (String, String) {
        let y = self.year;
        match (self.month, self.day) {
            (None, _) => (format!("{y:04}-01-01"), format!("{y:04}-12-31")),
            (Some(m), None) => (
                format!("{y:04}-{m:02}-01"),
                format!("{y:04}-{m:02}-{:02}", days_in(y, m)),
            ),
            (Some(m), Some(d)) => (
                format!("{y:04}-{m:02}-{d:02}"),
                format!("{y:04}-{m:02}-{d:02}"),
            ),
        }
    }
}

/// How many days `month` of `year` has.
pub(crate) fn days_in(year: i32, month: u32) -> u32 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        _ => 28,
    }
}

impl Resource {
    /// Narrow the list by year, then month, then day: a bar above it, with
    /// only those that have records, and how many. The date is kept in the
    /// address as `?date=2026-03`, and goes with the other filters. `field` is
    /// a [`date`](crate::Field::date) or [`datetime`](crate::Field::datetime).
    ///
    /// ```ignore
    /// orders::resource().date_hierarchy("created_at")
    /// ```
    ///
    /// A `datetime` is cut at midnight UTC, as its range filter is.
    #[must_use]
    pub fn date_hierarchy(mut self, field: &str) -> Self {
        self.date_hierarchy = Some(field.to_string());
        self
    }

    /// What's wrong with the date hierarchy, if anything.
    pub(crate) fn bad_hierarchy(&self) -> Option<String> {
        let key = self.date_hierarchy.as_ref()?;
        let Some(field) = self.fields.iter().find(|f| &f.key == key) else {
            return Some(format!("`date_hierarchy`: no field `{key}`"));
        };
        if !matches!(field.kind, Kind::Date | Kind::Datetime) {
            return Some(format!(
                "`date_hierarchy`: `{key}` needs a `date` or `datetime` field"
            ));
        }
        if field.through.is_some() || field.column.is_some() || field.virtual_input {
            return Some(format!(
                "`date_hierarchy`: `{key}` needs a column of the table itself"
            ));
        }
        None
    }

    /// The two ends of the list's filter for `span`, as the column holds them.
    pub(crate) fn hierarchy_bounds(&self, span: Span) -> Option<(Value, Value)> {
        let field = self
            .fields
            .iter()
            .find(|f| Some(&f.key) == self.date_hierarchy.as_ref())?;
        let (first, last) = span.days();
        Some(match field.kind {
            Kind::Date => (json!(first), json!(last)),
            _ => (json!(instant(&first, false)?), json!(instant(&last, true)?)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_year_a_month_and_a_day() {
        assert_eq!(
            Span::parse("2026"),
            Some(Span {
                year: 2026,
                month: None,
                day: None
            })
        );
        assert_eq!(Span::parse("2026-03").unwrap().days().1, "2026-03-31");
        assert_eq!(Span::parse("2024-02").unwrap().days().1, "2024-02-29");
        assert_eq!(Span::parse("2026-02").unwrap().days().1, "2026-02-28");
        assert_eq!(
            Span::parse("2026-03-15").unwrap().days(),
            ("2026-03-15".into(), "2026-03-15".into())
        );
    }

    #[test]
    fn refuses_what_is_not_a_date() {
        for bad in [
            "",
            "26",
            "2026-13",
            "2026-00",
            "2026-02-30",
            "2026-3",
            "2026-03-1",
            "2026-03-15-01",
            "abcd",
            "0999",
            "2026/03",
        ] {
            assert_eq!(Span::parse(bad), None, "{bad}");
        }
    }
}
