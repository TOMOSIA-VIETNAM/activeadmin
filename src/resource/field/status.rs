//! A value shown as a state: still going, done, failed, or none of those.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Choice, Field, Kind};

/// What a value of a [`Field::status`] says about the thing it describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    /// Still going: a spinner.
    Loading,
    /// Done, and well: green.
    Success,
    /// Went wrong: red.
    Failed,
    /// Neither: gray.
    Neutral,
}

impl Field {
    /// A value among a few, each standing for a state, such as that of a job.
    /// Name the values of each state; the field takes no others, and is
    /// checked, filtered and exported like a [`select`](Field::select) of
    /// them.
    ///
    /// ```ignore
    /// Field::status("job_state")
    ///     .neutral(&["queued"])
    ///     .loading(&["running"])
    ///     .success(&["done"])
    ///     .failed(&["error", "timeout"])
    /// ```
    ///
    /// A value is shown as its name made readable (`timeout`, `in_progress`
    /// as "Timeout", "In progress") unless
    /// `resources.{resource}.options.{key}.{value}` says otherwise. The list,
    /// the record's page and the form show the state beside it.
    pub fn status(key: &str) -> Self {
        Self::new(key, Kind::Status)
    }

    /// The values that mean it is still going.
    #[must_use]
    pub fn loading(self, values: &[&str]) -> Self {
        self.in_state(State::Loading, values)
    }

    /// The values that mean it is done, and well.
    #[must_use]
    pub fn success(self, values: &[&str]) -> Self {
        self.in_state(State::Success, values)
    }

    /// The values that mean it went wrong.
    #[must_use]
    pub fn failed(self, values: &[&str]) -> Self {
        self.in_state(State::Failed, values)
    }

    /// The values that mean none of these, such as waiting to begin.
    #[must_use]
    pub fn neutral(self, values: &[&str]) -> Self {
        self.in_state(State::Neutral, values)
    }

    fn in_state(mut self, state: State, values: &[&str]) -> Self {
        for value in values {
            self.options.push(Choice::new(*value, readable(value)));
            self.states.insert((*value).to_string(), state);
        }
        self
    }

    /// What's wrong with the states, if anything.
    pub(crate) fn bad_status(&self) -> Option<String> {
        if self.kind != Kind::Status {
            return (!self.states.is_empty())
                .then(|| "`loading`, `success`, `failed` and `neutral` are for a `status`".into());
        }
        if self.options.is_empty() {
            return Some("a `status` needs values: name them with `loading`, `success`, `failed` or `neutral`".into());
        }
        let mut seen = std::collections::HashSet::new();
        for option in &self.options {
            if option.value.trim().is_empty() {
                return Some("a value can't be blank".into());
            }
            if !seen.insert(&option.value) {
                return Some(format!("value `{}` is named more than once", option.value));
            }
        }
        None
    }
}

/// A value as a person reads it: `in_progress` as `In progress`.
fn readable(value: &str) -> String {
    let spaced = value.replace('_', " ");
    let mut chars = spaced.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// How the interface is told each value's state: by value.
pub(super) type States = BTreeMap<String, State>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_each_value_with_its_state() {
        let field = Field::status("job")
            .loading(&["in_progress"])
            .failed(&["error", "timeout"]);
        assert_eq!(field.states.get("timeout"), Some(&State::Failed));
        assert_eq!(field.states.get("in_progress"), Some(&State::Loading));
        let labels: Vec<_> = field.options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(labels, ["In progress", "Error", "Timeout"]);
        assert_eq!(field.bad_status(), None);
    }

    #[test]
    fn refuses_what_does_not_make_sense() {
        assert!(Field::status("job").bad_status().is_some());
        let twice = Field::status("job").success(&["a"]).failed(&["a"]);
        assert!(twice.bad_status().unwrap().contains("more than once"));
        assert!(Field::status("job").neutral(&[" "]).bad_status().is_some());
        assert!(Field::text("job").loading(&["a"]).bad_status().is_some());
    }
}
