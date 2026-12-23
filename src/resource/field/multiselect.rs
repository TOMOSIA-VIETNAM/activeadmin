//! Several of a `select`'s choices, kept in a JSON column as an array of their
//! values.

use std::collections::HashSet;

use serde_json::Value;

use crate::resource::{Field, Kind};

impl Field {
    /// Let a [`select`](Field::select) hold several of its choices, for a JSON
    /// column. It's a checkbox per choice on forms.
    ///
    /// ```ignore
    /// Field::select("days", &[("mon", "Monday"), ("tue", "Tuesday")]).multiple()
    /// ```
    #[must_use]
    pub fn multiple(mut self) -> Self {
        // A radio picks one, so it stays as it is for `mount` to refuse.
        if self.kind == Kind::Select && !self.radio {
            self.kind = Kind::MultiSelect;
        } else {
            self.misused_multiple = true;
        }
        self
    }

    /// The choices in what was sent, without repeats and in the order they're
    /// offered in.
    pub(crate) fn coerce_choices(
        &self,
        value: Option<&Value>,
        nullable: bool,
    ) -> Result<Value, &'static str> {
        let items = match value {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(items)) => items,
            Some(_) => return Err("errors.invalid"),
        };
        let offered = |item: &Value| {
            let text = item.as_str();
            text.is_some_and(|text| self.options.iter().any(|o| o.value == text))
        };
        // What suits the record is asked for afterwards, by `unoffered`.
        let chosen: Vec<&str> = if self.depends_on.is_empty() {
            if !items.iter().all(offered) {
                return Err("errors.invalid");
            }
            self.options
                .iter()
                .map(|o| o.value.as_str())
                .filter(|value| items.iter().any(|item| item == value))
                .collect()
        } else {
            let mut chosen = Vec::new();
            let mut seen = HashSet::new();
            for item in items {
                let value = item.as_str().ok_or("errors.invalid")?;
                if seen.insert(value) {
                    chosen.push(value);
                }
            }
            chosen
        };
        match (chosen.is_empty(), self.required) {
            (true, true) => Err("errors.required"),
            (true, false) if nullable => Ok(Value::Null),
            _ => Ok(chosen.into()),
        }
    }

    /// Why `multiple` was put where it was, or what it can't go with.
    pub(crate) fn bad_multiple(&self) -> Option<&'static str> {
        if self.misused_multiple {
            return Some("only a `select` can be `multiple`");
        }
        // Not every database can order by JSON.
        (self.kind == Kind::MultiSelect && self.sortable)
            .then_some("several choices can't be `sortable`")
    }
}
