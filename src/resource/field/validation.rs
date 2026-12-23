//! Checking submitted values and converting them to what the columns expect.

use crate::resource::field::{time_of_day, utc};
use crate::Id;
use serde_json::{Map, Value};
use std::collections::HashSet;

use crate::i18n::Messages;
use crate::resource::{rich_text, Field, Kind, Resource};

use super::constraints::Complaint;

/// Most records a many-to-many field can hold.
const MAX_LINKS: usize = 500;

/// What kind of write is being checked.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Write {
    /// A new record. Fields absent from the input take their default.
    Create,
    /// The whole record: absent fields count as blank.
    Replace,
    /// Only the fields in the input change.
    Patch,
}

impl Resource {
    /// Validate editable fields, reporting all problems at once. Keys the
    /// resource doesn't declare as editable are dropped.
    pub(crate) fn check_input(
        &self,
        input: &Map<String, Value>,
        messages: &Messages,
        write: Write,
        before: Option<&Value>,
    ) -> Result<Map<String, Value>, Map<String, Value>> {
        let mut clean = Map::new();
        let mut errors = Map::new();
        for field in &self.fields {
            if field.kind == Kind::Heading && input.contains_key(&field.key) {
                let label = messages.field_label(self, field);
                errors.insert(
                    field.key.clone(),
                    messages
                        .t("errors.heading_readonly", &[("field", &label)])
                        .into(),
                );
                continue;
            }
            if field.kind == Kind::Array
                && field.compute.is_some()
                && input.contains_key(&field.key)
            {
                let label = messages.field_label(self, field);
                errors.insert(
                    field.key.clone(),
                    messages
                        .t("errors.array_readonly", &[("field", &label)])
                        .into(),
                );
                continue;
            }
            if field.kind == Kind::RecordLink && input.contains_key(&field.key) {
                let label = messages.field_label(self, field);
                errors.insert(
                    field.key.clone(),
                    messages
                        .t("errors.record_link_readonly", &[("field", &label)])
                        .into(),
                );
                continue;
            }
            if field.kind == Kind::Preview && input.contains_key(&field.key) {
                errors.insert(
                    field.key.clone(),
                    messages.t("errors.preview_readonly", &[]).into(),
                );
                continue;
            }
            if field.derivation.is_some() {
                continue;
            }
            let default = field.default.as_ref().filter(|_| write == Write::Create);
            if !field.writable() {
                if let Some(default) = default {
                    clean.insert(field.key.clone(), field.storage_value(default.clone()));
                }
                continue;
            }
            let submitted = input.get(&field.key);
            let parsed = field.parse_input(submitted, default);
            let submitted = parsed.as_ref().or(submitted);
            if write == Write::Patch && submitted.is_none() {
                continue;
            }
            // A blank password on an existing record means "keep it".
            if field.kind == Kind::Password && write != Write::Create && is_blank(submitted) {
                continue;
            }
            // An untouched JSON field comes back from the panel with its big
            // numbers in quotes: the stored value stays.
            if field.kind == Kind::Json
                && write != Write::Create
                && before.is_some_and(|row| only_quoted(submitted, &row[field.key.as_str()]))
            {
                continue;
            }
            // These types keep their stored value when a replacement leaves them out.
            if (field.holds_files()
                || field.focal_of.is_some()
                || field.any_item(Field::holds_files)
                // Blocks no longer declared can only be kept, not sent.
                || field.kind == Kind::Blocks
                || matches!(
                    field.kind,
                    Kind::Hidden | Kind::Location | Kind::BelongsToAny
                ))
                && write == Write::Replace
                && submitted.is_none()
            {
                continue;
            }
            // With no column, blank is nothing, and an unchecked box is "no".
            // A value of another record is held to that record's rules there.
            let nullable = match field.virtual_input {
                true => field.kind != Kind::Boolean,
                false if field.through.is_some() => true,
                false => self.field_nullable(field).unwrap_or(false),
            };
            if field.kind == Kind::Stamp {
                let stored = before.map(|row| &row[field.key.as_str()]);
                match field.stamped(submitted.or(default), stored) {
                    Ok(value) => {
                        clean.insert(field.key.clone(), self.as_column_takes(field, value));
                    }
                    Err(complaint) => {
                        let label = messages.field_label(self, field);
                        errors.insert(field.key.clone(), complaint.words(messages, &label).into());
                    }
                }
                continue;
            }
            if !field.translations.is_empty() {
                match self.check_translations(field, submitted.or(default), nullable, messages) {
                    Ok(value) => {
                        clean.insert(field.key.clone(), value);
                    }
                    Err(found) => errors.extend(found),
                }
                continue;
            }
            if field.is_list() {
                let stored = before.map(|row| &row[field.key.as_str()]);
                match self.check_items(field, submitted.or(default), stored, nullable, messages) {
                    Ok(items) => {
                        clean.insert(field.key.clone(), items);
                    }
                    Err(found) => errors.extend(found),
                }
                continue;
            }
            let range = self
                .repo
                .integer_range(&field.key)
                .filter(|_| field.through.is_none());
            let accepted = field
                .check_value(submitted.or(default), nullable, range)
                .and_then(|value| {
                    // Only what was uploaded here, so nobody can point a
                    // record at some other file and download it.
                    let strays = field
                        .files_in(&value)
                        .iter()
                        .any(|path| !self.is_upload(&field.key, path));
                    if strays {
                        return Err("errors.invalid".into());
                    }
                    let value = self.as_column_takes(field, field.storage_value(value));
                    let linked = field.kind == Kind::BelongsTo && !value.is_null();
                    if field.kind == Kind::BelongsToAny {
                        return Ok(self.typed_reference(field, value));
                    }
                    match self.repo.id_kind(&field.key).filter(|_| linked) {
                        Some(kind) => kind
                            .read(&value)
                            .map(Value::from)
                            .ok_or_else(|| "errors.invalid".into()),
                        None => Ok(value),
                    }
                });
            match accepted {
                Ok(value) => {
                    clean.insert(field.key.clone(), value);
                }
                Err(complaint) => {
                    let label = messages.field_label(self, field);
                    let message = complaint.words(messages, &label);
                    errors.insert(field.key.clone(), message.into());
                }
            }
        }
        self.fill_derivations(&mut clean, &mut errors, before, messages);
        if errors.is_empty() {
            Ok(clean)
        } else {
            Err(errors)
        }
    }
}

