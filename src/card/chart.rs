use std::{collections::HashMap, future::Future, sync::Arc};

use loco_rs::app::AppContext;
use serde::Serialize;

use super::{Boxed, Card, DashboardCardContext, Source};

pub(crate) type ChartLoad =
    dyn Fn(DashboardCardContext) -> Boxed<Result<Chart, String>> + Send + Sync;

/// A named series of (category, value) pairs for a dashboard chart.
pub struct ChartSeries {
    label: String,
    points: Vec<(String, f64)>,
}

impl ChartSeries {
    pub fn new(label: impl Into<String>, points: Vec<(String, f64)>) -> Self {
        Self {
            label: label.into(),
            points,
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum ChartKind {
    Line,
    Area,
    Column,
    Stacked,
    Pie,
    Donut,
}

#[derive(Serialize)]
pub(crate) struct Chart {
    kind: ChartKind,
    labels: Vec<String>,
    series: Vec<AlignedSeries>,
}

#[derive(Serialize)]
struct AlignedSeries {
    label: String,
    values: Vec<Option<f64>>,
}

impl Chart {
    fn new(kind: ChartKind, series: Vec<ChartSeries>) -> Result<Self, String> {
        let circular = matches!(kind, ChartKind::Pie | ChartKind::Donut);
        let mut labels = Vec::new();
        let mut indices = HashMap::new();
        let mut aligned = Vec::new();
        for ChartSeries { label, points } in series {
            if !circular && label.trim().is_empty() {
                return Err("a chart series needs a label".into());
            }
            let mut values = vec![None; labels.len()];
            for (category, value) in points {
                if category.trim().is_empty() || !value.is_finite() || (circular && value < 0.0) {
                    return Err(format!("invalid chart point at `{category}`"));
                }
                let index = *indices.entry(category.clone()).or_insert_with(|| {
                    labels.push(category.clone());
                    labels.len() - 1
                });
                values.resize(labels.len(), None);
                if values[index].replace(value).is_some() {
                    return Err(format!("duplicate chart category `{category}` in a series"));
                }
            }
            aligned.push(AlignedSeries { label, values });
        }
        // A pie of all zeros has no proportions to draw.
        if circular
            && !aligned
                .iter()
                .flat_map(|s| s.values.iter().flatten())
                .any(|&v| v > 0.0)
        {
            labels.clear();
            aligned.clear();
        }
        for series in &mut aligned {
            series.values.resize(labels.len(), None);
        }
        Ok(Self {
            kind,
            labels,
            series: aligned,
        })
    }
}

macro_rules! chart_card {
    ($(#[$doc:meta])* $method:ident, $ranged:ident, $kind:ident, $data:ty, $series:expr) => {
        $(#[$doc])*
        pub fn $method<F, Fut>(key: &str, label: &str, load: F) -> Self
        where
            F: Fn(AppContext) -> Fut + Send + Sync + 'static,
            Fut: Future<Output = Result<$data, String>> + Send + 'static,
        {
            Self::new(key, label, Source::Chart(Arc::new(move |ctx| {
                let loading = load(ctx.app);
                Box::pin(async move { Chart::new(ChartKind::$kind, ($series)(loading.await?)) })
            })))
        }

        #[doc = concat!("[`Card::", stringify!($method), "`], with the viewer, locale and selected range available to its loader.")]
        pub fn $ranged<F, Fut>(key: &str, label: &str, load: F) -> Self
        where
            F: Fn(DashboardCardContext) -> Fut + Send + Sync + 'static,
            Fut: Future<Output = Result<$data, String>> + Send + 'static,
        {
            Self::new(key, label, Source::Chart(Arc::new(move |ctx| {
                let loading = load(ctx);
                Box::pin(async move { Chart::new(ChartKind::$kind, ($series)(loading.await?)) })
            })))
            .taking_range()
        }
    };
}

impl Card {
    chart_card!(
        /// A line chart with one or more named series. Missing points leave gaps.
        line,
        dashboard_line,
        Line,
        Vec<ChartSeries>,
        std::convert::identity
    );
    chart_card!(
        /// A line chart with the area between each series and zero filled in.
        area,
        dashboard_area,
        Area,
        Vec<ChartSeries>,
        std::convert::identity
    );
    chart_card!(
        /// Vertical columns grouped by category.
        column,
        dashboard_column,
        Column,
        Vec<ChartSeries>,
        std::convert::identity
    );
    chart_card!(
        /// Vertical columns stacked by category. Negative values stack below zero.
        stacked,
        dashboard_stacked,
        Stacked,
        Vec<ChartSeries>,
        std::convert::identity
    );
    chart_card!(
        /// A pie chart of (label, value) pairs with nonnegative values.
        pie,
        dashboard_pie,
        Pie,
        Vec<(String, f64)>,
        |points| vec![ChartSeries::new("", points)]
    );
    chart_card!(
        /// A pie chart with a hollow center.
        donut,
        dashboard_donut,
        Donut,
        Vec<(String, f64)>,
        |points| vec![ChartSeries::new("", points)]
    );
}
