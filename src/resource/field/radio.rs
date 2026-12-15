//! A `select` whose choices are all in sight, as radio buttons.

use std::collections::HashSet;

use crate::resource::{Field, Kind, Resource};

impl Field {
    /// A [`select`](Field::select) shown on forms as radio buttons, for a
    /// handful of `(value, label)` choices. It's checked, filtered and shown in
    /// lists like any `select`.
    ///
    /// ```ignore
    /// Field::radio("size", &[("s", "Small"), ("m", "Medium")])
    /// ```
    pub fn radio(key: &str, options: &[(&str, &str)]) -> Self {
        let mut field = Self::select(key, options);
        field.radio = true;
        field
    }
}

impl Resource {
    /// Why a field's choices make no sense, if they don't.
    pub(crate) fn bad_choices(&self) -> Option<String> {
        for field in &self.fields {
            let key = &field.key;
            let picks = matches!(field.kind, Kind::Select | Kind::MultiSelect);
            if !picks && !field.tones.is_empty() {
                return Some(format!(
                    "field `{key}`: only `select` and `radio` take colors"
                ));
            }
            let unknown = field
                .tones
                .keys()
                // With `select_from` there's nothing to hold them against yet.
                .filter(|_| field.source.is_none())
                .find(|value| !field.options.iter().any(|o| o.value == **value));
            if let Some(value) = unknown {
                return Some(format!(
                    "field `{key}` colors `{value}`, which isn't one of its choices"
                ));
            }
        }
        let selects = self
            .fields
            .iter()
            .filter(|f| matches!(f.kind, Kind::Select | Kind::MultiSelect));
        for field in selects {
            let key = &field.key;
            if field.options.is_empty() && field.source.is_none() {
                return Some(format!("field `{key}` has no choices"));
            }
            let mut values = HashSet::new();
            for choice in &field.options {
                // A blank value is what choosing nothing sends.
                if choice.value.trim().is_empty() {
                    return Some(format!("field `{key}` has a choice with a blank value"));
                }
                if !values.insert(&choice.value) {
                    return Some(format!("field `{key}` offers `{}` twice", choice.value));
                }
            }
        }
        None
    }
}
