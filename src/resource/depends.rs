//! Choices that follow what other fields of the record say, such as the
//! districts of the chosen city.
//!
//! The app's function sees the record with those fields as they're being typed.
//! While one of them is blank there's nothing to choose.

use std::{borrow::Cow, collections::HashMap};

use loco_rs::app::AppContext;
use serde_json::{Map, Value};

use crate::{
    i18n::Messages,
    resource::{Field, Kind, Resource},
};

impl Field {
    /// Let the choices of a [`select_from`](Field::select_from), or of a
    /// `belongs_to` with [`choices_where`](Field::choices_where), follow other
    /// fields of the record. [`Choosing::record`] then holds those as they are
    /// on the form.
    ///
    /// ```ignore
    /// Field::belongs_to("district_id", "districts", "name")
    ///     .depends_on(&["city_id"])
    ///     .choices_where(|choosing| async move {
    ///         let city = choosing.record.and_then(|r| r["city_id"].as_i64());
    ///         Condition::all().add_option(city.map(|id| districts::Column::CityId.eq(id)))
    ///     })
    /// ```
    ///
    /// While one of them is blank nothing is offered, and changing one asks for
    /// the choice again. [`Choosing::record`] is `None` where every choice is
    /// wanted, to name values and to filter by them.
    ///
    /// [`Choosing::record`]: crate::Choosing::record
    #[must_use]
    pub fn depends_on(mut self, fields: &[&str]) -> Self {
        self.depends_on = fields.iter().map(ToString::to_string).collect();
        self
    }
}

fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

impl Resource {
    /// The fields whose choices `input` may have made wrong: something they
    /// depend on differs from `before`.
    pub(crate) fn moved(&self, input: &Map<String, Value>, before: &Value) -> Vec<&Field> {
        let changed = |key: &String| {
            input.get(key).is_some_and(|sent| {
                let parent = self.fields.iter().find(|f| &f.key == key);
                !parent.is_some_and(|parent| parent.unchanged(sent, &before[key]))
            })
        };
        self.fields
            .iter()
            .filter(|f| f.writable() && f.depends_on.iter().any(changed))
            .collect()
    }

    /// The record `field`'s choices are asked for: what's stored, with what it
    /// depends on as `typed`.
    pub(crate) fn chosen_for(
        field: &Field,
        stored: Option<&Value>,
        typed: &Map<String, Value>,
    ) -> Value {
        let mut record = stored.cloned().unwrap_or_else(|| Value::Object(Map::new()));
        for key in &field.depends_on {
            if let Some(value) = typed.get(key) {
                record[key] = value.clone();
            }
        }
        record
    }

    /// Whether every field `field` depends on says something in `record`.
    pub(crate) fn can_choose(field: &Field, record: &Value) -> bool {
        field.depends_on.iter().all(|key| !is_blank(&record[key]))
    }

    /// What the form sent in its address for the fields `field` depends on.
    /// What can't be read counts as blank.
    pub(crate) fn typed_parents(
        &self,
        field: &Field,
        params: &HashMap<String, String>,
    ) -> Map<String, Value> {
        let mut typed = Map::new();
        for key in &field.depends_on {
            let Some(text) = params.get(&format!("with.{key}")) else {
                continue;
            };
            let parent = self.fields.iter().find(|f| &f.key == key);
            let value = parent.and_then(|parent| match parent.kind {
                Kind::Boolean => text.parse::<bool>().ok().map(Value::from),
                _ => {
                    let text = Value::String(text.clone());
                    let range = self.repo.integer_range(key);
                    parent.check_value(Some(&text), true, range).ok()
                }
            });
            typed.insert(key.clone(), value.unwrap_or(Value::Null));
        }
        typed
    }

