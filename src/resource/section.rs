//! Grouping a record's fields on its page and form.

use std::{future::Future, sync::Arc};

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    access::{Gate, When},
    Field, Resource,
};
use crate::Context;

type Badge = Arc<dyn Fn(&Value) -> u64 + Send + Sync>;

#[derive(Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Loading {
    #[default]
    Eager,
    Lazy,
    Manual,
}

/// A named group of fields.
#[derive(Clone)]
pub(crate) struct Section {
    pub label: String,
    /// Behind a tab, rather than always shown.
    pub tab: bool,
    /// Beside the other fields, in a narrow column of its own. It has no
    /// label.
    pub side: bool,
    pub key: Option<String>,
    pub description: Option<String>,
    pub loading: Loading,
    pub visible: bool,
    pub see: Option<Gate>,
    pub when: Option<When>,
    badge: Option<Badge>,
    pub configured: bool,
}

impl Section {
    fn new(label: &str, tab: bool, side: bool, configured: bool) -> Self {
        Self {
            label: label.to_owned(),
            tab,
            side,
            configured,
            key: None,
            description: None,
            loading: Loading::Eager,
            visible: true,
            see: None,
            when: None,
            badge: None,
        }
    }

    pub(crate) fn shown(&self, row: &Value) -> bool {
        self.visible && self.when.as_ref().is_none_or(|when| when.holds(row))
    }

    pub(crate) fn deferred(&self) -> bool {
        self.loading != Loading::Eager
    }
}

/// A resource tab with its own content and display options.
pub struct Tab {
    section: Section,
    fields: Vec<Field>,
}

impl Tab {
    pub fn new(label: &str) -> Self {
        Self {
            section: Section::new(label, true, false, true),
            fields: Vec::new(),
        }
    }

    /// Stable fragment identifier, independent of the label and declaration order.
    #[must_use]
    pub fn key(mut self, key: &str) -> Self {
        self.section.key = Some(key.to_owned());
        self
    }

    /// A count beside the title on a saved record. The callback gets the stored row.
    #[must_use]
    pub fn badge(mut self, count: impl Fn(&Value) -> u64 + Send + Sync + 'static) -> Self {
        self.section.badge = Some(Arc::new(count));
        self
    }

    /// Fetch the tab's content on the record page when first selected.
    #[must_use]
    pub fn lazy(mut self) -> Self {
        self.section.loading = Loading::Lazy;
        self
    }

    /// Fetch the content on the record page only when the viewer presses Load.
    #[must_use]
    pub fn manual(mut self) -> Self {
        self.section.loading = Loading::Manual;
        self
    }

    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.section.description = Some(description.to_owned());
        self
    }

    /// Choose which users see this tab and its fields.
    #[must_use]
    pub fn visible_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.section.see = Some(Gate::new(check));
        self
    }

    /// Show the tab on a saved record only if the predicate holds.
    #[must_use]
    pub fn visible_when(mut self, check: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        self.section.when = Some(When::new(check));
        self
    }

    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.fields.extend(fields);
        self
    }
}

/// A resource panel with a heading and optional description.
pub struct Panel {
    section: Section,
    fields: Vec<Field>,
}

impl Panel {
    pub fn new(label: &str) -> Self {
        Self {
            section: Section::new(label, false, false, true),
            fields: Vec::new(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.section.description = Some(description.to_owned());
        self
    }

    /// Choose which users see this panel and its fields.
    #[must_use]
    pub fn visible_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.section.see = Some(Gate::new(check));
        self
    }

    /// Show the panel on a saved record only if the predicate holds.
    #[must_use]
    pub fn visible_when(mut self, check: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        self.section.when = Some(When::new(check));
        self
    }

    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.fields.extend(fields);
        self
    }
}

impl Resource {
    /// Add a section menu to record pages and forms. It jumps to visible panels
    /// and tabs, and on the record page it also links to related lists.
    #[must_use]
    pub fn section_nav(mut self) -> Self {
        self.section_nav = true;
        self
    }

    /// Add fields under their own heading, on a record's page and in its form.
    ///
    /// ```ignore
    /// .field(Field::text("name"))
    /// .panel("Pricing", [Field::number("price"), Field::number("cost")])
    /// ```
    #[must_use]
    pub fn panel(self, label: &str, fields: impl IntoIterator<Item = Field>) -> Self {
        self.section(Section::new(label, false, false, false), fields)
    }

    /// Add fields behind a tab. All of a resource's tabs share one tab bar,
    /// below its other fields.
    ///
    /// ```ignore
    /// .tab("Description", [Field::textarea("description")])
    /// .tab("Media", [Field::file("photo")])
    /// ```
    #[must_use]
    pub fn tab(self, label: &str, fields: impl IntoIterator<Item = Field>) -> Self {
        self.section(Section::new(label, true, false, false), fields)
    }

    /// Add a tab with display options.
    #[must_use]
    pub fn tab_with(self, tab: Tab) -> Self {
        self.section(tab.section, tab.fields)
    }

    /// Add a panel with display options.
    #[must_use]
    pub fn panel_with(self, panel: Panel) -> Self {
        self.section(panel.section, panel.fields)
    }

    /// Add fields in a narrow column beside the others, such as the ones that
    /// say where a record stands rather than what it is. A resource has one
    /// sidebar, and its fields take the whole column, so they can't have a
    /// [`width`](Field::width).
    ///
    /// ```ignore
    /// .sidebar([Field::select("status", &[("draft", "Draft")]), Field::datetime("created_at")])
    /// ```
    #[must_use]
    pub fn sidebar(self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.section(Section::new("", false, true, false), fields)
    }

    fn section(mut self, section: Section, fields: impl IntoIterator<Item = Field>) -> Self {
        let index = self.sections.len();
        self.sections.push(section);
        fields.into_iter().fold(self, |resource, mut field| {
            field.section = Some(index);
            resource.field(field)
        })
    }

    /// User visibility is resolved first. Record predicates affect the layout
    /// without changing what can be read or written on other surfaces.
    pub(crate) fn section_status(&self, row: &Value) -> Map<String, Value> {
        let mut status = Map::new();
        for (index, section) in self.sections.iter().enumerate() {
            if !section.visible
                || !self
                    .fields
                    .iter()
                    .any(|f| f.section == Some(index) && (f.on_show || f.on_form))
            {
                continue;
            }
            if !section.shown(row) {
                status.insert(index.to_string(), serde_json::json!({ "hidden": true }));
            } else if let Some(badge) = &section.badge {
                status.insert(
                    index.to_string(),
                    serde_json::json!({ "badge": badge(row) }),
                );
            }
        }
        status
    }
}
