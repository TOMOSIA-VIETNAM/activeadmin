use std::{collections::HashSet, future::Future, sync::Arc};

use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Boxed, Card, Source};
use crate::{resource::MAX_PER_PAGE, Density, Id, Kind, Resource};

type TableLoad = dyn Fn(AppContext) -> Boxed<Result<Vec<CardRow>, String>> + Send + Sync;

#[derive(Clone)]
pub(crate) struct TableCard {
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) load: Arc<TableLoad>,
}

#[derive(Clone)]
pub(crate) struct ListCard {
    pub(crate) resource: String,
    pub(crate) fields: Vec<String>,
    pub(crate) limit: u64,
}

/// One table row, with one text, number, boolean or null value per header.
#[derive(Deserialize, Serialize)]
pub struct CardRow {
    pub(crate) cells: Vec<Value>,
    pub(crate) record: Option<Id>,
}

impl CardRow {
    pub fn new<V: Into<Value>>(cells: impl IntoIterator<Item = V>) -> Self {
        Self {
            cells: cells.into_iter().map(Into::into).collect(),
            record: None,
        }
    }

    /// Open this record in the resource set by [`Card::row_links`].
    #[must_use]
    pub fn record(mut self, id: impl Into<Id>) -> Self {
        self.record = Some(id.into());
        self
    }
}

