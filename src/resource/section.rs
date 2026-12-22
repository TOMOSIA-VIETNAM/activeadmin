//! Grouping a record's fields on its page and form.

use std::{
    collections::{BTreeSet, HashSet},
    future::Future,
    sync::Arc,
};

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    access::{Gate, When},
    Field, Kind, Resource, Width,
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
    /// Beside the other fields, in a narrow column of its own.
    pub side: bool,
    /// The sidebar goes before the other fields rather than after them.
    pub start: bool,
    /// A card on its own among the panels, whose title is the card's.
    pub card: bool,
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
            start: false,
            card: false,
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

/// The title and description at the top of a [`FieldCard`].
#[derive(Clone)]
pub(crate) struct CardFace {
    pub label: String,
    pub description: Option<String>,
}

/// Fields in a card of their own: among the panels with
/// [`Resource::field_card`], or inside a panel, a tab or the sidebar.
pub struct FieldCard {
    face: CardFace,
    fields: Vec<Field>,
}

impl FieldCard {
    /// The title is optional: pass `""` for none.
    pub fn new(label: &str) -> Self {
        Self {
            face: CardFace {
                label: label.to_owned(),
                description: None,
            },
            fields: Vec::new(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.face.description = Some(description.to_owned());
        self
    }

    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.fields.extend(fields);
        self
    }
}

/// What a group holds. A field's `card` counts from the group's first card
/// until the group is added to a resource.
#[derive(Default)]
struct Content {
    fields: Vec<Field>,
    cards: Vec<CardFace>,
}

impl Content {
    fn of(fields: impl IntoIterator<Item = Field>) -> Self {
        Self {
            fields: fields.into_iter().collect(),
            cards: Vec::new(),
        }
    }

    fn card(&mut self, card: FieldCard) {
        let index = self.cards.len();
        self.cards.push(card.face);
        self.fields.extend(card.fields.into_iter().map(|mut field| {
            field.card = Some(index);
            field
        }));
    }
}

/// A resource tab with its own content and display options.
pub struct Tab {
    section: Section,
    content: Content,
}

impl Tab {
    pub fn new(label: &str) -> Self {
        Self {
            section: Section::new(label, true, false, true),
            content: Content::default(),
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
        self.content.fields.extend(fields);
        self
    }

    /// Add a card of fields inside this tab, after those already in it.
    #[must_use]
    pub fn card(mut self, card: FieldCard) -> Self {
        self.content.card(card);
        self
    }
}

/// A resource panel with a heading and optional description.
pub struct Panel {
    section: Section,
    content: Content,
}

impl Panel {
    pub fn new(label: &str) -> Self {
        Self {
            section: Section::new(label, false, false, true),
            content: Content::default(),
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
        self.content.fields.extend(fields);
        self
    }

    /// Add a card of fields inside this panel, after those already in it.
    #[must_use]
    pub fn card(mut self, card: FieldCard) -> Self {
        self.content.card(card);
        self
    }
}

/// The narrow column beside a record's other fields, with display options.
pub struct Sidebar {
    section: Section,
    content: Content,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self::new()
    }
}

impl Sidebar {
    pub fn new() -> Self {
        Self {
            section: Section::new("", false, true, false),
            content: Content::default(),
        }
    }

    /// A heading above the column.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.section.label = title.to_owned();
        self
    }

    /// Put the column before the other fields, instead of after them. That is
    /// the left in a left-to-right language, and the top on a narrow screen.
    #[must_use]
    pub fn start(mut self) -> Self {
        self.section.start = true;
        self
    }

    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.content.fields.extend(fields);
        self
    }

    /// Add a card of fields inside this sidebar, after those already in it.
    #[must_use]
    pub fn card(mut self, card: FieldCard) -> Self {
        self.content.card(card);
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
        self.section(
            Section::new(label, false, false, false),
            Content::of(fields),
        )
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
        self.section(Section::new(label, true, false, false), Content::of(fields))
    }

    /// Add a tab with display options.
    #[must_use]
    pub fn tab_with(self, tab: Tab) -> Self {
        self.section(tab.section, tab.content)
    }

    /// Add a panel with display options.
    #[must_use]
    pub fn panel_with(self, panel: Panel) -> Self {
        self.section(panel.section, panel.content)
    }

