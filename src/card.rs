//! The dashboard's cards: numbers, charts and records.

mod chart;
mod records;

use std::{future::Future, pin::Pin, sync::Arc};

use loco_rs::app::AppContext;
use serde::Serialize;
use serde_json::Value;

pub(crate) use chart::ChartLoad;
pub use chart::ChartSeries;
pub use records::{CardDensity, CardRow};
pub(crate) use records::{ListCard, TableCard};

type Boxed<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type Load = dyn Fn(AppContext) -> Boxed<Result<Data, String>> + Send + Sync;
type Rule = dyn Fn(AppContext, String) -> Boxed<bool> + Send + Sync;

#[derive(Clone)]
pub(crate) enum Source {
    Metric(Arc<Load>),
    Chart(Arc<ChartLoad>),
    Table(TableCard),
    List(ListCard),
}

/// What a card shows.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Data {
    Value(Value),
    Bars(Vec<Bar>),
}

#[derive(Serialize)]
pub(crate) struct Bar {
    label: String,
    value: f64,
}

/// One box on the dashboard.
///
/// ```ignore
/// Station::new("My App").card(Card::value("users", "Users", |ctx| async move {
///     users::Entity::find().count(&ctx.db).await.map_err(|e| e.to_string())
/// }))
/// ```
#[derive(Clone)]
pub struct Card {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) source: Source,
    pub(crate) link_resource: Option<String>,
    pub(crate) density: Option<CardDensity>,
    pub(crate) empty_message: Option<String>,
    pub(crate) size: Option<(u8, u8)>,
    pub(crate) display_header: bool,
    /// `None` shows it to everyone let into the panel.
    rule: Option<Arc<Rule>>,
}

impl Card {
    /// A single number or short text. An `Err` is logged, and the card says it
    /// couldn't load.
    pub fn value<F, Fut, V>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(AppContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<V, String>> + Send + 'static,
        V: Into<Value>,
    {
        Self::metric(key, label, move |ctx| {
            let loading = load(ctx);
            Box::pin(async move { loading.await.map(|v| Data::Value(v.into())) })
        })
    }

    /// A bar chart of `(label, value)` pairs, drawn in the order given.
    ///
    /// ```ignore
    /// Card::bars("by_status", "Products by status", |ctx| async move {
    ///     Ok(vec![("Draft".into(), 3.0), ("Published".into(), 12.0)])
    /// })
    /// ```
    pub fn bars<F, Fut>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(AppContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<(String, f64)>, String>> + Send + 'static,
    {
        Self::metric(key, label, move |ctx| {
            let loading = load(ctx);
            Box::pin(async move {
                let pairs = loading.await?;
                let bars = pairs
                    .into_iter()
                    .map(|(label, value)| Bar { label, value })
                    .collect();
                Ok(Data::Bars(bars))
            })
        })
    }

    fn metric(
        key: &str,
        label: &str,
        load: impl Fn(AppContext) -> Boxed<Result<Data, String>> + Send + Sync + 'static,
    ) -> Self {
        Self::new(key, label, Source::Metric(Arc::new(load)))
    }

    fn new(key: &str, label: &str, source: Source) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            source,
            link_resource: None,
            density: None,
            empty_message: None,
            size: None,
            display_header: true,
            rule: None,
        }
    }

    /// Span up to four columns and twelve rows on wide dashboards.
    /// A phone uses one column and lets the card fit its contents.
    #[must_use]
    pub fn size(mut self, cols: u8, rows: u8) -> Self {
        self.size = Some((cols, rows));
        self
    }

    /// Show or hide the title above the card body. The accessible name remains.
    #[must_use]
    pub fn display_header(mut self, display: bool) -> Self {
        self.display_header = display;
        self
    }

    /// Show the card only to some users, given their `pid`. Resource list
    /// cards also check who can read the resource and its records.
    #[must_use]
    pub fn authorize<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.rule = Some(Arc::new(move |ctx, pid| Box::pin(rule(ctx, pid))));
        self
    }

    pub(crate) async fn visible_to(&self, ctx: &AppContext, pid: &str) -> bool {
        match &self.rule {
            Some(rule) => rule(ctx.clone(), pid.to_string()).await,
            None => true,
        }
    }

    /// The resource that must be readable for this card to appear.
    pub(crate) fn resource(&self) -> Option<&str> {
        match &self.source {
            Source::List(list) => Some(&list.resource),
            _ => self.link_resource.as_deref(),
        }
    }
}
