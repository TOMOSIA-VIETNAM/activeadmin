//! A list of short labels, kept in a JSON column as an array of strings.

use std::collections::HashSet;

use serde_json::Value;

use crate::resource::{Field, Kind};

/// Most tags one record may hold.
const MOST: usize = 100;

impl Field {
    /// Short labels typed one after another, for a JSON column holding an
    /// array of strings. A tag can't hold a `,`, which is what separates them
    /// while typing.
    ///
    /// Tags that are records of their own, to rename or delete in one place,
    /// are a [`many_to_many`](Field::many_to_many) instead.
    ///
    /// ```ignore
    /// Field::tags("keywords").suggestions(&["rust", "loco"]).filterable()
    /// ```
    pub fn tags(key: &str) -> Self {
        Self::new(key, Kind::Tags)
    }

    /// Offer these while the user types [`tags`](Field::tags).
    #[must_use]
    pub fn suggestions(mut self, tags: &[&str]) -> Self {
        self.suggestions = tags.iter().map(ToString::to_string).collect();
        self
    }

    /// Take only the [`suggestions`](Field::suggestions).
    #[must_use]
    pub fn only_suggestions(mut self) -> Self {
        self.only_suggestions = true;
        self
    }

    /// The tags in what was sent, trimmed and without repeats.
    pub(crate) fn coerce_tags(
        &self,
        value: Option<&Value>,
        nullable: bool,
    ) -> Result<Value, &'static str> {
        let items = match value {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(items)) => items,
            Some(_) => return Err("errors.invalid"),
        };
        let mut tags: Vec<&str> = Vec::new();
        let mut seen = HashSet::new();
        for item in items {
            let tag = item.as_str().ok_or("errors.invalid")?.trim();
            let offered = || self.suggestions.iter().any(|s| s == tag);
            if tag.contains(',') || (!tag.is_empty() && self.only_suggestions && !offered()) {
                return Err("errors.invalid");
            }
            if !tag.is_empty() && seen.insert(tag) {
                tags.push(tag);
            }
        }
        match (tags.is_empty(), self.required) {
            (true, true) => Err("errors.required"),
            (true, false) if nullable => Ok(Value::Null),
            _ if tags.len() > MOST => Err("errors.invalid"),
            _ => Ok(tags.into()),
        }
    }

    /// Why the settings for tags make no sense, if they don't.
    pub(crate) fn bad_tags(&self) -> Option<&'static str> {
        if self.kind != Kind::Tags {
            let set = self.only_suggestions || !self.suggestions.is_empty();
            return set.then_some("only `tags` take suggestions");
        }
        if self.only_suggestions && self.suggestions.is_empty() {
            return Some("`only_suggestions` needs `suggestions`");
        }
        let odd = |tag: &String| tag.trim() != tag || tag.is_empty() || tag.contains(',');
        if self.suggestions.iter().any(odd) {
            return Some("a suggestion is blank, has spaces around it or holds a `,`");
        }
        // Not every database can order by JSON.
        self.sortable.then_some("tags can't be `sortable`")
    }
}
