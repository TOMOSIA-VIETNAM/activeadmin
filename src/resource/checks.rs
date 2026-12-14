//! Rules over a whole record, and what's wrong with which field.

use std::sync::Arc;

use serde_json::{Map, Value};

use super::Resource;
use crate::i18n::Messages;

pub(crate) type Check = Arc<dyn Fn(&Value, &mut Errors) + Send + Sync>;

/// What's wrong with a record, field by field.
#[derive(Debug, Default)]
pub struct Errors(Vec<(String, String)>);

impl Errors {
    /// Refuse `field` with `message`: words, or a key in your locale files
    /// such as `errors.ends_too_soon`, where `%{field}` is the field's label.
    pub fn add(&mut self, field: &str, message: impl Into<String>) {
        self.0.push((field.to_string(), message.into()));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Resource {
    /// A rule about more than one field: "it can't end before it starts". It
    /// gets the record as it would be after saving, every column, and adds what
    /// it finds wrong.
    ///
    /// ```ignore
    /// .validate(|booking, errors| {
    ///     if booking["ends_on"].as_str() < booking["starts_on"].as_str() {
    ///         errors.add("ends_on", "Must be after the start");
    ///     }
    /// })
    /// ```
    ///
    /// It runs once every field has passed its own rules, on creating and on
    /// editing, and before [`before_save`](Resource::before_save). For a rule
    /// that has to look something up, see [`Saving::refuse`].
    ///
    /// [`Saving::refuse`]: crate::Saving::refuse
    #[must_use]
    pub fn validate(mut self, rule: impl Fn(&Value, &mut Errors) + Send + Sync + 'static) -> Self {
        self.checks.push(Arc::new(rule));
        self
    }

    /// What the rules make of `input` written over `before`, the record as
    /// stored.
    pub(crate) fn run_checks(&self, before: Option<&Value>, input: &Map<String, Value>) -> Errors {
        let mut errors = Errors::default();
        if self.checks.is_empty() {
            return errors;
        }
        let mut record = before
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        record.extend(input.clone());
        let record = Value::Object(record);
        for check in &self.checks {
            check(&record, &mut errors);
        }
        errors
    }

    /// Each field's messages, in the user's language.
    pub(crate) fn explain(&self, errors: Errors, messages: &Messages) -> Map<String, Value> {
        let mut explained: Map<String, Value> = Map::new();
        for (key, message) in errors.0 {
            let label = self
                .fields
                .iter()
                .find(|f| f.key == key)
                .map_or_else(|| key.clone(), |f| messages.field_label(self, f));
            let mut text = messages.t(&message, &[("field", &label)]);
            if let Some(Value::String(first)) = explained.get(&key) {
                text = format!("{first}. {text}");
            }
            explained.insert(key, text.into());
        }
        explained
    }
}
