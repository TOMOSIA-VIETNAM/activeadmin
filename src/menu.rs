//! The sidebar, when the app wants an order of its own.
//!
//! Without [`Station::menu`](crate::Station::menu) the panel still lists every
//! resource, page and dashboard under the group it was given.

use std::{collections::HashSet, future::Future, pin::Pin, sync::Arc};

use loco_rs::app::AppContext;

type Rule =
    Arc<dyn Fn(AppContext, String) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

/// Where a menu link opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    /// A path on this site, starting with `/`.
    Here,
    /// An `http` or `https` address, opened in a new tab.
    External,
}

/// One heading in the sidebar, and what sits under it.
pub struct Section {
    pub(crate) label: String,
    pub(crate) collapsed: bool,
    pub(crate) items: Vec<Item>,
    pub(crate) rule: Option<Rule>,
}

pub(crate) enum Item {
    Resource { name: String, rule: Option<Rule> },
    Page { name: String, rule: Option<Rule> },
    Dashboard { name: String, rule: Option<Rule> },
    Link(Link),
}

pub(crate) struct Link {
    pub(crate) label: String,
    pub(crate) href: String,
    pub(crate) external: bool,
    pub(crate) rule: Option<Rule>,
}

enum Entry {
    Section(Section),
    Link(Link),
}

/// The sidebar, in the order it should be drawn.
pub struct Menu {
    entries: Vec<Entry>,
    pub(crate) misplaced_visible: bool,
}

fn rule_of<F, Fut>(rule: F) -> Rule
where
    F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = bool> + Send + 'static,
{
    Arc::new(move |ctx, pid| Box::pin(rule(ctx, pid)))
}

