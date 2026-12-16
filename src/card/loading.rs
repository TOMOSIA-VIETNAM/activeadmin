use std::{
    collections::HashSet,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use loco_rs::app::AppContext;
use serde_json::Value;

use super::{Boxed, Card, Source};

pub(super) type DashboardLoad =
    dyn Fn(DashboardCardContext) -> Boxed<Result<Value, String>> + Send + Sync;

/// The viewer and selected range for a dashboard value.
pub struct DashboardCardContext {
    pub app: AppContext,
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
    pub(crate) ranges: Option<Vec<(String, String)>>,
    pub(crate) initial_range: Option<String>,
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
                || self.ranges.is_some()
                || self.initial_range.is_some())
        {
            return Err("card loading and refresh options need a dashboard card".into());
        }
        if (self.interval.is_some() || self.manual || self.lazy || self.ranges.is_some())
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
        if let Some(ranges) = &self.ranges {
            if !matches!(source, Source::DashboardValue(_)) {
                return Err("`ranges` needs `Card::dashboard_value`".into());
            }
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
        if let Some(initial) = &self.initial_range {
            if self
                .ranges
                .as_ref()
                .is_none_or(|ranges| ranges.iter().all(|(key, _)| key != initial))
            {
                return Err("`initial_range` must name a declared range".into());
            }
        }
        Ok(())
    }

    pub(crate) fn range(&self, requested: Option<&str>) -> Option<&str> {
        let ranges = self.ranges.as_ref()?;
        ranges
            .iter()
            .find(|(key, _)| Some(key.as_str()) == requested)
            .or_else(|| {
                ranges
                    .iter()
                    .find(|(key, _)| Some(key) == self.initial_range.as_ref())
            })
            .or_else(|| ranges.first())
            .map(|(key, _)| key.as_str())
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
    /// locale, and range.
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

    /// The dashboard value's selectable range keys and display labels.
    #[must_use]
    pub fn ranges(mut self, ranges: &[(&str, &str)]) -> Self {
        self.loading.ranges = Some(
            ranges
                .iter()
                .map(|(key, label)| (key.to_string(), label.to_string()))
                .collect(),
        );
        self
    }

    /// Select this declared range first. Otherwise the first range is used.
    #[must_use]
    pub fn initial_range(mut self, range: &str) -> Self {
        self.loading.initial_range = Some(range.to_string());
        self
    }
}
