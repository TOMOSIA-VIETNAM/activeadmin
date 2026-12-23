//! Named dashboards besides the cards on the panel's front page.

use std::{collections::HashSet, future::Future};

use crate::Context;

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{resource::access::Gate, Card};

mod controls;

pub(crate) use controls::Control;
pub use controls::DashboardControls;

/// A dashboard of its own: a route, a menu entry and the cards on it.
///
/// The cards added with [`ActiveAdmin::card`](crate::ActiveAdmin::card) stay on the
/// front page. This is another page.
///
/// ```ignore
/// ActiveAdmin::new("Shop").dashboard(
///     Dashboard::new("sales", "Sales")
///         .description("What sold this week.")
///         .card(Card::value("orders", "Orders", |_| async { Ok(12) })),
/// )
/// ```
#[derive(Clone)]
pub struct Dashboard {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) description: Option<String>,
    pub(crate) group: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) cards: Vec<Card>,
    /// Each label and the index of the first card in its group.
    pub(crate) dividers: Vec<(usize, String)>,
    pub(crate) ranges: crate::card::Ranges,
    pub(crate) controls: Option<DashboardControls>,
    /// `None` shows it to everyone let into the panel.
    rule: Option<Gate>,
}

impl Dashboard {
    /// `key` is the address (`/admin/_dashboards/sales`); `label` is the menu
    /// and the page heading. Translate them under `dashboards.sales` and
    /// `dashboards.sales.description`.
    pub fn new(key: &str, label: &str) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            description: None,
            group: None,
            icon: None,
            cards: Vec::new(),
            dividers: Vec::new(),
            ranges: Default::default(),
            controls: None,
            rule: None,
        }
    }

    /// A line under the heading.
    #[must_use]
    pub fn description(mut self, text: &str) -> Self {
        self.description = Some(text.to_string());
        self
    }

    /// Put it under a heading in the menu, along with resources of the same
    /// group.
    #[must_use]
    pub fn group(mut self, group: &str) -> Self {
        self.group = Some(group.to_string());
        self
    }

    /// The picture before its name in the menu: the name of one the panel draws
    /// (`"box"`, `"users"`, …; see `docs/resources.md`), the address of one your
    /// app serves (`"/static/icons/box.svg"`), or an emoji.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Add a card. The same rules as a card on the front page apply, including
    /// who may see that one card.
    #[must_use]
    pub fn card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }

    /// Start a named group of cards. Add at least one card after it.
    /// Translate the label under `card_dividers` in the app's locale catalog.
    #[must_use]
    pub fn card_divider(mut self, label: &str) -> Self {
        self.dividers.push((self.cards.len(), label.to_string()));
        self
    }

    /// Ranges picked once for the whole dashboard, as keys and labels. Every
    /// `dashboard_*` card without ranges of its own loads with the one picked.
    /// Translate a label under `dashboards.sales.ranges.week`.
    ///
    /// ```ignore
    /// Dashboard::new("sales", "Sales")
    ///     .ranges(&[("week", "Last 7 days"), ("month", "Last 30 days")])
    ///     .card(Card::dashboard_value("orders", "Orders", |selection| async move {
    ///         count_orders(&selection.app.db, selection.range.as_deref()).await
    ///     }))
    /// ```
    #[must_use]
    pub fn ranges(mut self, ranges: &[(&str, &str)]) -> Self {
        self.ranges.set(ranges);
        self
    }

    /// Select this declared range first. Otherwise the first range is used.
    #[must_use]
    pub fn initial_range(mut self, range: &str) -> Self {
        self.ranges.initial = Some(range.to_string());
        self
    }

    /// Buttons and links beside the heading.
    ///
    /// ```ignore
    /// Dashboard::new("sales", "Sales").controls(|c| {
    ///     c.refresh()
    ///         .action("products", "sync")
    ///         .link("Reports", "/reports")
    /// })
    /// ```
    #[must_use]
    pub fn controls(mut self, build: impl FnOnce(DashboardControls) -> DashboardControls) -> Self {
        self.controls = Some(build(self.controls.take().unwrap_or_default()));
        self
    }

    /// Offer the dashboard only to some users, given their `pid`. Someone who
    /// fails it is not shown the menu entry, and its card addresses answer
    /// as if the dashboard were not there.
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
}

impl ActiveAdmin {
    pub(crate) fn check_dashboards(&self) -> Result<()> {
        let mut keys = HashSet::new();
        for board in &self.dashboards {
            let plain = !board.key.is_empty()
                && board
                    .key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !plain {
                return Err(Error::Message(format!(
                    "dashboard `{}` needs a key of letters, digits, `-` and `_`",
                    board.key
                )));
            }
            if !keys.insert(&board.key) {
                return Err(Error::Message(format!(
                    "dashboard `{}` is added twice",
                    board.key
                )));
            }
            if board.cards.is_empty() {
                return Err(Error::Message(format!(
                    "dashboard `{}` needs a card",
                    board.key
                )));
            }
            let mut previous = None;
            for (at, label) in &board.dividers {
                let wrong = if label.trim().is_empty() {
                    "needs a label"
                } else if previous == Some(*at) || *at == board.cards.len() {
                    "needs at least one card after it"
                } else {
                    previous = Some(*at);
                    continue;
                };
                return Err(Error::Message(format!(
                    "dashboard `{}` divider {label:?} {wrong}",
                    board.key
                )));
            }
            if let Some(controls) = &board.controls {
                controls
                    .check(&self.resources)
                    .and_then(|()| Self::check_reloaded_cards(&board.cards, controls))
                    .map_err(|reason| {
                        Error::Message(format!("dashboard `{}`: {reason}", board.key))
                    })?;
            }
            Self::check_page_ranges(&board.cards, &board.ranges)
                .map_err(|reason| Error::Message(format!("dashboard `{}`: {reason}", board.key)))?;
            self.check_card_set(&board.cards, false)
                .map_err(|reason| Error::Message(format!("dashboard `{}`: {reason}", board.key)))?;
        }
        Ok(())
    }

    fn check_reloaded_cards(
        cards: &[crate::Card],
        controls: &crate::DashboardControls,
    ) -> std::result::Result<(), String> {
        if !controls.reloads() {
            return Ok(());
        }
        for card in cards {
            let key = &card.key;
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err(format!(
                    "card `{key}` reloads with the controls, so it needs a key of letters, digits, '-' or '_'"
                ));
            }
        }
        Ok(())
    }
}