impl Menu {
    /// An empty menu. Add a [`section`](Self::section) or a [`link`](Self::link).
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            misplaced_visible: false,
        }
    }

    /// A heading, built by the closure. It starts open; [`Section::collapsed`]
    /// starts it folded. The browser remembers what the user does next.
    #[must_use]
    pub fn section<F>(mut self, label: &str, build: F) -> Self
    where
        F: FnOnce(Section) -> Section,
    {
        self.entries
            .push(Entry::Section(build(Section::new(label))));
        self
    }

    /// A link that is not under a heading.
    #[must_use]
    pub fn link(mut self, label: &str, href: &str, target: MenuTarget) -> Self {
        self.entries
            .push(Entry::Link(Link::new(label, href, target)));
        self
    }

    /// Who may see the preceding section or top-level link. Anyone else finds
    /// it gone. A section also disappears when every item in it is hidden.
    #[must_use]
    pub fn visible<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        match self.entries.last_mut() {
            Some(Entry::Section(section)) => section.rule = Some(rule_of(rule)),
            Some(Entry::Link(link)) => link.rule = Some(rule_of(rule)),
            None => self.misplaced_visible = true,
        }
        self
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = MenuEntry<'_>> {
        self.entries.iter().map(MenuEntry::from)
    }

    pub(crate) fn check(
        &self,
        resources: &HashSet<&str>,
        pages: &HashSet<&str>,
        dashboards: &HashSet<&str>,
    ) -> Result<(), String> {
        if self.misplaced_visible {
            return Err("visible must follow a menu section or link".into());
        }
        if self.entries.is_empty() {
            return Err("menu has nothing in it".into());
        }
        let mut headings = HashSet::new();
        let mut seen = HashSet::<(String, String)>::new();
        for entry in &self.entries {
            match entry {
                Entry::Link(link) => link.check()?,
                Entry::Section(section) => {
                    if section.label.trim().is_empty() || !headings.insert(section.label.as_str()) {
                        return Err(if section.label.trim().is_empty() {
                            "menu section needs a label".into()
                        } else {
                            format!("menu section `{}` is added twice", section.label)
                        });
                    }
                    if section.items.is_empty() {
                        return Err(format!(
                            "menu section `{}` has nothing in it",
                            section.label
                        ));
                    }
                    for item in &section.items {
                        item.check(resources, pages, dashboards, &mut seen)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// What [`Menu::entries`] yields, for the panel to draw and to check.
pub(crate) enum MenuEntry<'a> {
    Section(&'a Section),
    Link(&'a Link),
}

impl<'a> MenuEntry<'a> {
    fn from(entry: &'a Entry) -> Self {
        match entry {
            Entry::Section(section) => Self::Section(section),
            Entry::Link(link) => Self::Link(link),
        }
    }
}

impl Section {
    fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            collapsed: false,
            items: Vec::new(),
            rule: None,
        }
    }

    /// The resource's list. Someone who may not read it does not see the item.
    #[must_use]
    pub fn resource(self, name: &str) -> Self {
        self.item(Item::Resource {
            name: name.to_string(),
            rule: None,
        })
    }

    /// A [page](crate::Page) of the app's own.
    #[must_use]
    pub fn page(self, key: &str) -> Self {
        self.item(Item::Page {
            name: key.to_string(),
            rule: None,
        })
    }

    /// A [named dashboard](crate::Dashboard).
    #[must_use]
    pub fn dashboard(self, key: &str) -> Self {
        self.item(Item::Dashboard {
            name: key.to_string(),
            rule: None,
        })
    }

    /// A link under this heading.
    #[must_use]
    pub fn link(mut self, label: &str, href: &str, target: MenuTarget) -> Self {
        self.items.push(Item::Link(Link::new(label, href, target)));
        self
    }

    /// Start this heading folded. The page being looked at still opens it.
    #[must_use]
    pub fn collapsed(mut self) -> Self {
        self.collapsed = true;
        self
    }

    /// Who may see the preceding item. Called before any item, it applies to
    /// the whole heading.
    #[must_use]
    pub fn visible<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let rule = Some(rule_of(rule));
        match self.items.last_mut() {
            Some(
                Item::Resource { rule: slot, .. }
                | Item::Page { rule: slot, .. }
                | Item::Dashboard { rule: slot, .. },
            ) => {
                *slot = rule;
            }
            Some(Item::Link(link)) => link.rule = rule,
            None => self.rule = rule,
        }
        self
    }

    fn item(mut self, item: Item) -> Self {
        self.items.push(item);
        self
    }

    pub(crate) async fn shown(&self, ctx: &AppContext, pid: &str) -> bool {
        allows(&self.rule, ctx, pid).await
    }
}

impl Item {
    pub(crate) fn link(&self) -> Option<&Link> {
        match self {
            Self::Link(link) => Some(link),
            _ => None,
        }
    }

    pub(crate) fn resource(&self) -> Option<&str> {
        match self {
            Self::Resource { name, .. } => Some(name),
            _ => None,
        }
    }

    pub(crate) fn page(&self) -> Option<&str> {
        match self {
            Self::Page { name, .. } => Some(name),
            _ => None,
        }
    }

    pub(crate) fn dashboard(&self) -> Option<&str> {
        match self {
            Self::Dashboard { name, .. } => Some(name),
            _ => None,
        }
    }

    pub(crate) async fn shown(&self, ctx: &AppContext, pid: &str) -> bool {
        let rule = match self {
            Self::Resource { rule, .. }
            | Self::Page { rule, .. }
            | Self::Dashboard { rule, .. } => rule,
            Self::Link(link) => &link.rule,
        };
        allows(rule, ctx, pid).await
    }

    fn check(
        &self,
        resources: &HashSet<&str>,
        pages: &HashSet<&str>,
        dashboards: &HashSet<&str>,
        seen: &mut HashSet<(String, String)>,
    ) -> Result<(), String> {
        let (kind, name, known) = match self {
            Self::Resource { name, .. } => ("resource", name.as_str(), resources),
            Self::Page { name, .. } => ("page", name.as_str(), pages),
            Self::Dashboard { name, .. } => ("dashboard", name.as_str(), dashboards),
            Self::Link(link) => return link.check(),
        };
        if !known.contains(name) {
            return Err(format!("menu lists {kind} `{name}`, which is not declared"));
        }
        if !seen.insert((kind.to_string(), name.to_string())) {
            return Err(format!("menu lists {kind} `{name}` twice"));
        }
        Ok(())
    }
}

impl Link {
    fn new(label: &str, href: &str, target: MenuTarget) -> Self {
        Self {
            label: label.to_string(),
            href: href.to_string(),
            external: target == MenuTarget::External,
            rule: None,
        }
    }

    pub(crate) async fn shown(&self, ctx: &AppContext, pid: &str) -> bool {
        allows(&self.rule, ctx, pid).await
    }

    fn check(&self) -> Result<(), String> {
        if self.label.trim().is_empty() {
            return Err("menu link needs a label".into());
        }
        let spaced = self.href.chars().any(char::is_whitespace);
        let ok = if self.external {
            self.href.starts_with("https://") || self.href.starts_with("http://")
        } else {
            self.href.starts_with('/') && !self.href.starts_with("//")
        };
        if spaced || !ok {
            return Err(format!(
                "menu link `{}` {}",
                self.label,
                if self.external {
                    "needs an http or https address"
                } else {
                    "needs a path starting with /"
                }
            ));
        }
        Ok(())
    }
}

async fn allows(rule: &Option<Rule>, ctx: &AppContext, pid: &str) -> bool {
    match rule {
        Some(rule) => rule(ctx.clone(), pid.to_string()).await,
        None => true,
    }
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}
