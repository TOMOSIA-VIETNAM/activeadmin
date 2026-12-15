//! Times of day, without a date or a time zone: what counts as one.

use crate::resource::{Field, Kind};

impl Field {
    /// A time of day, as `18:30`, for a `time` column. It has no date and no
    /// time zone: everyone sees the same time.
    ///
    /// ```ignore
    /// Field::time("opens_at").filterable()
    /// ```
    pub fn time(key: &str) -> Self {
        Self::new(key, Kind::Time)
    }
}

/// `text` as `HH:MM:SS`, keeping any fraction of a second, or `None` if it
/// isn't a time. The seconds may be left out.
pub(crate) fn time_of_day(text: &str) -> Option<String> {
    let (clock, fraction) = match text.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (text, None),
    };
    let within = |part: &str, max: u8| {
        part.len() == 2
            && part.bytes().all(|b| b.is_ascii_digit())
            && part.parse::<u8>().is_ok_and(|n| n <= max)
    };
    let digits =
        |part: &str| (1..=9).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<_> = clock.split(':').collect();
    match (parts.as_slice(), fraction) {
        ([h, m], None) if within(h, 23) && within(m, 59) => Some(format!("{h}:{m}:00")),
        ([h, m, s], fraction)
            if within(h, 23) && within(m, 59) && within(s, 59) && fraction.is_none_or(digits) =>
        {
            Some(text.to_string())
        }
        _ => None,
    }
}

/// One end of a range of times. A last minute given without seconds counts to
/// its end.
pub(crate) fn time_bound(text: &str, upper: bool) -> Option<String> {
    let time = time_of_day(text)?;
    let whole_minute = text.len() == "00:00".len();
    Some(if upper && whole_minute {
        format!("{text}:59.999999")
    } else {
        time
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_times_with_or_without_seconds() {
        assert_eq!(time_of_day("08:30").as_deref(), Some("08:30:00"));
        assert_eq!(time_of_day("23:59:59").as_deref(), Some("23:59:59"));
        assert_eq!(time_of_day("00:00:00.125").as_deref(), Some("00:00:00.125"));
        for bad in [
            "24:00",
            "12:60",
            "12:00:60",
            "8:30",
            "0830",
            "12:00.5",
            "12:00:00.",
            "+1:00",
            "12:00Z",
            "noon",
            "",
        ] {
            assert_eq!(time_of_day(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_range_ends_with_its_last_minute() {
        assert_eq!(time_bound("18:00", false).as_deref(), Some("18:00:00"));
        assert_eq!(
            time_bound("18:00", true).as_deref(),
            Some("18:00:59.999999")
        );
        assert_eq!(time_bound("18:00:00", true).as_deref(), Some("18:00:00"));
    }
}
