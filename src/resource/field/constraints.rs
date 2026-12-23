//! The ready-made rules: lengths, ranges, patterns and uniqueness.

use regex::Regex;
use serde_json::Value;

use crate::{
    i18n::Messages,
    resource::{Field, Kind},
};

/// What a field's values must satisfy.
#[derive(Clone, Debug, Default)]
pub(crate) struct Constraints {
    min_len: Option<usize>,
    max_len: Option<usize>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    /// A pattern that doesn't compile is kept as its error, for `mount` to
    /// report.
    pattern: Option<Result<Regex, String>>,
    pub(crate) unique: Option<Unique>,
}

impl Constraints {
    pub(crate) fn step(&self) -> Option<f64> {
        self.step
    }
}

/// No two records may hold the same value.
#[derive(Clone, Debug)]
pub(crate) struct Unique {
    /// Only among records with the same value in this column.
    pub(crate) within: Option<String>,
}

/// Why a value was refused: a message or its key, and what to fill into it.
#[derive(Debug, PartialEq)]
pub(crate) struct Complaint {
    key: String,
    filling: Option<(&'static str, String)>,
}

impl Complaint {
    fn with(key: &str, name: &'static str, value: impl ToString) -> Self {
        Self {
            key: key.to_string(),
            filling: Some((name, value.to_string())),
        }
    }

    /// The message in the user's language, about the field called `label`.
    pub(crate) fn words(&self, messages: &Messages, label: &str) -> String {
        let mut values = vec![("field", label)];
        if let Some((name, value)) = &self.filling {
            values.push((name, value));
        }
        messages.t(&self.key, &values)
    }
}

impl From<&str> for Complaint {
    fn from(key: &str) -> Self {
        key.to_string().into()
    }
}

impl From<String> for Complaint {
    fn from(key: String) -> Self {
        Self { key, filling: None }
    }
}

impl Constraints {
    /// The rule that a list of `count` items breaks, if any: `min` and `max`
    /// are numbers of items. Having none while `required` is a rule of its own.
    pub(crate) fn check_count(&self, count: usize, required: bool) -> Option<Complaint> {
        if count == 0 && required && self.min.is_none_or(|min| min <= 1.0) {
            return Some("errors.required".into());
        }
        if let Some(min) = self.min.filter(|min| (count as f64) < *min) {
            return Some(Complaint::with("errors.too_few_items", "min", min));
        }
        self.max
            .filter(|max| (count as f64) > *max)
            .map(|max| Complaint::with("errors.too_many_items", "max", max))
    }

    /// The first rule a value breaks, if any. Uniqueness needs the database,
    /// so it's checked when the record is written.
    pub(crate) fn check(&self, value: &Value) -> Result<(), Complaint> {
        if let Some(text) = value.as_str() {
            let length = text.chars().count();
            if let Some(min) = self.min_len.filter(|min| length < *min) {
                return Err(Complaint::with("errors.too_short", "count", min));
            }
            if let Some(max) = self.max_len.filter(|max| length > *max) {
                return Err(Complaint::with("errors.too_long", "count", max));
            }
            if let Some(Ok(pattern)) = &self.pattern {
                if !pattern.is_match(text) {
                    return Err("errors.bad_format".into());
                }
            }
        }
        if let Some(number) = value.as_f64() {
            if let Some(min) = self.min.filter(|min| number < *min) {
                return Err(Complaint::with("errors.too_small", "min", min));
            }
            if let Some(max) = self.max.filter(|max| number > *max) {
                return Err(Complaint::with("errors.too_big", "max", max));
            }
            if let Some(step) = self.step {
                // Counted from `min`, as a browser's number input does.
                let steps = (number - self.min.unwrap_or(0.0)) / step;
                if (steps - steps.round()).abs() > 1e-9 * steps.abs().max(1.0) {
                    return Err(Complaint::with("errors.not_in_steps", "step", step));
                }
            }
        }
        Ok(())
    }
}

impl Field {
    /// At least this many characters. For text, email and password fields.
    #[must_use]
    pub fn min_len(mut self, characters: usize) -> Self {
        self.constraints.min_len = Some(characters);
        self
    }

    /// At most this many characters. For text, email and password fields.
    #[must_use]
    pub fn max_len(mut self, characters: usize) -> Self {
        self.constraints.max_len = Some(characters);
        self
    }

    /// A number no smaller than this.
    #[must_use]
    pub fn min(mut self, lowest: impl Into<f64>) -> Self {
        let lowest = lowest.into();
        self.constraints.min = Some(lowest);
        if let Some(slider) = &mut self.look.slider {
            slider.min = lowest;
        }
        self
    }

    /// A number no larger than this.
    #[must_use]
    pub fn max(mut self, highest: impl Into<f64>) -> Self {
        let highest = highest.into();
        self.constraints.max = Some(highest);
        if self.kind == Kind::Stars {
            self.stars_max = Some(highest);
        }
        if let Some(slider) = &mut self.look.slider {
            slider.max = highest;
        }
        self
    }

