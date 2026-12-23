//! Cards on dashboards and resource pages.

mod chart;
mod loading;
mod metric;
mod records;
mod resource;

use std::{
    collections::{BTreeMap, HashSet},
    future::Future,
    pin::Pin,
    sync::Arc,
};

use crate::Context;
use serde::Serialize;
use serde_json::Value;

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{resource::access::Gate, Density, Tone};
pub(crate) use chart::ChartLoad;
pub use chart::ChartSeries;
pub use loading::DashboardCardContext;
pub(crate) use loading::Ranges;
pub use metric::MetricFormat;
pub use records::CardRow;
pub(crate) use records::{ListCard, TableCard};
pub use resource::ResourceCardContext;

type Boxed<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type ValueLoad = dyn Fn(Context) -> Boxed<Result<Value, String>> + Send + Sync;
type BarsLoad = dyn Fn(DashboardCardContext) -> Boxed<Result<Vec<Bar>, String>> + Send + Sync;

#[derive(Clone)]
pub(crate) enum Source {
    Value(Arc<ValueLoad>),
    ResourceValue(Arc<resource::ResourceLoad>),
    DashboardValue(Arc<loading::DashboardLoad>),
    Custom(Arc<loading::DashboardLoad>),
    Bars(Arc<BarsLoad>),
    Chart(Arc<ChartLoad>),
    Table(TableCard),
    List(ListCard),
    RecentActions,
}

#[derive(Serialize)]
pub(crate) struct Bar {
    label: String,
    value: f64,
}

/// One box on a dashboard or resource page.
///
/// ```ignore
/// ActiveAdmin::new("My App").card(Card::value("users", "Users", |ctx| async move {
///     users::Entity::find().count(&ctx.db).await.map_err(|e| e.to_string())
/// }))
/// ```
#[derive(Clone)]
pub struct Card {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) source: Source,
    pub(crate) component: Option<String>,
    pub(crate) link_resource: Option<String>,
    pub(crate) density: Option<Density>,
    pub(crate) empty_message: Option<String>,
    pub(crate) size: Option<(u8, u8)>,
    pub(crate) display_header: bool,
    pub(crate) view: Option<crate::View>,
    pub(crate) loading: loading::Loading,
    pub(crate) metric: Option<metric::MetricOptions>,
    /// The tones of a chart's slices or series, by label.
    pub(crate) colors: BTreeMap<String, Tone>,
    /// `None` shows it to everyone let into the panel.
    rule: Option<Gate>,
}

impl Card {
    /// A single number or short text. An `Err` is logged, and the card says it
    /// couldn't load.
    pub fn value<F, Fut, V>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<V, String>> + Send + 'static,
        V: Into<Value>,
    {
        Self::new(
            key,
            label,
            Source::Value(Arc::new(move |ctx| {
                let loading = load(ctx);
                Box::pin(async move { loading.await.map(Into::into) })
            })),
        )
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
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<(String, f64)>, String>> + Send + 'static,
    {
        Self::bars_from(key, label, move |ctx| load(ctx.app))
    }

    /// [`Card::bars`], with the viewer, locale and selected range available to
    /// its loader.
    pub fn dashboard_bars<F, Fut>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(DashboardCardContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<(String, f64)>, String>> + Send + 'static,
    {
        Self::bars_from(key, label, load).taking_range()
    }

    fn bars_from<F, Fut>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(DashboardCardContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<(String, f64)>, String>> + Send + 'static,
    {
        Self::new(
            key,
            label,
            Source::Bars(Arc::new(move |ctx| {
                let loading = load(ctx);
                Box::pin(async move {
                    let pairs = loading.await?;
                    Ok(pairs
                        .into_iter()
                        .map(|(label, value)| Bar { label, value })
                        .collect())
                })
            })),
        )
    }

    /// Show the signed-in user's latest actions on records they may still open.
    /// Register this dashboard card on a panel that keeps history.
    pub fn recent_actions() -> Self {
        Self::new("recent_actions", "", Source::RecentActions)
    }

    fn new(key: &str, label: &str, source: Source) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            source,
            component: None,
            link_resource: None,
            density: None,
            empty_message: None,
            size: None,
            display_header: true,
            view: None,
            loading: loading::Loading::default(),
            metric: None,
            colors: BTreeMap::new(),
            rule: None,
        }
    }

    /// Span up to four columns and twelve rows on wide screens.
    /// A phone uses one column and lets the card fit its contents.
    #[must_use]
    pub fn size(mut self, cols: u8, rows: u8) -> Self {
        self.size = Some((cols, rows));
        self
    }

    /// Draw a chart's slice or series with this label in the color of a tone,
    /// so it matches the same choice's label in a list. Slices and series
    /// without one take the panel's colors in turn.
    ///
    /// ```ignore
    /// Card::donut("orders", "Orders by status", orders_by_status)
    ///     .color("Shipped", Tone::Success)
    ///     .color("Cancelled", Tone::Danger)
    /// ```
    #[must_use]
    pub fn color(mut self, label: &str, tone: Tone) -> Self {
        self.colors.insert(label.to_string(), tone);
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
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.rule = Some(Gate::after(self.rule.take(), rule));
        self
    }

    pub(crate) async fn visible_to(&self, ctx: &Context, pid: &str) -> bool {
        match &self.rule {
            Some(rule) => rule.passes(ctx, pid).await,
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

impl ActiveAdmin {
    pub(crate) fn check_cards(&self) -> Result<()> {
        let mut previous = None;
        for (at, label) in &self.card_dividers {
            let wrong = if label.trim().is_empty() {
                "needs a label"
            } else if previous == Some(*at) || *at == self.cards.len() {
                "needs at least one card after it"
            } else {
                previous = Some(*at);
                continue;
            };
            return Err(Error::Message(format!(
                "admin `card_divider` {label:?} {wrong}"
            )));
        }
        Self::check_page_ranges(&self.cards, &self.card_ranges)
            .map_err(|reason| Error::Message(format!("admin `card_ranges`: {reason}")))?;
        self.check_card_set(&self.cards, false)
            .map_err(|reason| Error::Message(format!("admin {reason}")))
    }

    pub(crate) fn check_page_ranges(
        cards: &[crate::Card],
        ranges: &crate::card::Ranges,
    ) -> std::result::Result<(), String> {
        ranges.check()?;
        if ranges.options.is_none() {
            return Ok(());
        }
        let mut followed = false;
        for card in cards.iter().filter(|card| card.loading.follows(ranges)) {
            let key = &card.key;
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err(format!(
                    "card `{key}` reloads with the range, so it needs a key of letters, digits, '-' or '_'"
                ));
            }
            followed = true;
        }
        if !followed {
            return Err(
                "ranges need a card that reads them, such as a `dashboard_*` or custom card without ranges of its own"
                    .into(),
            );
        }
        Ok(())
    }

    pub(crate) fn check_card_set(
        &self,
        cards: &[crate::Card],
        on_resource: bool,
    ) -> std::result::Result<(), String> {
        let mut keys = HashSet::new();
        for card in cards {
            if !keys.insert(&card.key) {
                return Err(format!("card `{}` is added twice", card.key));
            }
            card.check(&self.resources, on_resource)
                .map_err(|reason| format!("card `{}`: {reason}", card.key))?;
            if card.component.is_some()
                && self.scripts.iter().all(|script| script.trim().is_empty())
            {
                return Err(format!(
                    "card `{}` has nothing to draw it: add a script with `ActiveAdmin::script`",
                    card.key
                ));
            }
        }
        Ok(())
    }
}
