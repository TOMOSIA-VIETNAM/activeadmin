//! Filters the app writes itself: a condition made from what the user picks.

use std::{future::Future, sync::Arc};

use crate::Context;
use sea_orm::Condition;

use crate::resource::{access::Gate, field::Source, Choice, Choosing, Resource};

type Make = Arc<dyn Fn(&str) -> Condition + Send + Sync>;

/// A filter shown only while another filter holds one of some values. Set by
/// [`CustomFilter::shown_when`] and [`Field::filter_shown_when`](crate::Field::filter_shown_when).
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct FilterWhen {
    /// The other filter's key: a column's or a custom filter's.
    pub(crate) key: String,
    pub(crate) values: Vec<String>,
}

impl FilterWhen {
    pub(crate) fn new(key: &str, values: &[&str]) -> Self {
        Self {
            key: key.to_string(),
            values: values.iter().map(ToString::to_string).collect(),
        }
    }

    /// Whether `other`, what the other filter is set to, holds one of the
    /// values. With `many`, it is several values separated by `,`; otherwise
    /// a `,` is part of the one value.
    pub(crate) fn holds(&self, other: Option<&str>, many: bool) -> bool {
        let other = other.unwrap_or_default();
        let wanted = |one: &str| !one.is_empty() && self.values.iter().any(|v| v == one);
        if many {
            other.split(',').any(wanted)
        } else {
            wanted(other)
        }
    }
}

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
    pub(crate) icon: Option<String>,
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
    /// Set by [`CustomFilter::shown_when`].
    pub(crate) when: Option<FilterWhen>,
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
            .map(|(value, label)| Choice::new(*value, *label))
            .collect();
        Self {
            key: key.to_string(),
            label: label.to_string(),
            icon: None,
            choices: Some(choices),
            many: false,
            default: None,
            source: None,
            see: None,
            when: None,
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
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.see = Some(Gate::new(check));
        self
    }

    /// Show this filter only while another filter, a column's or one of your
    /// own, is set to one of `values`. Otherwise it isn't drawn, its value is
    /// forgotten, and a request that sets it is refused.
    ///
    /// ```ignore
    /// CustomFilter::text("refund_reason", "Reason", reason)
    ///     .shown_when("status", &["refunded"])
    /// ```
    ///
    /// A filter that takes several counts if any of them is among `values`.
    /// The other filter has to exist and not be a range, and two filters can't
    /// wait on each other: `mount` refuses those.
    #[must_use]
    pub fn shown_when(mut self, key: &str, values: &[&str]) -> Self {
        self.when = Some(FilterWhen::new(key, values));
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

    /// [`multi_select`](CustomFilter::multi_select) with choices the app works
    /// out, as [`select_from`](CustomFilter::select_from) does. `condition` is
    /// given those picked, at least one, each among the choices offered to that
    /// user. A choice whose value holds a `,` is not offered, and there is no
    /// [`default`](CustomFilter::default).
    ///
    /// ```ignore
    /// CustomFilter::multi_select_from(
    ///     "warehouse",
    ///     "Warehouse",
    ///     |choosing| async move { warehouses_of(&choosing.ctx.db, &choosing.user_pid).await },
    ///     |picked| {
    ///         picked.iter().fold(Condition::any(), |any, w| any.add(products::Column::Warehouse.eq(*w)))
    ///     },
    /// )
    /// ```
    pub fn multi_select_from<C, Fut, F>(key: &str, label: &str, choices: C, condition: F) -> Self
    where
        C: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<(String, String)>> + Send + 'static,
        F: Fn(&[&str]) -> Condition + Send + Sync + 'static,
    {
        let split = move |text: &str| condition(&text.split(',').collect::<Vec<_>>());
        Self {
            many: true,
            choices: Some(Vec::new()),
            source: Some(Source::new(choices)),
            ..Self::select(key, label, &[], split)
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
            icon: None,
            choices: None,
            many: false,
            default: None,
            source: None,
            see: None,
            when: None,
            condition: Arc::new(condition),
        }
    }

    /// A picture beside the label, such as [`Icon::heroicon`](crate::Icon::heroicon) or an emoji.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Ask the app for the choices, as user `pid` gets them.
    pub(crate) async fn fill_choices(&mut self, ctx: &Context, pid: &str) {
        if let Some(source) = &self.source {
            let mut choices = source.offered(ctx, pid, None).await;
            // Picked ones are sent separated by `,`, so one holding a `,`
            // would be read as others.
            if self.many {
                choices.retain(|choice| !choice.value.contains(','));
            }
            self.choices = Some(choices);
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