    /// A number that goes up in steps of this, counted from
    /// [`min`](Field::min), or from 0 without one.
    ///
    /// ```ignore
    /// Field::number("quantity").min(0).step(5)
    /// ```
    #[must_use]
    pub fn step(mut self, size: impl Into<f64>) -> Self {
        let size = size.into();
        self.constraints.step = Some(size);
        // A bar's slider has to move by it.
        if let Some(bar) = &mut self.look.bar {
            bar.step = Some(size);
        }
        if let Some(slider) = &mut self.look.slider {
            slider.step = Some(size);
        }
        self
    }

    /// Text that matches a regular expression. It may match anywhere in the
    /// value unless anchored with `^` and `$`. For text, email and password
    /// fields.
    ///
    /// ```ignore
    /// Field::text("sku").pattern(r"^[A-Z0-9-]+$")
    /// ```
    #[must_use]
    pub fn pattern(mut self, regex: &str) -> Self {
        self.constraints.pattern = Some(Regex::new(regex).map_err(|e| e.to_string()));
        self
    }

    /// No two records may hold the same value. Every record counts, including
    /// ones the user can't see. Blank values don't clash.
    ///
    /// The check runs just before saving, so keep a unique index in the
    /// database too: it's what stops two people saving at the same moment, and
    /// the panel shows its refusal under the field as well.
    #[must_use]
    pub fn unique(mut self) -> Self {
        self.constraints.unique = Some(Unique { within: None });
        self
    }

    /// Unique among the records that share the same `column`.
    ///
    /// ```ignore
    /// // two shops may each have a "summer-sale"
    /// Field::text("slug").unique_within("shop_id")
    /// ```
    #[must_use]
    pub fn unique_within(mut self, column: &str) -> Self {
        self.constraints.unique = Some(Unique {
            within: Some(column.to_string()),
        });
        self
    }

    /// What's wrong with the rules declared on this field, if anything.
    pub(crate) fn bad_constraint(&self) -> Option<String> {
        let rules = &self.constraints;
        if let Some(wrong) = self
            .bad_image()
            .or_else(|| self.bad_stars())
            .or_else(|| self.bad_avatar())
            .or_else(|| self.bad_country())
            .or_else(|| self.bad_checkbox_group())
        {
            return Some(wrong.into());
        }
        if self.kind == Kind::Stars && (rules.min.is_some() || rules.step.is_some()) {
            return Some("`stars` uses whole ratings and only takes a `max`".into());
        }
        if !self.kind.takes_text_rules()
            && (rules.min_len.is_some() || rules.max_len.is_some() || rules.pattern.is_some())
        {
            return Some("only text can have a length or a pattern".into());
        }
        if self.is_list() && rules.step.is_some() {
            return Some("a `repeater` or `blocks` has no `step`".into());
        }
        if !matches!(
            self.kind,
            Kind::Number | Kind::Money | Kind::Repeater | Kind::Blocks | Kind::Range | Kind::Stars
        ) && (rules.min.is_some() || rules.max.is_some() || rules.step.is_some())
        {
            return Some(
                "only a number or money can have a `min`, `max` or `step` (a repeater \
                 or blocks, a `min` and `max`)"
                    .into(),
            );
        }
        if rules
            .step
            .is_some_and(|step| !(step > 0.0 && step.is_finite()))
        {
            return Some("its `step` must be above 0".into());
        }
        if matches!((rules.min_len, rules.max_len), (Some(min), Some(max)) if min > max)
            || matches!((rules.min, rules.max), (Some(min), Some(max)) if min > max)
        {
            return Some("its minimum is above its maximum".into());
        }
        if let Some(Err(error)) = &rules.pattern {
            return Some(format!("bad pattern: {error}"));
        }
        if rules.unique.is_some() && !self.kind.can_be_unique() {
            return Some("this kind of field can't be unique".into());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn counts_characters_not_bytes() {
        let field = Field::text("name").min_len(3).max_len(4);
        assert!(field.constraints.check(&json!("Đào")).is_ok());
        assert!(field.constraints.check(&json!("Đà")).is_err());
        assert!(field.constraints.check(&json!("Đàooo")).is_err());
    }

    #[test]
    fn a_range_includes_its_ends() {
        let field = Field::number("qty").min(0).max(9.5);
        for good in [json!(0), json!(9.5)] {
            assert!(field.constraints.check(&good).is_ok(), "{good}");
        }
        for bad in [json!(-1), json!(10)] {
            assert!(field.constraints.check(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn steps_are_counted_from_the_minimum() {
        let field = Field::number("price").min(0.1).step(0.2);
        for good in [json!(0.1), json!(0.3), json!(0.7)] {
            assert!(field.constraints.check(&good).is_ok(), "{good}");
        }
        assert!(field.constraints.check(&json!(0.4)).is_err());
    }
}