impl Field {
    pub(crate) fn parse_input(
        &self,
        submitted: Option<&Value>,
        default: Option<&Value>,
    ) -> Option<Value> {
        match submitted.or(default) {
            Some(value) if self.clears_value(value) => Some(Value::Null),
            _ => submitted.and_then(|sent| self.parsed(sent)),
        }
    }

    /// Whether `sent` says what's already `stored`.
    pub(crate) fn unchanged(&self, sent: &Value, stored: &Value) -> bool {
        // A password is stored hashed, so only a blank leaves it.
        if self.kind == Kind::Password {
            return is_blank(Some(sent));
        }
        let presented = self.option_value(stored);
        let stored = &*presented;
        let plain = |value: &Value| match value {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            // The order links were picked in doesn't matter.
            Value::Array(items) => {
                let mut items: Vec<String> = items.iter().map(Value::to_string).collect();
                items.sort();
                items.join(",")
            }
            // Big whole numbers that differ become one and the same as floats.
            Value::Number(n) if n.is_f64() => {
                n.as_f64().map_or_else(|| n.to_string(), |n| n.to_string())
            }
            other => other.to_string(),
        };
        // One moment can be written several ways.
        let moment = |value: &Value| value.as_str().and_then(utc);
        if self.kind == Kind::Datetime && moment(sent).is_some() {
            return moment(sent) == moment(stored);
        }
        sent == stored || plain(sent) == plain(stored)
    }
}

/// Whether `sent` is `stored` with its big numbers in quotes, and no other change.
fn only_quoted(sent: Option<&Value>, stored: &Value) -> bool {
    let sent = match sent {
        Some(Value::String(text)) => serde_json::from_str(text).ok(),
        other => other.cloned(),
    };
    let quoted = quote_big(stored);
    quoted != *stored && sent == Some(quoted)
}

