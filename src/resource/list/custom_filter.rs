//! Filters the app writes itself: a condition made from what the user picks.

use std::sync::Arc;

use sea_orm::Condition;

use crate::resource::{Choice, Resource};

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
            condition: Arc::new(condition),
        }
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
            condition: Arc::new(condition),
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
