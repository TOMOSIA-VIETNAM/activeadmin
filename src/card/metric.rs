use std::{future::Future, sync::Arc};

use loco_rs::app::AppContext;
use serde::Serialize;
use serde_json::{json, Value};

use super::{Boxed, Card};

type Previous = dyn Fn(AppContext) -> Boxed<Result<f64, String>> + Send + Sync;

/// Locale-aware number formatting for a value card.
#[derive(Clone, Copy, Serialize)]
#[serde(tag = "style", rename_all = "snake_case")]
pub enum MetricFormat {
    /// Show a fixed number of fractional digits (0–20).
    Decimal { digits: u8 },
    /// Shorten large numbers using the locale's compact notation.
    Compact,
}

#[derive(Clone, Default)]
pub(crate) struct MetricOptions {
    prefix: Option<String>,
    suffix: Option<String>,
    format: Option<MetricFormat>,
    previous: Option<Arc<Previous>>,
}

impl Card {
    /// Text to place immediately before the value.
    #[must_use]
    pub fn prefix(mut self, text: &str) -> Self {
        self.metric.get_or_insert_default().prefix = Some(text.to_string());
        self
    }

    /// Text to place immediately after the value.
    #[must_use]
    pub fn suffix(mut self, text: &str) -> Self {
        self.metric.get_or_insert_default().suffix = Some(text.to_string());
        self
    }

    /// Format a value card's numeric result in the viewer's locale.
    #[must_use]
    pub fn format(mut self, format: MetricFormat) -> Self {
        self.metric.get_or_insert_default().format = Some(format);
        self
    }

    /// Compare a numeric value card with the result of a previous-period query.
    #[must_use]
    pub fn trend<F, Fut>(mut self, previous: F) -> Self
    where
        F: Fn(AppContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<f64, String>> + Send + 'static,
    {
        self.metric.get_or_insert_default().previous =
            Some(Arc::new(move |ctx| Box::pin(previous(ctx))));
        self
    }
}

impl MetricOptions {
    pub(super) fn check(&self, on_resource: bool) -> Result<(), String> {
        if on_resource && self.previous.is_some() {
            return Err("`trend` needs a dashboard value card".into());
        }
        if matches!(self.format, Some(MetricFormat::Decimal { digits }) if digits > 20) {
            return Err("a metric format needs 0 to 20 fractional digits".into());
        }
        Ok(())
    }

    pub(crate) async fn data(&self, ctx: AppContext, value: Value) -> Result<Value, String> {
        let number = value.as_f64();
        if (self.format.is_some() || self.previous.is_some()) && number.is_none() {
            return Err("a formatted or compared metric needs a numeric value".into());
        }

        let trend = if let Some(previous) = &self.previous {
            let previous = previous(ctx).await?;
            if !previous.is_finite() {
                return Err("a metric comparison needs a finite previous value".into());
            }
            let current = number.expect("comparison requires a number");
            let change = change(current, previous);
            Some(json!({ "change": change }))
        } else {
            None
        };

        Ok(json!({
            "value": value,
            "display": {
                "prefix": self.prefix, "suffix": self.suffix, "format": self.format, "trend": trend,
            },
        }))
    }
}

fn change(current: f64, previous: f64) -> Option<f64> {
    if current == previous {
        return Some(0.0);
    }
    if previous == 0.0 {
        return None;
    }
    let difference = current - previous;
    let ratio = if difference.is_finite() {
        difference / previous.abs()
    } else {
        current / previous.abs() - previous.signum()
    };
    ratio.is_finite().then_some(ratio)
}