    /// Errors for dependent choices in `checking` that the record doesn't
    /// allow. What `held` still holds may stay.
    ///
    /// Records of a `belongs_to` are looked up with the other references; here
    /// it's only refused while what it depends on is blank.
    pub(crate) async fn unoffered(
        &self,
        ctx: &AppContext,
        pid: &str,
        checking: &Map<String, Value>,
        stored: Option<&Value>,
        held: Option<&Value>,
        messages: &Messages,
    ) -> Map<String, Value> {
        let mut errors = Map::new();
        for field in &self.fields {
            if field.depends_on.is_empty() || !field.writable() {
                continue;
            }
            let Some(value) = checking.get(&field.key).filter(|v| !is_blank(v)) else {
                continue;
            };
            let values = match value {
                Value::Array(items) => items.iter().collect(),
                value => vec![value],
            };
            let kept = |value: &&Value| {
                held.is_some_and(|row| match &row[&field.key] {
                    Value::Array(items) => items.contains(value),
                    held => held == *value,
                })
            };
            let new: Vec<_> = values.into_iter().filter(|v| !kept(v)).collect();
            if new.is_empty() {
                continue;
            }
            let record = Self::chosen_for(field, stored, checking);
            let mut allowed = Self::can_choose(field, &record);
            if allowed && field.source.is_some() {
                let mut asked = field.clone();
                asked.fill_choices(ctx, pid, Some(record)).await;
                allowed = new
                    .iter()
                    .all(|value| asked.options.iter().any(|o| **value == o.value.as_str()));
            }
            if !allowed {
                let label = messages.field_label(self, field);
                let message = messages.t("errors.invalid", &[("field", &label)]);
                errors.insert(field.key.clone(), message.into());
            }
        }
        errors
    }

    /// `before` without the choices that have to be made again.
    pub(crate) fn still_held<'a>(before: &'a Value, moved: &[&Field]) -> Cow<'a, Value> {
        if moved.is_empty() {
            return Cow::Borrowed(before);
        }
        let mut held = before.clone();
        for field in moved {
            held[&field.key] = Value::Null;
        }
        Cow::Owned(held)
    }

    /// Why a `depends_on` can't work, if one can't.
    pub(crate) fn bad_depends(&self) -> Option<String> {
        let asked = self.actions.iter().flat_map(|a| &a.fields);
        if let Some(field) = asked.into_iter().find(|f| !f.depends_on.is_empty()) {
            let key = &field.key;
            return Some(format!("field `{key}` of an action can't use `depends_on`"));
        }
        for field in self.fields.iter().filter(|f| !f.depends_on.is_empty()) {
            let key = &field.key;
            let narrows = field.source.is_some()
                || (field.kind == Kind::BelongsTo && field.choices.is_some());
            if !narrows || field.virtual_input {
                return Some(format!(
                    "field `{key}`: `depends_on` needs a `select_from`, or a `belongs_to` with \
                     `choices_where`"
                ));
            }
            if self.bulk_fields().any(|k| k == field.key) {
                return Some(format!(
                    "field `{key}` depends on the record, so it can't be edited in bulk"
                ));
            }
            for other in &field.depends_on {
                let parent = self.fields.iter().find(|f| &f.key == other);
                let picks = parent.is_some_and(|p| {
                    !p.virtual_input
                        && matches!(p.kind, Kind::Select | Kind::BelongsTo | Kind::Boolean)
                });
                if !picks || other == key {
                    return Some(format!(
                        "field `{key}` depends on `{other}`, which must be another `select`, \
                         `belongs_to` or `boolean` field"
                    ));
                }
                if parent.is_some_and(|p| p.inline_editable)
                    || self.bulk_fields().any(|k| k == other)
                {
                    return Some(format!(
                        "field `{other}` has others depending on it, so it's edited on the \
                         form, not in the list or in bulk"
                    ));
                }
            }
            if self.circles(field, &mut Vec::new()) {
                return Some(format!("field `{key}` depends on itself, in a circle"));
            }
        }
        None
    }

    fn circles<'a>(&'a self, field: &'a Field, seen: &mut Vec<&'a str>) -> bool {
        if seen.contains(&field.key.as_str()) {
            return true;
        }
        seen.push(&field.key);
        let found = field.depends_on.iter().any(|key| {
            let parent = self.fields.iter().find(|f| &f.key == key);
            parent.is_some_and(|parent| self.circles(parent, seen))
        });
        seen.pop();
        found
    }
}