    /// Add fields in a narrow column beside the others, such as the ones that
    /// say where a record stands rather than what it is. A resource has one
    /// sidebar, and its fields take the whole column, so they can't have a
    /// [`width`](Field::width). [`sidebar_with`](Self::sidebar_with) has more options.
    ///
    /// ```ignore
    /// .sidebar([Field::select("status", &[("draft", "Draft")]), Field::datetime("created_at")])
    /// ```
    #[must_use]
    pub fn sidebar(self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.sidebar_with(Sidebar::new().fields(fields))
    }

    /// Add the sidebar with a title, a side or cards of its own.
    ///
    /// ```ignore
    /// .sidebar_with(Sidebar::new().title("Publishing").start().fields([Field::datetime("created_at")]))
    /// ```
    #[must_use]
    pub fn sidebar_with(self, sidebar: Sidebar) -> Self {
        self.section(sidebar.section, sidebar.content)
    }

    /// Add a card of fields among the panels, lighter than a
    /// [`panel`](Resource::panel): its title is inside the card, or left out.
    ///
    /// ```ignore
    /// .field_card(FieldCard::new("Address").fields([Field::text("city"), Field::text("street")]))
    /// ```
    #[must_use]
    pub fn field_card(self, card: FieldCard) -> Self {
        let mut section = Section::new("", false, false, false);
        section.card = true;
        let mut content = Content::default();
        content.card(card);
        self.section(section, content)
    }

    /// Put the page's heading and buttons below the panels and cards declared
    /// so far, instead of at the top of the record page and form.
    ///
    /// ```ignore
    /// .field_card(FieldCard::new("").fields([Field::select("status", &[("draft", "Draft")])]))
    /// .page_header()
    /// .panel("Pricing", [Field::number("price")])
    /// ```
    #[must_use]
    pub fn page_header(mut self) -> Self {
        self.headers.push(self.sections.len());
        self
    }

    fn section(mut self, section: Section, content: Content) -> Self {
        let index = self.sections.len();
        let cards = self.field_cards.len();
        self.sections.push(section);
        self.field_cards.extend(content.cards);
        content
            .fields
            .into_iter()
            .fold(self, |resource, mut field| {
                field.section = Some(index);
                field.card = field.card.map(|card| card + cards);
                resource.field(field)
            })
    }

    /// The fields that share a row without filling it, on the record page or
    /// in the form.
    pub(crate) fn unfilled_rows(&self) -> Vec<Vec<&str>> {
        let mut unfilled = Vec::new();
        for on_page in [|f: &Field| f.on_show, |f: &Field| f.on_form] {
            let places: BTreeSet<_> = self.fields.iter().map(|f| (f.section, f.card)).collect();
            for place in places {
                let mut row = Vec::new();
                let mut used = 0;
                for field in self.fields.iter().filter(|f| {
                    (f.section, f.card) == place
                        && on_page(f)
                        && f.kind != Kind::Hidden
                        && !f.association_table
                }) {
                    // A heading takes a row, as a field without a width does.
                    let width = field.look.width.unwrap_or(Width::Full).sixths();
                    if used + width > 6 {
                        unfilled.push(std::mem::take(&mut row));
                        used = 0;
                    }
                    row.push(field.key.as_str());
                    used += width;
                    if used == 6 {
                        row.clear();
                        used = 0;
                    }
                }
                unfilled.push(row);
            }
        }
        let mut seen = HashSet::new();
        unfilled.retain(|row| !row.is_empty() && seen.insert(row.clone()));
        unfilled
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

#[cfg(test)]
mod tests {
    use super::*;

    mod people {
        use sea_orm::entity::prelude::*;
        use serde::{Deserialize, Serialize};

        #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
        #[sea_orm(table_name = "people")]
        pub struct Model {
            #[sea_orm(primary_key)]
            pub id: i64,
        }

        #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
        pub enum Relation {}

        impl ActiveModelBehavior for ActiveModel {}
    }

    fn half(key: &str) -> Field {
        Field::text(key).width(Width::Half)
    }

    #[test]
    fn finds_the_rows_whose_widths_leave_a_gap() {
        let resource = Resource::new::<people::Entity, people::ActiveModel>("people", "People")
            .field(half("first"))
            .field(half("last"))
            .field(Field::text("nick").width(Width::TwoThirds))
            .field(Field::text("bio"))
            .panel("Work", [half("job"), half("team").hide_on_form()])
            .field_card(FieldCard::new("").fields([Field::text("a").width(Width::Third)]));
        assert_eq!(
            resource.unfilled_rows(),
            [vec!["nick"], vec!["a"], vec!["job"]]
        );
    }
}
