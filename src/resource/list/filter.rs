//! Narrowing the list to rows where a column equals a chosen value, holds
//! what was typed, or lies in a range. Also reads the app's own filters (`custom_filter.rs`)
//! and conditions a person adds (`df.{n}.field`, `op`, `value`).
//!
//! To make another kind of field filterable, give it an arm in [`how`] and an
//! input in the interface (`frontend/src/features/list/Filters.tsx`, and the
//! operators in `frontend/src/features/list/dynamic.ts`).

use crate::Id;
use std::collections::HashMap;

use sea_orm::Value;
use serde_json::{json, Map};

use crate::resource::list::hierarchy::Span;
use crate::resource::list::FilterWhen;
use crate::resource::{
    field::{is_date, time_bound},
    Choice, Field, Kind, Resource,
};
use crate::{i18n::Messages, repo};

/// A filter's query parameter is this followed by the column: `f.status=draft`.
const PREFIX: &str = "f.";

/// A condition a person added: `df.0.field`, `df.0.op`, `df.0.value`.
const DYNAMIC: &str = "df.";

/// How many such conditions one list accepts.
const MAX_CONDITIONS: usize = 8;

/// The filter a parameter is for: `price` of `price.from`.
fn filter_key(rest: &str) -> &str {
    rest.split_once('.').map_or(rest, |(key, _)| key)
}

/// Reads a filter's text as a column value, or `None` if it makes no sense.
type Parser = fn(&Field, &str) -> Option<Value>;

/// How a kind of field is filtered.
enum How {
    /// `f.status=draft`
    Equals(Parser),
    /// `f.price.from=10&f.price.to=20`, either end alone.
    Range,
    /// `f.sku=ab-1`, anywhere in the text.
    Contains,
    /// `f.keywords=rust`, one whole tag.
    Tag,
    /// `f.published_at=true`: whether there is a value at all.
    Present,
}

/// One added condition, once it has been read.
enum Dynamic {
    Apply(repo::Filter),
    /// A blank value: the condition is not applied.
    Skip,
}

#[derive(Clone)]
struct Slot {
    field: Option<String>,
    op: Option<String>,
    value: Option<String>,
}

/// Whether this kind of field has this operator.
fn op_fits(kind: Kind, op: &str) -> bool {
    if matches!(op, "null" | "not_null") {
        return how(kind).is_some();
    }
    matches!(
        (how(kind), op),
        (Some(How::Contains), "contains")
            | (Some(How::Tag), "is")
            | (Some(How::Equals(_)), "is")
            | (Some(How::Range), "from" | "to")
    )
}

/// `None` for kinds that can't be filtered.
fn how(kind: Kind) -> Option<How> {
    match kind {
        Kind::Select | Kind::Status | Kind::Country => Some(How::Equals(|field, text| {
            let known = field.options.iter().any(|o| o.value == text);
            known.then(|| field.select_filter(text))
        })),
        Kind::Boolean => Some(How::Equals(|field, text| {
            text.parse::<bool>()
                .ok()
                .map(|yes| field.boolean_filter(yes))
        })),
        Kind::BelongsTo => Some(How::Equals(|_, text| {
            text.parse::<Id>().ok().map(Into::into)
        })),
        Kind::Number | Kind::Money | Kind::Date | Kind::Time | Kind::Datetime => Some(How::Range),
        Kind::Text
        | Kind::Textarea
        | Kind::Code
        | Kind::Markdown
        | Kind::Email
        | Kind::Gravatar => Some(How::Contains),
        Kind::Tags | Kind::MultiSelect => Some(How::Tag),
        Kind::Stamp => Some(How::Present),
        Kind::Computed
        | Kind::Preview
        | Kind::Aggregate
        | Kind::Password
        | Kind::Json
        | Kind::KeyValue
        | Kind::Repeater
        | Kind::Blocks
        | Kind::Block
        | Kind::ManyToMany
        | Kind::File
        | Kind::Files
        | Kind::RichText
        | Kind::Range
        | Kind::Heading
        | Kind::Hidden
        | Kind::RecordLink
        | Kind::Location
        | Kind::Area
        | Kind::Array
        | Kind::BelongsToAny
        | Kind::BooleanGroup
        | Kind::CheckboxList
        | Kind::Stars
        | Kind::ExternalImage
        | Kind::Color => None,
    }
}

