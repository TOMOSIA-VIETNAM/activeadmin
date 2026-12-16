use serde_json::Value;

use crate::{i18n::Messages, Field, Kind};

const DEFAULT_MAX: f64 = 5.0;
const MAX_STARS: f64 = 50.0;

impl Field {
    /// A whole-star rating. Zero clears an optional rating.
    pub fn stars(key: &str) -> Self {
        Self::new(key, Kind::Stars).max(DEFAULT_MAX)
    }

    pub(crate) fn bad_stars(&self) -> Option<&'static str> {
        if self.kind != Kind::Stars {
            return None;
        }
        let max = self.stars_max.unwrap_or(DEFAULT_MAX);
        if !(1.0..=MAX_STARS).contains(&max) || max.fract() != 0.0 {
            return Some("`stars` needs a whole `max` from 1 to 50");
        }
        if self
            .default
            .as_ref()
            .is_some_and(|value| self.coerce_stars(Some(value)).is_err())
        {
            return Some("`stars` has an invalid default rating");
        }
        None
    }

    pub(crate) fn coerce_stars(&self, value: Option<&Value>) -> Result<Value, &'static str> {
        let number = match value {
            None | Some(Value::Null) => 0.0,
            Some(Value::Number(number)) => number.as_f64().ok_or("errors.invalid_stars")?,
            Some(Value::String(text)) => text.trim().parse().map_err(|_| "errors.invalid_stars")?,
            _ => return Err("errors.invalid_stars"),
        };
        if !(0.0..=self.stars_max.unwrap_or(DEFAULT_MAX)).contains(&number) || number.fract() != 0.0
        {
            return Err("errors.invalid_stars");
        }
        if self.required && number == 0.0 {
            return Err("errors.required");
        }
        Ok(Value::from(number as i64))
    }

    pub(crate) fn stars_text(&self, value: &Value, messages: &Messages) -> String {
        if value.as_f64() == Some(0.0) || value.as_str() == Some("0") {
            return messages.t("stars.unrated", &[]);
        }
        let value = value
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| value.to_string());
        messages.t(
            "stars.rating",
            &[
                ("value", &value),
                ("max", &self.stars_max.unwrap_or(DEFAULT_MAX).to_string()),
            ],
        )
    }
}
