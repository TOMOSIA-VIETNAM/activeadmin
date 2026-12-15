//! Filters the app writes itself: a condition made from what the user picks.

use std::{future::Future, sync::Arc};

use loco_rs::app::AppContext;
use sea_orm::Condition;

use crate::resource::{access::Gate, field::Source, Choice, Choosing, Resource};

type Make = Arc<dyn Fn(&str) -> Condition + Send + Sync>;

/// A filter on the list that runs your own condition.
///
/// ```ignore
/// products::resource().filter(CustomFilter::select(
///     "stock",
///     "Stock",
///     &[("out", "Sold out"), ("low", "Running low")],
///     |value| match value {
///         "out" => Condition::all().add(products::Column::Stock.eq(0)),
///         _ => Condition::all().add(products::Column::Stock.between(1, 5)),
///     },
/// ))
/// ```
#[derive(Clone)]
pub struct CustomFilter {
    pub(crate) key: String,
    pub(crate) label: String,
    /// `None` when the user types the value instead of picking it.
    pub(crate) choices: Option<Vec<Choice>>,
    /// Whether several choices may be picked, separated by `,`.
    pub(crate) many: bool,
    /// Set by [`CustomFilter::default`].
    pub(crate) default: Option<String>,
    /// Set by [`CustomFilter::select_from`]: the choices are filled in, for
    /// each user, in the copy of the resource made for them.
    pub(crate) source: Option<Source>,
    /// Set by [`CustomFilter::visible_if`].
    pub(crate) see: Option<Gate>,
    condition: Make,
}

impl CustomFilter {
    /// A dropdown of `(value, label)` choices. `condition` is only ever given
    /// one of these values. `key` appears in URLs, `label` beside the filter.
    pub fn select<F>(key: &str, label: &str, choices: &[(&str, &str)], condition: F) -> Self
    where
        F: Fn(&str) -> Condition + Send + Sync + 'static,
    {
        let choices = choices
            .iter()
            .map(|(value, label)| Choice {
                value: (*value).to_string(),
                label: (*label).to_string(),
            })
            .collect();
        Self {
            key: key.to_string(),
            label: label.to_string(),
            choices: Some(choices),
            many: false,
            default: None,
            source: None,
            see: None,
            condition: Arc::new(condition),
        }
    }

    /// A dropdown whose `(value, label)` choices the app works out, such as out
    /// of the database or for whoever is asking. `condition` is only ever
    /// given one of the values offered to that user.
    ///
    /// ```ignore
    /// CustomFilter::select_from(
    ///     "warehouse",
    ///     "Warehouse",
    ///     |choosing| async move { warehouses_of(&choosing.ctx.db, &choosing.user_pid).await },
    ///     |value| Condition::all().add(products::Column::Warehouse.eq(value)),
    /// )
    /// ```
    ///
    /// It runs each time the panel loads what the user may see, so keep it
    /// quick. The choices are then what the filter takes, so a value offered to
    /// someone else is refused. It has no [`default`](CustomFilter::default),
    /// which would have to be known at boot.
    pub fn select_from<C, Fut, F>(key: &str, label: &str, choices: C, condition: F) -> Self
    where
        C: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<(String, String)>> + Send + 'static,
        F: Fn(&str) -> Condition + Send + Sync + 'static,
    {
        Self {
            // Until filled in, it takes nothing.
            choices: Some(Vec::new()),
            source: Some(Source::new(choices)),
            ..Self::select(key, label, &[], condition)
        }
    }

    /// Show this filter only to users `check` says yes to, given their `pid`.
    /// For everyone else it doesn't exist: not in the list's filters, and a
    /// request that sets it is refused.
    ///
    /// ```ignore
    /// CustomFilter::text("cost", "Cost", cost).visible_if(|ctx, pid| async move {
    ///     is_manager(&ctx, &pid).await
    /// })
    /// ```
    #[must_use]
    pub fn visible_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.see = Some(Gate::new(check));
        self
    }

    /// A list of `(value, label)` choices, any number of which may be picked.
    /// `condition` is given those picked, at least one, each among `choices`.
    /// A value can't hold a `,`.
    ///
    /// ```ignore
    /// CustomFilter::multi_select(
    ///     "stock",
    ///     "Stock",
    ///     &[("out", "Sold out"), ("low", "Running low")],
    ///     |picked| {
    ///         picked.iter().fold(Condition::any(), |any, value| any.add(stock(value)))
    ///     },
    /// )
    /// ```
    pub fn multi_select<F>(key: &str, label: &str, choices: &[(&str, &str)], condition: F) -> Self
    where
        F: Fn(&[&str]) -> Condition + Send + Sync + 'static,
    {
        let split = move |text: &str| condition(&text.split(',').collect::<Vec<_>>());
        Self {
            many: true,
            ..Self::select(key, label, choices, split)
        }
    }

    /// What the filter is set to when the list opens, as in the URL. The
    /// interface sets it; a request to the API without the filter still gets
    /// every row, as does the trash.
    #[must_use]
    pub fn default(mut self, value: &str) -> Self {
        self.default = Some(value.to_string());
        self
    }

    /// A box to type in. `condition` is given whatever was typed, so pass it
    /// to the database as a value, never as part of a query's text.
    pub fn text<F>(key: &str, label: &str, condition: F) -> Self
    where
        F: Fn(&str) -> Condition + Send + Sync + 'static,
    {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            choices: None,
            many: false,
            default: None,
            source: None,
            see: None,
            condition: Arc::new(condition),
        }
    }

    /// Ask the app for the choices, as user `pid` gets them.
    pub(crate) async fn fill_choices(&mut self, ctx: &AppContext, pid: &str) {
        if let Some(source) = &self.source {
            self.choices = Some(source.offered(ctx, pid, None).await);
        }
    }

    /// Whether `text` is one of the choices, or several where that's allowed.
    pub(crate) fn takes(&self, text: &str) -> bool {
        let Some(all) = &self.choices else {
            return true;
        };
        let known = |value: &str| all.iter().any(|c| c.value == value);
        if self.many {
            text.split(',').all(known)
        } else {
            known(text)
        }
    }

    /// The condition for `text`, or `None` if it isn't something to filter by.
    pub(crate) fn condition(&self, text: &str) -> Option<Condition> {
        self.takes(text).then(|| (self.condition)(text))
    }
}

impl Resource {
    /// Add a filter of your own to the list. For narrowing by one column,
    /// [`Field::filterable`](crate::Field::filterable) is enough.
    #[must_use]
    pub fn filter(mut self, filter: CustomFilter) -> Self {
        self.filters.push(filter);
        self
    }
}