/// `value` with the whole numbers beyond 2^53 as strings.
fn quote_big(value: &Value) -> Value {
    match value {
        Value::Number(n)
            if n.as_i64()
                .map_or_else(|| n.is_u64(), |n| n.unsigned_abs() > 9_007_199_254_740_991) =>
        {
            n.to_string().into()
        }
        Value::Array(items) => items.iter().map(quote_big).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), quote_big(value)))
            .collect(),
        other => other.clone(),
    }
}

/// Reject numbers an integer column can't hold: fractions and overflows.
fn fits(value: Value, range: Option<(i128, i128)>) -> Result<Value, &'static str> {
    let (Some((min, max)), Value::Number(n)) = (range, &value) else {
        return Ok(value);
    };
    let whole = n
        .as_i64()
        .map(i128::from)
        .or_else(|| n.as_u64().map(i128::from));
    match whole {
        Some(n) if (min..=max).contains(&n) => Ok(value),
        _ => Err("errors.invalid"),
    }
}

/// Validate what was typed into an action's form. There's no column behind
/// these fields, so only `required` decides whether one may be blank.
pub(crate) fn validate_input(
    resource: &Resource,
    fields: &[Field],
    input: &Map<String, Value>,
    messages: &Messages,
) -> Result<Map<String, Value>, Map<String, Value>> {
    validate_labelled(fields, input, messages, |field| {
        messages.field_label(resource, field)
    })
}

/// [`validate_input`], with the label each message is about given by `label`.
pub(crate) fn validate_labelled(
    fields: &[Field],
    input: &Map<String, Value>,
    messages: &Messages,
    label: impl Fn(&Field) -> String,
) -> Result<Map<String, Value>, Map<String, Value>> {
    let mut clean = Map::new();
    let mut errors = Map::new();
    for field in fields {
        let value = input.get(&field.key).or(field.default.as_ref());
        // A checkbox is never blank: untouched means "no".
        let nullable = !field.required && field.kind != Kind::Boolean;
        match field.check_value(value, nullable, None) {
            Ok(value) => {
                clean.insert(field.key.clone(), value);
            }
            Err(complaint) => {
                let label = label(field);
                let message = complaint.words(messages, &label);
                errors.insert(field.key.clone(), message.into());
            }
        }
    }
    if errors.is_empty() {
        Ok(clean)
    } else {
        Err(errors)
    }
}

pub(super) fn is_blank(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        Some(_) => false,
    }
}

/// `name@domain`, without spaces. Anything stricter rejects real addresses.
pub(super) fn is_email(text: &str) -> bool {
    !text.contains(char::is_whitespace)
        && text.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty() && !domain.is_empty() && !domain.contains('@')
        })
}

