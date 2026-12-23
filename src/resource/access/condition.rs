//! Fields that are locked or left out depending on the record.

use std::{fmt, sync::Arc};

use serde_json::{Map, Value};

use crate::resource::{Field, Kind, Resource};

/// The app's yes or no about one record.
#[derive(Clone)]
pub(crate) struct When(Arc<dyn Fn(&Value) -> bool + Send + Sync>);

impl When {
    pub(crate) fn new(check: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(check))
    }

    pub(crate) fn holds(&self, record: &Value) -> bool {
        (self.0)(record)
    }
}

impl fmt::Debug for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("When")
    }
}

impl Field {
    /// Set when the record is created, and never changed after.
    ///
    /// ```ignore
    /// Field::text("sku").readonly_on_edit()
    /// ```
    #[must_use]
    pub fn readonly_on_edit(mut self) -> Self {
        self.lock_on_edit = true;
        self
    }

    /// Don't let the field change while `locked` says so of the record as it's
    /// stored, with every column, declared or not. A new record isn't asked.
    ///
    /// ```ignore
    /// Field::number("price").readonly_when(|order| order["status"] == "paid")
    /// ```
    #[must_use]
    pub fn readonly_when(
        mut self,
        locked: impl Fn(&Value) -> bool + Send + Sync + 'static,
    ) -> Self {
        // Locked by any of them.
        self.lock_when = Some(match self.lock_when.take() {
            Some(earlier) => When::new(move |record| earlier.holds(record) || locked(record)),
            None => When::new(locked),
        });
        self
    }

    /// Leave the field off a record's page, its edit form and its cell in the
    /// list unless `shown` says yes of the stored record.
    ///
    /// This tidies the page; it keeps nothing secret. The value is still sent,
    /// searched, sorted and exported. To keep it from people, use
    /// [`visible_if`](Field::visible_if).
    ///
    /// ```ignore
    /// Field::datetime("published_at").visible_when(|post| post["status"] == "published")
    /// ```
    #[must_use]
    pub fn visible_when(mut self, shown: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        self.show_when = Some(match self.show_when.take() {
            Some(earlier) => When::new(move |record| earlier.holds(record) && shown(record)),
            None => When::new(shown),
        });
        self
    }

    /// Leave the field off a record's page while it has no value.
    #[must_use]
    pub fn hide_if_blank(mut self) -> Self {
        self.hide_if_blank = true;
        self
    }

    /// What's wrong with where these were put, if anything.
    pub(crate) fn bad_condition(&self) -> Option<&'static str> {
        let locks = self.lock_on_edit || self.lock_when.is_some();
        if locks && !self.writable() {
            Some("it can't be edited anyway, so there's nothing to lock")
        } else if self.lock_on_edit && self.inline_editable {
            Some("`readonly_on_edit` and `inline_editable` contradict each other")
        } else {
            None
        }
    }

    pub(crate) fn has_condition(&self) -> bool {
        self.lock_on_edit
            || self.lock_when.is_some()
            || self.show_when.is_some()
            || self.hide_if_blank
    }
}

impl Resource {
    /// The fields that can't be changed on this stored record, besides those
    /// that never can.
    pub(crate) fn locked(&self, record: &Value) -> Vec<&Field> {
        self.fields
            .iter()
            .filter(|f| f.writable())
            .filter(|f| {
                f.lock_on_edit || f.lock_when.as_ref().is_some_and(|when| when.holds(record))
            })
            .collect()
    }

    /// Tell the pages which fields to lock or leave out for `record`, going by
    /// `shown`, what's sent of it.
    pub(crate) fn mark_conditions(&self, record: &Value, shown: &mut Map<String, Value>) {
        let blank: Vec<&str> = self
            .fields
            .iter()
            .filter(|f| f.hide_if_blank && f.kind != Kind::Password)
            // A computed value is only in what's sent.
            .filter(|f| {
                is_blank(match f.compute {
                    _ if f.kind == Kind::Location => shown.get(&f.key).unwrap_or(&Value::Null),
                    Some(_) => shown.get(&f.key).unwrap_or(&Value::Null),
                    None => &record[&f.key],
                })
            })
            .map(|f| f.key.as_str())
            .collect();
        let hidden: Vec<&str> = self
            .fields
            .iter()
            .filter(|f| f.show_when.as_ref().is_some_and(|w| !w.holds(record)))
            .map(|f| f.key.as_str())
            .collect();
        let locked: Vec<&str> = self.locked(record).iter().map(|f| f.key.as_str()).collect();
        let marks: [(&str, Vec<&str>); 3] =
            [("_locked", locked), ("_hidden", hidden), ("_blank", blank)];
        for (name, keys) in marks {
            if !keys.is_empty() {
                shown.insert(name.to_string(), keys.into());
            }
        }
    }
}

/// Whether there's nothing to show. `false` and `0` are values.
fn is_blank(value: &Value) -> bool {
    value.is_null() || value == "" || value.as_array().is_some_and(Vec::is_empty)
}