impl Card {
    /// A table of short rows returned by the app. Each header has a key for
    /// translations and a label. Cells follow the order of the headers.
    pub fn table<F, Fut>(key: &str, label: &str, headers: &[(&str, &str)], load: F) -> Self
    where
        F: Fn(AppContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<CardRow>, String>> + Send + 'static,
    {
        Self::new(
            key,
            label,
            Source::Table(TableCard {
                headers: headers
                    .iter()
                    .map(|(key, label)| (key.to_string(), label.to_string()))
                    .collect(),
                load: Arc::new(move |ctx| Box::pin(load(ctx))),
            }),
        )
    }

    /// A list of up to `limit` records (1–100) in the resource's default
    /// order. Choose the index fields to show, in order. Each item opens its
    /// record and uses the same field renderers as the resource.
    pub fn list(key: &str, label: &str, resource: &str, fields: &[&str], limit: u64) -> Self {
        Self::new(
            key,
            label,
            Source::List(ListCard {
                resource: resource.to_string(),
                fields: fields.iter().map(|key| key.to_string()).collect(),
                limit,
            }),
        )
    }

    /// The record resource of a table. Rows that name a record outside the
    /// user's readable rows are omitted.
    #[must_use]
    pub fn row_links(mut self, resource: &str) -> Self {
        self.link_resource = Some(resource.to_string());
        self
    }

    /// Vertical spacing on a table or list card.
    #[must_use]
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// What a chart, table or list card says when it has no data.
    #[must_use]
    pub fn empty_message(mut self, text: &str) -> Self {
        self.empty_message = Some(text.to_string());
        self
    }

    pub(crate) fn check(&self, resources: &[Resource], on_resource: bool) -> Result<(), String> {
        self.loading.check(&self.key, &self.source, on_resource)?;
        if !self.colors.is_empty() && !matches!(self.source, Source::Chart(_)) {
            return Err("only a chart card uses `color`".into());
        }
        let scoped = matches!(self.source, Source::ResourceValue(_));
        match (on_resource, scoped) {
            (true, false) => return Err("a resource card needs `Card::resource_value`".into()),
            (false, true) => return Err("`Card::resource_value` belongs on a resource".into()),
            _ => {}
        }
        if matches!(self.source, Source::Custom(_)) {
            let plain = |key: &str| {
                !key.is_empty()
                    && key
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            };
            if !plain(&self.key) || self.label.trim().is_empty() {
                return Err(
                    "a custom card needs a key of letters, digits, '-' or '_' and a label".into(),
                );
            }
            if !self.component.as_deref().is_some_and(plain) {
                return Err(
                    "a custom card needs a `component` key of letters, digits, '-' or '_'".into(),
                );
            }
        } else if self.component.is_some() {
            return Err("only a custom card uses `component`".into());
        }
        if self.view.is_some() && (!scoped || self.view == Some(crate::View::Export)) {
            return Err("`visible_on` is for resource cards on Index or Show".into());
        }
        if scoped
            && (self.key.trim().is_empty()
                || self.key.contains('.')
                || self.label.trim().is_empty())
        {
            return Err("a resource card needs a key without dots and a label".into());
        }
        if self
            .size
            .is_some_and(|(cols, rows)| !(1..=4).contains(&cols) || !(1..=12).contains(&rows))
        {
            return Err("`size` needs 1–4 columns and 1–12 rows".into());
        }
        if let Some(options) = &self.metric {
            if !matches!(
                self.source,
                Source::Value(_) | Source::DashboardValue(_) | Source::ResourceValue(_)
            ) {
                return Err(
                    "only a value card uses `prefix`, `suffix`, `format` or `trend`".into(),
                );
            }
            options.check(on_resource)?;
        }
        let resource = self
            .resource()
            .map(|name| {
                resources
                    .iter()
                    .find(|resource| resource.name == name)
                    .ok_or_else(|| format!("resource `{name}` is not registered"))
            })
            .transpose()?;
        if self.link_resource.is_some() && !matches!(self.source, Source::Table(_)) {
            return Err("only a table card uses `row_links`".into());
        }
        match &self.source {
            Source::Table(table) => {
                if table.headers.is_empty() {
                    return Err("a table needs at least one header".into());
                }
                let mut seen = HashSet::new();
                for (key, label) in &table.headers {
                    if key.trim().is_empty() || key.contains('.') || !seen.insert(key) {
                        return Err(format!(
                            "a table header needs a unique key without dots: `{key}`"
                        ));
                    }
                    if label.trim().is_empty() {
                        return Err(format!("header `{key}` needs a label"));
                    }
                }
            }
            Source::List(list) => {
                let resource = resource.expect("a list declares a resource");
                if !(1..=MAX_PER_PAGE).contains(&list.limit) {
                    return Err(format!("a list needs a limit from 1 to {MAX_PER_PAGE}"));
                }
                if list.fields.is_empty() {
                    return Err("a list needs at least one field".into());
                }
                let mut seen = HashSet::new();
                for key in &list.fields {
                    if !seen.insert(key) {
                        return Err(format!("the list names field `{key}` twice"));
                    }
                    if !resource.fields.iter().any(|f| {
                        &f.key == key
                            && f.on_index
                            && !matches!(f.kind, Kind::Password | Kind::Preview | Kind::Heading)
                    }) {
                        return Err(format!(
                            "field `{key}` is not an index field of `{}`",
                            resource.name
                        ));
                    }
                }
            }
            Source::Chart(_) => {
                if self.key.trim().is_empty()
                    || self.key.contains('.')
                    || self.label.trim().is_empty()
                {
                    return Err("a chart needs a key without dots and a label".into());
                }
                if self.density.is_some() {
                    return Err("only a table or list card uses `density`".into());
                }
                if self.metric.is_some() {
                    return Err("only a value card uses metric options".into());
                }
            }
            Source::Value(_)
            | Source::DashboardValue(_)
            | Source::Custom(_)
            | Source::ResourceValue(_)
            | Source::Bars(_)
                if self.density.is_some() || self.empty_message.is_some() =>
            {
                return Err("only a table or list card uses `density` or `empty_message`".into());
            }
            Source::RecentActions if self.density.is_some() => {
                return Err("only a table or list card uses `density`".into());
            }
            Source::RecentActions
            | Source::Value(_)
            | Source::DashboardValue(_)
            | Source::Custom(_)
            | Source::ResourceValue(_)
            | Source::Bars(_) => {}
        }
        Ok(())
    }
}