/// A real calendar day written `YYYY-MM-DD`.
pub(in crate::resource) fn is_date(text: &str) -> bool {
    let parts: Vec<_> = text.split('-').collect();
    let [year, month, day] = parts[..] else {
        return false;
    };
    let number = |part: &str, length: usize| {
        (part.len() == length && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    let (Some(year), Some(month), Some(day)) = (number(year, 4), number(month, 2), number(day, 2))
    else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

impl Field {
    /// Everything a submitted value goes through: conversion, the column's
    /// limits, the ready-made rules, the app's own, then hashing.
    pub(crate) fn check_value(
        &self,
        value: Option<&Value>,
        nullable: bool,
        range: Option<(i128, i128)>,
    ) -> Result<Value, Complaint> {
        let value = self.coerce(value, nullable)?;
        let value = fits(value, range)?;
        if !value.is_null() && value != "" {
            // Each end of a range is a number of its own.
            if self.kind == Kind::Range {
                for end in value.as_array().into_iter().flatten() {
                    self.constraints.check(end)?;
                }
            }
            self.constraints.check(&value)?;
            self.rules.check(&value)?;
        }
        Ok(self.hashed(value)?)
    }

    /// A list of ids, without repeats. Nothing at all means an empty list.
    fn coerce_ids(&self, value: Option<&Value>) -> Result<Value, &'static str> {
        let items = match value {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(items)) => items,
            Some(_) => return Err("errors.invalid"),
        };
        let mut ids = Vec::new();
        let mut seen = HashSet::new();
        for item in items {
            let id = Id::guess(item).ok_or("errors.invalid")?;
            if seen.insert(id) {
                ids.push(id);
            }
        }
        if ids.len() > MAX_LINKS {
            Err("errors.invalid")
        } else if ids.is_empty() && self.required {
            Err("errors.required")
        } else {
            Ok(ids.into_iter().map(Value::from).collect())
        }
    }

    /// Run a password through its hash function. Other values pass through.
    fn hashed(&self, value: Value) -> Result<Value, &'static str> {
        // What isn't stored is for the app's code to read.
        if self.virtual_input {
            return Ok(value);
        }
        match (&self.hasher, &value) {
            (Some(hasher), Value::String(plain)) => hasher
                .hash(plain)
                .map(Value::from)
                .map_err(|_| "errors.invalid"),
            _ => Ok(value),
        }
    }

    /// Check a submitted value and convert it to what the column expects.
    /// On failure, returns the message key.
    fn coerce(&self, value: Option<&Value>, nullable: bool) -> Result<Value, &'static str> {
        if self.kind == Kind::Stars {
            return self.coerce_stars(value.filter(|_| !is_blank(value)));
        }
        if self.kind == Kind::ManyToMany {
            return self.coerce_ids(value);
        }
        if self.kind == Kind::Tags {
            return self.coerce_tags(value, nullable);
        }
        if self.kind == Kind::Range {
            return self.coerce_range(value, nullable);
        }
        if self.kind == Kind::BooleanGroup {
            return self.coerce_boolean_group(value);
        }
        if matches!(self.kind, Kind::MultiSelect | Kind::CheckboxList) {
            return self.coerce_choices(value, nullable);
        }
        if self.kind == Kind::Files {
            return self.coerce_files(value, nullable);
        }
        if self.focal_of.is_some() {
            return Self::coerce_focal_point(value);
        }
        // Formatted text is judged by what's left once it's cleaned: markup
        // around nothing is blank.
        let cleaned;
        let value = match (self.kind, value) {
            (Kind::Text, Some(Value::String(html))) if self.as_html => {
                cleaned = rich_text::clean(html).into();
                Some(&cleaned)
            }
            (Kind::RichText, Some(Value::String(html))) => {
                let safe = self.clean_html(html);
                let empty = rich_text::plain_text(&safe).is_empty() && !safe.contains("<img ");
                cleaned = Value::String(if empty { String::new() } else { safe });
                Some(&cleaned)
            }
            _ => value,
        };
        let blank = is_blank(value);
        if blank && self.select_blank == Some(false) {
            return Err("errors.required");
        }
        // An untouched checkbox sends nothing: that's "no".
        if blank && self.kind == Kind::Boolean && !nullable {
            return Ok(Value::Bool(false));
        }
        if blank {
            let text = self.kind.blank_is_empty_text()
                || self.hidden_value == Some(super::hidden::HiddenValue::Text);
            return match (self.required, nullable) {
                (false, true) => Ok(Value::Null),
                (false, false) if text => Ok(Value::String(String::new())),
                _ => Err("errors.required"),
            };
        }
        let value = value.expect("not blank");
        // What the form sends while two rows share a key, or a row has none.
        if self.kind == Kind::KeyValue && value.is_array() {
            return Err("errors.key_rows");
        }
        let converted = match self.kind {
            Kind::Text
            | Kind::Textarea
            | Kind::Markdown
            | Kind::Password
            | Kind::File
            | Kind::RichText => value.is_string().then(|| value.clone()),
            Kind::Code => value
                .as_str()
                .filter(|text| self.look.language.is_none_or(|l| l.accepts(text)))
                .map(Value::from),
            Kind::KeyValue => value
                .as_object()
                .filter(|pairs| self.fits_pairs(pairs))
                .map(|_| value.clone()),
            Kind::Email | Kind::Gravatar => value
                .as_str()
                .map(str::trim)
                .filter(|v| is_email(v))
                .map(Value::from),
            Kind::Date => {
                let day = value
                    .as_str()
                    .filter(|day| is_date(day))
                    .ok_or("errors.invalid")?;
                if self
                    .date_picker
                    .as_ref()
                    .is_some_and(|picker| !picker.allows(day))
                {
                    return Err("errors.date_picker");
                }
                Some(day.into())
            }
            Kind::Time => value.as_str().and_then(time_of_day).map(Value::from),
            Kind::Datetime => value.as_str().and_then(utc).map(Value::from),
            Kind::Color => Self::as_color(value),
            Kind::Country => {
                return Self::country_code(value)
                    .map(Value::from)
                    .ok_or("errors.country_code")
            }
            Kind::ExternalImage => return Self::image_url(value).ok_or("errors.image_url"),
            Kind::Area => return super::area::checked(value).ok_or("errors.area"),
            Kind::Array => return super::array::checked(value).ok_or("errors.array_rows"),
            Kind::BelongsToAny => {
                return self
                    .reference
                    .as_ref()
                    .and_then(|reference| reference.parse(value))
                    .ok_or("errors.reference")
            }
            Kind::Location => {
                return super::location::Point::read(value)
                    .map(|point| Value::String(point.text()))
                    .ok_or("errors.location")
            }
            Kind::Hidden => {
                return self
                    .hidden_value
                    .and_then(|kind| kind.accept(value))
                    .ok_or("errors.hidden_value")
            }
            // The form sends text; API clients may send JSON itself.
            // Never here: a list is checked by `check_items`, and a stamp by
            // `stamped`.
            Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Stamp
            | Kind::Range
            | Kind::Stars => None,
            Kind::Json => match value {
                Value::String(text) => serde_json::from_str(text).ok(),
                other => Some(other.clone()),
            },
            // Computed is never submitted; lists of ids are handled above.
            Kind::Computed
            | Kind::Preview
            | Kind::ManyToMany
            | Kind::Aggregate
            | Kind::Tags
            | Kind::Files
            | Kind::MultiSelect
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::RecordLink => None,
            Kind::Money => match value {
                Value::Number(n) => n.as_i64().map(Value::from),
                Value::String(s) => s.trim().parse::<i64>().ok().map(Value::from),
                _ => None,
            },
            Kind::Number => match value {
                Value::Number(_) => Some(value.clone()),
                Value::String(s) => s.trim().parse::<i64>().ok().map(Value::from).or_else(|| {
                    if let Ok(n) = s.trim().parse::<u64>() {
                        return Some(n.into());
                    }
                    s.trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                        .map(Value::from)
                }),
                _ => None,
            },
            Kind::BelongsTo => Id::guess(value).map(Value::from),
            Kind::Boolean => self.boolean_value(value).map(Value::from),
            // What suits this record is asked for afterwards, by `unoffered`.
            Kind::Select | Kind::Status => self
                .select_key(value)
                .filter(|v| {
                    !self.depends_on.is_empty() || self.options.iter().any(|o| o.value == *v)
                })
                .map(Value::from),
        };
        converted.ok_or("errors.invalid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untouched_checkbox_is_false() {
        let field = Field::boolean("active");
        assert_eq!(field.coerce(None, false), Ok(Value::Bool(false)));
        assert_eq!(field.coerce(None, true), Ok(Value::Null));
    }

    #[test]
    fn knows_json_that_only_had_its_big_numbers_quoted() {
        let stored = serde_json::json!({ "a": [9_007_199_254_740_993_u64], "b": 1 });
        let sent = Value::from(r#"{ "a": ["9007199254740993"], "b": 1 }"#);
        assert!(only_quoted(Some(&sent), &stored));
        let edited = Value::from(r#"{ "a": ["9007199254740993"], "b": 2 }"#);
        assert!(!only_quoted(Some(&edited), &stored));
        let small = serde_json::json!({ "b": 1 });
        assert!(!only_quoted(Some(&small), &small));
    }

    #[test]
    fn knows_a_real_date() {
        for good in ["2026-01-31", "2024-02-29", "2000-02-29"] {
            assert!(is_date(good), "{good}");
        }
        for bad in [
            "2026-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-04-31",
            "2026-1-1",
            "+026-01-01",
        ] {
            assert!(!is_date(bad), "{bad}");
        }
    }

    #[test]
    fn knows_what_looks_like_an_email() {
        assert!(is_email("a@b.co"));
        assert!(is_email("root@localhost"));
        for bad in ["a", "@b", "a@", "a@b@c", "a b@c"] {
            assert!(!is_email(bad), "{bad}");
        }
    }
}
