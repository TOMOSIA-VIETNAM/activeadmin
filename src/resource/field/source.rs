//! A `select` whose choices the app works out when they're needed, instead of
//! declaring them.
//!
//! They're filled into [`Field::options`] in the copy of the resource made for
//! each user, so validating, filtering and exporting see an ordinary `select`.

use std::{borrow::Cow, collections::HashSet, fmt, future::Future, pin::Pin, sync::Arc};

use loco_rs::app::AppContext;
use serde::Serializer;
use serde_json::Value;

use crate::resource::{Choice, Choosing, Field, Kind, Resource};

/// `(group, value, label)`.
type Offered = (Option<String>, String, String);

type Offer = dyn Fn(Choosing) -> Pin<Box<dyn Future<Output = Vec<Offered>> + Send>> + Send + Sync;

/// The app's `(value, label)` choices.
#[derive(Clone)]
pub(crate) struct Source(Arc<Offer>);

impl fmt::Debug for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Source")
    }
}

/// The interface is only told that there is one.
pub(super) fn as_flag<S: Serializer>(_: &Option<Source>, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_bool(true)
}

impl Source {
    /// `choices` gives `(value, label)`, or [`Source::grouped`] `(group, value, label)`.
    pub(crate) fn new<F, Fut>(choices: F) -> Self
    where
        F: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<(String, String)>> + Send + 'static,
    {
        Self(Arc::new(move |choosing| {
            let found = choices(choosing);
            Box::pin(async move {
                let all = found.await;
                all.into_iter().map(|(v, l)| (None, v, l)).collect()
            })
        }))
    }

    pub(crate) fn grouped<F, Fut>(choices: F) -> Self
    where
        F: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<(String, String, String)>> + Send + 'static,
    {
        Self(Arc::new(move |choosing| {
            let found = choices(choosing);
            Box::pin(async move {
                let all = found.await;
                all.into_iter().map(|(g, v, l)| (Some(g), v, l)).collect()
            })
        }))
    }

    /// What the app offers `pid`, without blank values or repeats. A blank
    /// value is what choosing nothing sends.
    pub(crate) async fn offered(
        &self,
        ctx: &AppContext,
        pid: &str,
        record: Option<Value>,
    ) -> Vec<Choice> {
        let choosing = Choosing {
            ctx: ctx.clone(),
            user_pid: pid.to_string(),
            record,
        };
        let mut seen = HashSet::new();
        let mut all: Vec<Choice> = (self.0)(choosing)
            .await
            .into_iter()
            .filter(|(_, value, _)| !value.trim().is_empty() && seen.insert(value.clone()))
            .map(|(group, value, label)| Choice {
                group: group.filter(|g| !g.trim().is_empty()),
                ..Choice::new(value, label)
            })
            .collect();
        // A group is listed once, where it first appears; the rest come first.
        let mut order: Vec<&Option<String>> = vec![&None];
        for choice in &all {
            if !order.contains(&&choice.group) {
                order.push(&choice.group);
            }
        }
        let rank: Vec<Option<String>> = order.into_iter().cloned().collect();
        all.sort_by_key(|c| rank.iter().position(|g| g == &c.group));
        all
    }
}

impl Field {
    /// A [`select`](Field::select) whose `(value, label)` choices come from the
    /// app, such as out of the database or depending on who's asking. It's
    /// checked, filtered and shown like any `select`, and can be
    /// [`multiple`](Field::multiple).
    ///
    /// ```ignore
    /// Field::select_from("warehouse", |choosing| async move {
    ///     warehouses_of(&choosing.ctx.db, &choosing.user_pid).await
    /// })
    /// ```
    ///
    /// It runs on every request that uses the resource, so keep it quick.
    /// [`Choosing::record`] is `None`, unless the field
    /// [`depends_on`](Field::depends_on) others. A value a record already holds may stay,
    /// even when it's no longer offered.
    pub fn select_from<F, Fut>(key: &str, choices: F) -> Self
    where
        F: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<(String, String)>> + Send + 'static,
    {
        let mut field = Self::new(key, Kind::Select);
        field.source = Some(Source::new(choices));
        field
    }

    /// [`select_from`](Field::select_from), with the choices listed under
    /// headings: `(group, value, label)`.
    ///
    /// ```ignore
    /// Field::select_from_grouped("city", |choosing| async move {
    ///     cities_of(&choosing.ctx.db)
    ///         .await
    ///         .into_iter()
    ///         .map(|c| (c.region, c.code, c.name))
    ///         .collect()
    /// })
    /// ```
    ///
    /// Those of a group are listed together, in the order the groups first
    /// appear, after any with none.
    pub fn select_from_grouped<F, Fut>(key: &str, choices: F) -> Self
    where
        F: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<(String, String, String)>> + Send + 'static,
    {
        let mut field = Self::new(key, Kind::Select);
        field.source = Some(Source::grouped(choices));
        field
    }

    /// Ask the app for this field's choices, as user `pid` gets them.
    pub(crate) async fn fill_choices(
        &mut self,
        ctx: &AppContext,
        pid: &str,
        record: Option<Value>,
    ) {
        let Some(source) = self.source.clone() else {
            return;
        };
        self.options = source.offered(ctx, pid, record).await;
    }

    /// Offer what `record` already holds too, so saving it again is accepted.
    pub(crate) fn keep(&mut self, record: &Value) {
        let held = match &record[&self.key] {
            Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
            value => value.as_str().into_iter().collect::<Vec<_>>(),
        };
        for value in held {
            if !value.is_empty() && !self.options.iter().any(|o| o.value == value) {
                self.options.push(Choice::new(value, value));
            }
        }
    }

    /// Why something that needs choices known at boot is on a field without
    /// them, if it is.
    pub(crate) fn bad_source(&self) -> Option<&'static str> {
        self.source.as_ref()?;
        if !self.tones.is_empty() {
            Some("`color` needs choices declared up front, not `select_from`")
        } else if self.filter_many {
            Some("`filterable_many` needs choices declared up front, not `select_from`")
        } else {
            None
        }
    }
}

impl Resource {
    /// This resource for saving `record`: what it holds stays on offer.
    pub(crate) fn keeping(&self, record: &Value) -> Cow<'_, Resource> {
        if self.fields.iter().all(|f| f.source.is_none()) {
            return Cow::Borrowed(self);
        }
        let mut theirs = self.clone();
        for field in &mut theirs.fields {
            if field.source.is_some() {
                field.keep(record);
            }
        }
        Cow::Owned(theirs)
    }
}
