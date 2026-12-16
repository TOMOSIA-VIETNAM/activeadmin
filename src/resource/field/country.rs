use serde::Serialize;
use serde_json::Value;

use crate::{Field, Kind};

use super::Choice;

// Assigned ISO 3166-1 alpha-2 codes, from Debian iso-codes.
const CODES: &str = include_str!("country_codes.txt");

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Country {
    display_code: bool,
    include_blank: Option<bool>,
}

impl Field {
    /// Choose a country or territory, storing its ISO 3166-1 alpha-2 code.
    pub fn country(key: &str) -> Self {
        let mut field = Self::new(key, Kind::Country);
        field.look.country = Some(Country::default());
        field.options = CODES
            .split_ascii_whitespace()
            .map(|code| Choice::new(code, code))
            .collect();
        field
    }

    /// Display the country code in lists and on record pages.
    #[must_use]
    pub fn display_code(mut self) -> Self {
        self.look
            .country
            .get_or_insert_with(Country::default)
            .display_code = true;
        self
    }

    /// Control whether a user can choose an empty select or country on the form.
    #[must_use]
    pub fn include_blank(mut self, include: bool) -> Self {
        if self.kind == Kind::Select {
            self.select_blank = Some(include);
            return self;
        }
        self.look
            .country
            .get_or_insert_with(Country::default)
            .include_blank = Some(include);
        self
    }

    pub(crate) fn country_code(value: &Value) -> Option<String> {
        let code = value.as_str()?.trim().to_ascii_uppercase();
        CODES
            .split_ascii_whitespace()
            .any(|known| known == code)
            .then_some(code)
    }

    pub(crate) fn bad_country(&self) -> Option<&'static str> {
        let options = self.look.country.as_ref()?;
        if self.kind != Kind::Country || (self.required && options.include_blank == Some(true)) {
            return Some("country options need a country field, and `include_blank(true)` needs an optional field");
        }
        if self.default.as_ref().is_some_and(|value| {
            if value.is_null() {
                self.required
            } else {
                Self::country_code(value).is_none_or(|code| Some(code.as_str()) != value.as_str())
            }
        }) {
            return Some("`country` needs an assigned uppercase alpha-2 code as its default");
        }
        None
    }
}
