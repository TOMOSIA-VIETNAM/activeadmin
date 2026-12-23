use std::{
    collections::HashSet,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::Context;
use serde_json::Value;

use super::{Boxed, Card, Source};

pub(super) type DashboardLoad =
    dyn Fn(DashboardCardContext) -> Boxed<Result<Value, String>> + Send + Sync;

/// The viewer and selected range for a dashboard value.
#[non_exhaustive]
pub struct DashboardCardContext {
    pub app: Context,
    pub user_pid: String,
    pub locale: String,
    pub range: Option<String>,
}

#[derive(Clone, Default)]
pub(crate) struct Loading {
    pub(crate) interval: Option<Duration>,
    pub(crate) ttl: Option<Duration>,
    pub(crate) manual: bool,
    pub(crate) lazy: bool,
    /// Whether the loader is given a [`DashboardCardContext`] to read a range from.
    pub(crate) takes_range: bool,
    pub(crate) ranges: Ranges,
}

/// The ranges a picker offers, on one card or on a whole dashboard.
#[derive(Clone, Default)]
pub(crate) struct Ranges {
    pub(crate) options: Option<Vec<(String, String)>>,
    pub(crate) initial: Option<String>,
}

impl Ranges {
    pub(crate) fn set(&mut self, ranges: &[(&str, &str)]) {
        self.options = Some(
            ranges
                .iter()
                .map(|(key, label)| (key.to_string(), label.to_string()))
                .collect(),
        );
    }

    pub(crate) fn declared(&self) -> bool {
        self.options.is_some() || self.initial.is_some()
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if let Some(ranges) = &self.options {
            let mut keys = HashSet::new();
            if ranges.is_empty()
                || ranges.iter().any(|(key, label)| {
                    key.is_empty()
                        || !key
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                        || label.trim().is_empty()
                        || !keys.insert(key)
                })
            {
                return Err("`ranges` needs options with unique keys (letters, digits, '-' or '_') and labels".into());
            }
        }
        if let Some(initial) = &self.initial {
            if self
                .options
                .as_ref()
                .is_none_or(|ranges| ranges.iter().all(|(key, _)| key != initial))
            {
                return Err("`initial_range` must name a declared range".into());
            }
        }
        Ok(())
    }

    /// The requested range if it is offered, else the one shown first.
    pub(crate) fn pick(&self, requested: Option<&str>) -> Option<&str> {
        let ranges = self.options.as_ref()?;
        let named =
            |wanted: Option<&str>| ranges.iter().find(|(key, _)| Some(key.as_str()) == wanted);
        named(requested)
            .or_else(|| named(self.initial.as_deref()))
            .or_else(|| ranges.first())
            .map(|(key, _)| key.as_str())
    }
}

impl Loading {
    pub(super) fn check(
        &self,
        key: &str,
        source: &Source,
        on_resource: bool,
    ) -> Result<(), String> {
        if on_resource
            && (self.interval.is_some()
                || self.ttl.is_some()
                || self.manual
                || self.lazy
                || self.ranges.declared())
        {
            return Err("card loading and refresh options need a dashboard card".into());
        }
        if (self.interval.is_some() || self.manual || self.lazy || self.ranges.options.is_some())
            && (key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)))
        {
            return Err("a reloadable card needs a key of letters, digits, '-' or '_'".into());
        }
        if self
            .interval
            .is_some_and(|interval| !(1..=i32::MAX as u128).contains(&interval.as_millis()))
        {
            return Err(
                "`refresh_every` needs an interval from 1 to 2147483647 milliseconds".into(),
            );
        }
        if self.ttl.is_some() && matches!(source, Source::RecentActions) {
            return Err(
                "recent actions must check current access on each load and cannot use `cache_for`"
                    .into(),
            );
        }
        if self
            .ttl
            .is_some_and(|ttl| ttl.is_zero() || Instant::now().checked_add(ttl).is_none())
        {
            return Err("`cache_for` needs a positive, representable duration".into());
        }
        if self.ranges.options.is_some() && !self.takes_range {
            return Err(
                "`ranges` needs a card that reads the range, such as `Card::dashboard_value`"
                    .into(),
            );
        }
        self.ranges.check()?;
        Ok(())
    }
    /// The range this card loads with: from its own picker if it has one, else
    /// from its dashboard's if the card reads a range at all.
    pub(crate) fn range<'a>(
        &'a self,
        page: &'a Ranges,
        requested: Option<&str>,
    ) -> Option<&'a str> {
        if self.ranges.options.is_some() {
            self.ranges.pick(requested)
        } else if self.takes_range {
            page.pick(requested)
        } else {
            None
        }
    }

    pub(crate) fn follows(&self, page: &Ranges) -> bool {
        self.takes_range && self.ranges.options.is_none() && page.options.is_some()
    }
}

impl Card {
    /// A dashboard value with the viewer, locale, and selected range available
    /// to its loader.
    pub fn dashboard_value<F, Fut, V>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(DashboardCardContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<V, String>> + Send + 'static,
        V: Into<Value>,
    {
        Self::new(
            key,
            label,
            Source::DashboardValue(Arc::new(move |ctx| {
                let loading = load(ctx);
                Box::pin(async move { loading.await.map(Into::into) })
            })),
        )
        .taking_range()
    }

    /// A dashboard card with JSON data drawn by an app script. The loader
    /// receives the viewer, locale and selected range.
    pub fn custom<F, Fut, V>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(DashboardCardContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<V, String>> + Send + 'static,
        V: Into<Value>,
    {
        Self::new(
            key,
            label,
            Source::Custom(Arc::new(move |ctx| {
                let loading = load(ctx);
                Box::pin(async move { loading.await.map(Into::into) })
            })),
        )
        .taking_range()
    }

    /// Name the renderer that the app registers with `activeadmin.card`.
    #[must_use]
    pub fn component(mut self, key: &str) -> Self {
        self.component = Some(key.to_string());
        self
    }

    pub(super) fn taking_range(mut self) -> Self {
        self.loading.takes_range = true;
        self
    }

    /// Add a control that reruns this card's query immediately.
    #[must_use]
    pub fn refresh_button(mut self) -> Self {
        self.loading.manual = true;
        self
    }

    /// Reload this dashboard card at the given interval while its page is open.
    #[must_use]
    pub fn refresh_every(mut self, interval: Duration) -> Self {
        self.loading.interval = Some(interval);
        self
    }

    /// Keep successful dashboard loads for this duration, per viewer,
    /// locale, dashboard, and range.
    #[must_use]
    pub fn cache_for(mut self, ttl: Duration) -> Self {
        self.loading.ttl = Some(ttl);
        self
    }

    /// Load this dashboard card when it enters the viewport.
    #[must_use]
    pub fn lazy(mut self) -> Self {
        self.loading.lazy = true;
        self
    }

    /// This card's own selectable range keys and display labels. A card
    /// without them follows its dashboard's ranges, if there are any.
    #[must_use]
    pub fn ranges(mut self, ranges: &[(&str, &str)]) -> Self {
        self.loading.ranges.set(ranges);
        self
    }

    /// Select this declared range first. Otherwise the first range is used.
    #[must_use]
    pub fn initial_range(mut self, range: &str) -> Self {
        self.loading.ranges.initial = Some(range.to_string());
        self
    }
}