impl Field {
    pub(crate) fn can_filter(&self) -> bool {
        how(self.kind).is_some()
    }
}

/// One end of a time range: a UTC time such as `2026-01-31T17:00:00Z`, or a
/// whole day, taken as UTC.
pub(super) fn instant(text: &str, upper: bool) -> Option<String> {
    if is_date(text) {
        let time = if upper { "23:59:59.999999" } else { "00:00:00" };
        return Some(format!("{text}T{time}Z"));
    }
    let (day, time) = text.strip_suffix('Z')?.split_once('T')?;
    let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let parts: Vec<_> = clock.split(':').collect();
    let within =
        |part: &str, max: u8| part.len() == 2 && part.parse::<u8>().is_ok_and(|n| n <= max);
    let fine = is_date(day)
        && matches!(parts[..], [h, m, s] if within(h, 23) && within(m, 59) && within(s, 59))
        && (1..=9).contains(&fraction.len())
        && fraction.bytes().all(|b| b.is_ascii_digit());
    fine.then(|| text.to_string())
}

impl Resource {
    /// Read the filters in the list page's parameters. Blank ones are skipped.
    ///
    /// A filter that can't be applied is an error, so that nobody mistakes
    /// every row for the filtered ones.
    pub(crate) fn filters(
        &self,
        params: &HashMap<String, String>,
        messages: &Messages,
    ) -> Result<Vec<(String, repo::Filter)>, Map<String, serde_json::Value>> {
        let mut filters = Vec::new();
        let mut errors = Map::new();
        for (name, text) in params {
            if name == "date" {
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }
                let bounds = self
                    .date_hierarchy
                    .as_ref()
                    .zip(Span::parse(text))
                    .and_then(|(key, span)| Some((key, self.hierarchy_bounds(span)?)));
                if let Some((key, (from, to))) = bounds {
                    filters.push((key.clone(), repo::Filter::From(from)));
                    filters.push((key.clone(), repo::Filter::To(to)));
                } else {
                    let message = messages.t("errors.invalid", &[("field", "date")]);
                    errors.insert("date".to_string(), message.into());
                }
                continue;
            }
            if let Some(key) = name.strip_prefix("s.") {
                let text = text.trim();
                if !text.is_empty() {
                    if self
                        .fields
                        .iter()
                        .any(|field| field.key == key && field.searchable_individually)
                    {
                        filters.push((key.to_string(), repo::Filter::Contains(text.to_string())));
                    } else {
                        let message = messages.t("errors.invalid", &[("field", key)]);
                        errors.insert(name.to_string(), message.into());
                    }
                }
                continue;
            }
            let Some(rest) = name.strip_prefix(PREFIX) else {
                continue;
            };
            if text.is_empty() {
                continue;
            }
            // What it waits on isn't set, so it isn't there to be set.
            let key_of = filter_key(rest);
            if self.waiting(key_of, params) {
                let label = self.filters.iter().find(|f| f.key == key_of).map_or_else(
                    || {
                        self.fields
                            .iter()
                            .find(|f| f.key == key_of)
                            .map_or_else(|| key_of.to_string(), |f| messages.field_label(self, f))
                    },
                    |f| messages.filter_label(self, &f.key, &f.label),
                );
                let message = messages.t("errors.invalid", &[("field", &label)]);
                errors.insert(key_of.to_string(), message.into());
                continue;
            }
            if let Some(custom) = self.filters.iter().find(|f| f.key == rest) {
                if let Some(condition) = custom.condition(text) {
                    filters.push((rest.to_string(), repo::Filter::Matches(condition)));
                } else {
                    let label = messages.filter_label(self, &custom.key, &custom.label);
                    let message = messages.t("errors.invalid", &[("field", &label)]);
                    errors.insert(rest.to_string(), message.into());
                }
                continue;
            }
            let (key, end) = match rest.split_once('.') {
                Some((key, end)) => (key, Some(end)),
                None => (rest, None),
            };
            let field = self.fields.iter().find(|f| f.key == key);
            let filter = field
                .filter(|f| f.filterable)
                .and_then(|f| self.column_filter(f, end, text));
            if let Some(filter) = filter {
                filters.push((key.to_string(), filter));
            } else {
                let label =
                    field.map_or_else(|| key.to_string(), |f| messages.field_label(self, f));
                let message = messages.t("errors.invalid", &[("field", &label)]);
                errors.insert(key.to_string(), message.into());
            }
        }
        self.read_dynamic(params, messages, &mut filters, &mut errors);
        if errors.is_empty() {
            Ok(filters)
        } else {
            Err(errors)
        }
    }

    /// Conditions a person added. A blank value is left out. Anything else that
    /// cannot be applied is an error, so the list is not shown unfiltered.
    fn read_dynamic(
        &self,
        params: &HashMap<String, String>,
        messages: &Messages,
        filters: &mut Vec<(String, repo::Filter)>,
        errors: &mut Map<String, serde_json::Value>,
    ) {
        let names: Vec<_> = params
            .keys()
            .filter(|name| name.starts_with(DYNAMIC))
            .cloned()
            .collect();
        if names.is_empty() {
            return;
        }
        if !self.dynamic_filters {
            self.dynamic_error(messages, errors, "df");
            return;
        }
        let mut slots = vec![
            Slot {
                field: None,
                op: None,
                value: None,
            };
            MAX_CONDITIONS
        ];
        let mut used = [false; MAX_CONDITIONS];
        let mut broken = false;
        for name in &names {
            let rest = &name[DYNAMIC.len()..];
            let Some((index_text, part)) = rest.split_once('.') else {
                self.dynamic_error(messages, errors, name);
                broken = true;
                continue;
            };
            let Ok(index) = index_text.parse::<usize>() else {
                self.dynamic_error(messages, errors, name);
                broken = true;
                continue;
            };
            if index.to_string() != index_text || index >= MAX_CONDITIONS {
                self.dynamic_error(messages, errors, name);
                broken = true;
                continue;
            }
            let text = params[name.as_str()].clone();
            let slot = &mut slots[index];
            match part {
                "field" => slot.field = Some(text.trim().to_string()),
                "op" => slot.op = Some(text.trim().to_string()),
                "value" => slot.value = Some(text.trim().to_string()),
                _ => {
                    self.dynamic_error(messages, errors, name);
                    broken = true;
                    continue;
                }
            }
            used[index] = true;
        }
        if broken {
            return;
        }
        let Some(last) = used.iter().rposition(|on| *on) else {
            return;
        };
        for index in 0..=last {
            if !used[index] {
                self.dynamic_error(messages, errors, &format!("df.{index}"));
                continue;
            }
            let slot = &slots[index];
            let (Some(key), Some(op)) = (&slot.field, &slot.op) else {
                self.dynamic_error(messages, errors, &format!("df.{index}"));
                continue;
            };
            if key.is_empty() || op.is_empty() {
                self.dynamic_error(messages, errors, &format!("df.{index}"));
                continue;
            }
            let Some(field) = self.fields.iter().find(|f| f.key == *key && f.filterable) else {
                let message = messages.t("errors.invalid", &[("field", key)]);
                errors.insert(format!("df.{index}.field"), message.into());
                continue;
            };
            match self.dynamic_filter(field, op, slot.value.as_deref().unwrap_or("")) {
                Some(Dynamic::Apply(filter)) => filters.push((key.clone(), filter)),
                Some(Dynamic::Skip) => {}
                None => {
                    let label = messages.field_label(self, field);
                    let message = messages.t("errors.invalid", &[("field", &label)]);
                    errors.insert(format!("df.{index}.op"), message.into());
                }
            }
        }
    }

    fn dynamic_error(
        &self,
        messages: &Messages,
        errors: &mut Map<String, serde_json::Value>,
        key: &str,
    ) {
        let message = messages.t("errors.invalid", &[("field", key)]);
        errors.insert(key.to_string(), message.into());
    }

    /// One condition, or `None` when this field has no such operator or the
    /// value is not one it accepts. An empty value is skipped.
    fn dynamic_filter(&self, field: &Field, op: &str, text: &str) -> Option<Dynamic> {
        if !op_fits(field.kind, op) {
            return None;
        }
        if matches!(op, "null" | "not_null") {
            return Some(Dynamic::Apply(repo::Filter::Present(op == "not_null")));
        }
        if text.is_empty() {
            return Some(Dynamic::Skip);
        }
        let filter = match (how(field.kind)?, op) {
            (How::Contains, "contains") => Some(repo::Filter::Contains(text.to_string())),
            (How::Tag, "is") => Some(repo::Filter::Contains(json!(text).to_string())),
            (How::Equals(_), "is")
                if field.kind == Kind::BelongsTo && !self.ids_fit(&field.key, text, false) =>
            {
                None
            }
            (How::Equals(parse), "is") => parse(field, text).map(repo::Filter::Equals),
            (How::Range, "from" | "to") => {
                let upper = op == "to";
                let bound = match field.kind {
                    Kind::Number | Kind::Money => self.number(field, text)?,
                    Kind::Date => json!(is_date(text).then_some(text)?),
                    Kind::Time => json!(time_bound(text, upper)?),
                    Kind::Datetime => json!(instant(text, upper)?),
                    _ => return None,
                };
                Some(if upper {
                    repo::Filter::To(bound)
                } else {
                    repo::Filter::From(bound)
                })
            }
            _ => None,
        };
        filter.map(Dynamic::Apply)
    }

    fn column_filter(&self, field: &Field, end: Option<&str>, text: &str) -> Option<repo::Filter> {
        match (how(field.kind)?, end) {
            // Each id has to be of the kind the column holds.
            (How::Equals(_), None)
                if field.kind == Kind::BelongsTo
                    && !self.ids_fit(&field.key, text, field.filter_many) =>
            {
                None
            }
            (How::Equals(parse), None) if field.filter_many => text
                .split(',')
                .map(|one| parse(field, one))
                .collect::<Option<_>>()
                .map(repo::Filter::In),
            (How::Equals(parse), None) => parse(field, text).map(repo::Filter::Equals),
            (How::Contains, None) => Some(repo::Filter::Contains(text.to_string())),
            // As the column writes it, quotes and all, so `rust` doesn't find
            // `rustic`.
            (How::Present, None) => text.parse::<bool>().ok().map(repo::Filter::Present),
            (How::Tag, None) => Some(repo::Filter::Contains(json!(text).to_string())),
            (How::Range, Some(end @ ("from" | "to"))) => {
                let upper = end == "to";
                let bound = match field.kind {
                    Kind::Number | Kind::Money => self.number(field, text)?,
                    Kind::Date => json!(is_date(text).then_some(text)?),
                    Kind::Time => json!(time_bound(text, upper)?),
                    _ => json!(instant(text, upper)?),
                };
                Some(if upper {
                    repo::Filter::To(bound)
                } else {
                    repo::Filter::From(bound)
                })
            }
            _ => None,
        }
    }

    /// What the filter `key`, a column's or one of the app's own, waits on.
    fn wait_of(&self, key: &str) -> Option<&FilterWhen> {
        match self.filters.iter().find(|f| f.key == key) {
            Some(custom) => custom.when.as_ref(),
            None => self
                .fields
                .iter()
                .find(|f| f.key == key)?
                .filter_when
                .as_ref(),
        }
    }

    /// Whether the filter `key` takes several values, separated by `,`.
    fn takes_many(&self, key: &str) -> bool {
        match self.filters.iter().find(|f| f.key == key) {
            Some(custom) => custom.many,
            None => self.fields.iter().any(|f| f.key == key && f.filter_many),
        }
    }

    /// Whether the filter `key` is hidden: what it waits on (`shown_when`)
    /// isn't set to a wanted value in `params`.
    fn waiting(&self, key: &str, params: &HashMap<String, String>) -> bool {
        self.wait_of(key).is_some_and(|when| {
            let other = params.get(&format!("{PREFIX}{}", when.key));
            !when.holds(other.map(String::as_str), self.takes_many(&when.key))
        })
    }

    /// `params` without the filter `key`, nor any that is hidden without it.
    pub(crate) fn without_filter(
        &self,
        params: &HashMap<String, String>,
        key: &str,
    ) -> HashMap<String, String> {
        let mut others = params.clone();
        others.remove(&format!("{PREFIX}{key}"));
        // What waits on one that goes has to go too.
        loop {
            let hidden: Vec<String> = others
                .keys()
                .filter(|name| {
                    name.strip_prefix(PREFIX)
                        .is_some_and(|rest| self.waiting(filter_key(rest), &others))
                })
                .cloned()
                .collect();
            if hidden.is_empty() {
                return others;
            }
            for name in hidden {
                others.remove(&name);
            }
        }
    }

    /// Filters that wait on another one (`shown_when`) that isn't there, can't
    /// be told apart from a range, or waits on them in turn.
    fn wrong_waits(&self) -> Option<String> {
        let all = self
            .filters
            .iter()
            .filter_map(|f| f.when.as_ref().map(|w| (f.key.as_str(), w)))
            .chain(
                self.fields
                    .iter()
                    .filter_map(|f| f.filter_when.as_ref().map(|w| (f.key.as_str(), w))),
            );
        for (key, when) in all {
            let other = &when.key;
            let field = self.fields.iter().find(|f| &f.key == other);
            let custom = self.filters.iter().any(|f| &f.key == other);
            if other == key || !(custom || field.is_some_and(|f| f.filterable)) {
                return Some(format!(
                    "filter `{key}` is `shown_when` `{other}`, which isn't another of this \
                     resource's filters"
                ));
            }
            if field.is_some_and(|f| matches!(how(f.kind), Some(How::Range))) {
                return Some(format!(
                    "filter `{key}` is `shown_when` `{other}`, a range, which has no single value"
                ));
            }
            if when.values.is_empty() || when.values.iter().any(|v| v.is_empty()) {
                return Some(format!(
                    "filter `{key}` is `shown_when` `{other}` with a blank or no value"
                ));
            }
            if self.takes_many(other) && when.values.iter().any(|v| v.contains(',')) {
                return Some(format!(
                    "filter `{key}` is `shown_when` `{other}`, which takes several, so no value \
                     can hold a `,`"
                ));
            }
            // Choices from `select_from` aren't known until someone asks.
            let impossible = |value: &String| {
                let own = self.filters.iter().find(|f| &f.key == other);
                match (own, field) {
                    (Some(own), _) => own.source.is_none() && !own.takes(value),
                    (None, Some(field)) => {
                        field.source.is_none() && self.column_filter(field, None, value).is_none()
                    }
                    (None, None) => false,
                }
            };
            if let Some(value) = when.values.iter().find(|v| impossible(v)) {
                return Some(format!(
                    "filter `{key}` is `shown_when` `{other}` with `{value}`, which that filter \
                     doesn't take"
                ));
            }
            // Waiting on one's own wait, in a circle, would never show any.
            let mut at = other.as_str();
            for _ in 0..=self.fields.len() + self.filters.len() {
                match self.wait_of(at) {
                    Some(next) if next.key == key => {
                        return Some(format!(
                            "filters `{key}` and `{other}` wait on each other with `shown_when`"
                        ));
                    }
                    Some(next) => at = next.key.as_str(),
                    None => break,
                }
            }
        }
        None
    }

    /// Whether `text` is an id of the kind the column holds, or with `many`,
    /// ids separated by commas, each of them.
    fn ids_fit(&self, column: &str, text: &str, many: bool) -> bool {
        let fits = |one: &str| {
            one.parse::<Id>()
                .is_ok_and(|id| id.is_uuid() == self.repo.is_uuid(column))
        };
        if many {
            text.split(',').all(fits)
        } else {
            fits(text)
        }
    }

    /// Why the filters' settings make no sense, if they don't.
    pub(crate) fn wrong_filters(&self) -> Option<String> {
        let comma = |choices: &[Choice]| choices.iter().any(|c| c.value.contains(','));
        for field in &self.fields {
            let key = &field.key;
            if field.filter_many && !matches!(field.kind, Kind::Select | Kind::BelongsTo) {
                return Some(format!(
                    "field `{key}`: only a `select` or a `belongs_to` can be `filterable_many`"
                ));
            }
            if field.filter_many && comma(&field.options) {
                return Some(format!(
                    "field `{key}` is `filterable_many`, so no option's value can hold a `,`"
                ));
            }
            if let Some(value) = &field.filter_default {
                if !field.filterable || self.column_filter(field, None, value).is_none() {
                    return Some(format!(
                        "field `{key}` has a `filter_default` of `{value}`, which its filter \
                         doesn't take"
                    ));
                }
            }
        }
        if let Some(wrong) = self.wrong_waits() {
            return Some(wrong);
        }
        for filter in &self.filters {
            let key = &filter.key;
            if filter
                .icon
                .as_deref()
                .is_some_and(crate::icon::is_blank_or_control)
            {
                return Some(format!("filter `{key}` icon needs a picture"));
            }
            if filter.many && filter.choices.as_deref().is_some_and(comma) {
                return Some(format!(
                    "filter `{key}` takes several, so no choice's value can hold a `,`"
                ));
            }
            if filter.source.is_some() && filter.default.is_some() {
                return Some(format!(
                    "filter `{key}` takes its choices from `select_from`, so it can't have a \
                     default, which would have to be known up front"
                ));
            }
            if let Some(value) = &filter.default {
                if value.is_empty() || !filter.takes(value) {
                    return Some(format!(
                        "filter `{key}` has a default of `{value}`, which it doesn't take"
                    ));
                }
            }
        }
        None
    }

    /// A number the column can be compared with.
    fn number(&self, field: &Field, text: &str) -> Option<serde_json::Value> {
        let (repo, column) = field.held_in(&self.repo);
        if let Some((min, max)) = repo.integer_range(column) {
            let n: i128 = text.parse().ok()?;
            return (min..=max)
                .contains(&n)
                .then(|| i64::try_from(n).ok())?
                .map(Into::into);
        }
        let n: f64 = text.parse().ok()?;
        n.is_finite().then(|| json!(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_ends_of_a_time_range() {
        assert_eq!(
            instant("2026-01-31", false).as_deref(),
            Some("2026-01-31T00:00:00Z")
        );
        assert_eq!(
            instant("2026-01-31", true).as_deref(),
            Some("2026-01-31T23:59:59.999999Z")
        );
        for good in ["2026-01-30T17:00:00Z", "2026-01-30T16:59:59.999Z"] {
            assert_eq!(instant(good, false).as_deref(), Some(good));
        }
        for bad in [
            "yesterday",
            "2026-02-30",
            "2026-01-30T24:00:00Z",
            "2026-01-30T17:00Z",
            "2026-01-30T17:00:00",
            "2026-01-30T17:00:00+07:00",
        ] {
            assert_eq!(instant(bad, false), None, "{bad}");
        }
    }
}
