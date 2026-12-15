//! A JSON object of text values, edited as rows of a key and a value.

use serde_json::{Map, Value};

use crate::resource::{Field, Kind};

impl Field {
    /// Settings as rows of a key and a value, stored as a JSON object whose
    /// values are all text. Hidden from the table.
    ///
    /// ```ignore
    /// Field::key_value("meta")
    /// Field::key_value("specs").fixed_keys(&["color", "size"])
    /// ```
    ///
    /// For a column that holds some other JSON, use [`json`](Field::json).
    pub fn key_value(key: &str) -> Self {
        Self::new(key, Kind::KeyValue).hide_on_index()
    }

    /// Only these keys, in this order, and no rows to add, remove or rename:
    /// the user fills in the values. Any other key is refused.
    #[must_use]
    pub fn fixed_keys(mut self, keys: &[&str]) -> Self {
        self.look.fixed_keys = keys.iter().map(ToString::to_string).collect();
        self
    }

    /// A hint, shown in the empty value of the row for `key`, one of the
    /// [`fixed_keys`](Field::fixed_keys). Translate it with
    /// `resources.{resource}.row_hints.{field}.{key}`.
    ///
    /// ```ignore
    /// Field::key_value("specs")
    ///     .fixed_keys(&["color", "size"])
    ///     .row_hint("color", "A name like red, or #ff0000")
    /// ```
    #[must_use]
    pub fn row_hint(mut self, key: &str, hint: &str) -> Self {
        self.look
            .row_hints
            .insert(key.to_string(), hint.to_string());
        self
    }

    /// What the column of keys is headed, instead of "Key". Translate it with
    /// `resources.{resource}.key_labels.{field}`.
    #[must_use]
    pub fn key_label(mut self, label: &str) -> Self {
        self.look.key_label = Some(label.to_string());
        self
    }

    /// What the column of values is headed, instead of "Value". Translate it
    /// with `resources.{resource}.value_labels.{field}`.
    #[must_use]
    pub fn value_label(mut self, label: &str) -> Self {
        self.look.value_label = Some(label.to_string());
        self
    }

    /// What the button that adds a row says, instead of "Add a row". Translate
    /// it with `resources.{resource}.add_labels.{field}`. With `fixed_keys`
    /// there's no such button.
    #[must_use]
    pub fn add_label(mut self, label: &str) -> Self {
        self.look.add_label = Some(label.to_string());
        self
    }

    /// What the button that removes a row is called, to a screen reader and as
    /// its tooltip, instead of "Remove {key}". `%{key}` is the row's key.
    /// Translate it with `resources.{resource}.remove_labels.{field}`.
    #[must_use]
    pub fn remove_label(mut self, label: &str) -> Self {
        self.look.remove_label = Some(label.to_string());
        self
    }

    /// Whether `pairs` is a key-value field's value: text values under keys
    /// that aren't blank, and among the fixed ones where there are any.
    pub(crate) fn fits_pairs(&self, pairs: &Map<String, Value>) -> bool {
        let fixed = &self.look.fixed_keys;
        pairs.iter().all(|(key, value)| {
            value.is_string() && !key.trim().is_empty() && (fixed.is_empty() || fixed.contains(key))
        })
    }
}

/// `key: value` for each pair, as a line of text reads.
pub(crate) fn as_text(pairs: &Map<String, Value>) -> String {
    pairs
        .iter()
        .map(|(key, value)| format!("{key}: {}", value.as_str().unwrap_or_default()))
        .collect::<Vec<_>>()
        .join("; ")
}
