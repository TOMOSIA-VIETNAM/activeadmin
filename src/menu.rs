//! The sidebar, when the app wants an order of its own.
//!
//! Without [`ActiveAdmin::menu`](crate::ActiveAdmin::menu) the panel still lists every
//! resource, page and dashboard under the group it was given. A declared menu
//! can also nest a group, tint an icon, offer a shortcut, run a standalone
//! action, draw a slot, and add links to the profile menu and the top of the
//! page.

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::Arc,
};

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::Context;

type Rule =
    Arc<dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

/// Tones an icon can take. The same names a choice uses.
const TONES: [&str; 5] = ["neutral", "info", "success", "warning", "danger"];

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
    pub(crate) icon: Option<String>,
    /// A group inside a section. Groups do not nest.
    pub(crate) nested: bool,
    pub(crate) items: Vec<Item>,
    pub(crate) rule: Option<Rule>,
    decor_error: Option<&'static str>,
}

pub(crate) struct Face {
    pub(crate) icon: Option<String>,
    pub(crate) color: Option<String>,
    pub(crate) hotkey: Option<String>,
    pub(crate) children: Vec<Item>,
}

pub(crate) enum Item {
    Resource {
        name: String,
        rule: Option<Rule>,
        face: Face,
    },
    Page {
        name: String,
        rule: Option<Rule>,
        face: Face,
    },
    Dashboard {
        name: String,
        rule: Option<Rule>,
        face: Face,
    },
    Link(Link),
    Action {
        resource: String,
        key: String,
        rule: Option<Rule>,
        face: Face,
    },
    Slot {
        key: String,
        rule: Option<Rule>,
    },
    Group(Box<Section>),
}

pub(crate) struct Link {
    pub(crate) label: String,
    pub(crate) href: String,
    pub(crate) external: bool,
    pub(crate) rule: Option<Rule>,
    pub(crate) face: Face,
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

/// Links for the profile menu or the top of the page. Only links belong here.
pub struct MenuBar {
    links: Vec<Link>,
    misplaced_visible: bool,
    decor_error: Option<&'static str>,
}

fn rule_of<F, Fut>(rule: F) -> Rule
where
    F: Fn(Context, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = bool> + Send + 'static,
{
    Arc::new(move |ctx, pid| Box::pin(rule(ctx, pid)))
}

fn face() -> Face {
    Face {
        icon: None,
        color: None,
        hotkey: None,
        children: Vec::new(),
    }
}

/// What a menu may name, shared by every check so the signatures stay short.
struct Known<'a> {
    resources: &'a HashSet<&'a str>,
    pages: &'a HashSet<&'a str>,
    dashboards: &'a HashSet<&'a str>,
    actions: &'a HashMap<&'a str, HashSet<&'a str>>,
    seen: &'a mut HashSet<(String, String)>,
    hotkeys: &'a mut HashSet<String>,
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

    /// A heading, built by the closure. It starts open; `collapsed` on the
    /// section starts it folded. The browser remembers what the user does next.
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
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        match self.entries.last_mut() {
            Some(Entry::Section(section)) => section.rule = Some(rule_of(rule)),
            Some(Entry::Link(link)) => link.rule = Some(rule_of(rule)),
            None => self.misplaced_visible = true,
        }
        self
    }

    pub(crate) fn append(&mut self, other: Self) {
        self.misplaced_visible |= other.misplaced_visible;
        self.entries.extend(other.entries);
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = MenuEntry<'_>> {
        self.entries.iter().map(MenuEntry::from)
    }

    pub(crate) fn check(
        &self,
        resources: &HashSet<&str>,
        pages: &HashSet<&str>,
        dashboards: &HashSet<&str>,
        actions: &HashMap<&str, HashSet<&str>>,
        hotkeys: &mut HashSet<String>,
    ) -> Result<(), String> {
        if self.misplaced_visible {
            return Err("visible must follow a menu section or link".into());
        }
        if self.entries.is_empty() {
            return Err("menu has nothing in it".into());
        }
        let mut headings = HashSet::new();
        let mut seen = HashSet::<(String, String)>::new();
        let mut known = Known {
            resources,
            pages,
            dashboards,
            actions,
            seen: &mut seen,
            hotkeys,
        };
        for entry in &self.entries {
            match entry {
                Entry::Link(link) => link.check(&mut known, false)?,
                Entry::Section(section) => section.check(&mut known, &mut headings)?,
            }
        }
        Ok(())
    }
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBar {
    /// An empty bar. Add a [`link`](Self::link).
    #[must_use]
    pub fn new() -> Self {
        Self {
            links: Vec::new(),
            misplaced_visible: false,
            decor_error: None,
        }
    }

    /// A link in this bar.
    #[must_use]
    pub fn link(mut self, label: &str, href: &str, target: MenuTarget) -> Self {
        self.links.push(Link::new(label, href, target));
        self
    }

    /// Who may see the preceding link.
    #[must_use]
    pub fn visible<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        match self.links.last_mut() {
            Some(link) => link.rule = Some(rule_of(rule)),
            None => self.misplaced_visible = true,
        }
        self
    }

    /// A picture before the preceding link's words.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        match self.links.last_mut() {
            Some(link) => link.face.icon = Some(icon.into()),
            None => self.decor_error = Some("icon must follow a menu link"),
        }
        self
    }

    /// The tone of the preceding link's icon: `neutral`, `info`, `success`,
    /// `warning` or `danger`.
    #[must_use]
    pub fn color(mut self, tone: &str) -> Self {
        match self.links.last_mut() {
            Some(link) => link.face.color = Some(tone.to_string()),
            None => self.decor_error = Some("color must follow a menu item"),
        }
        self
    }

    /// A shortcut for the preceding link, such as `"g p"`: press g, then p.
    /// One to three letters or digits, separated by spaces.
    #[must_use]
    pub fn hotkey(mut self, hotkey: &str) -> Self {
        match self.links.last_mut() {
            Some(link) => link.face.hotkey = Some(hotkey.to_string()),
            None => self.decor_error = Some("hotkey must follow a menu item"),
        }
        self
    }

    pub(crate) fn links(&self) -> &[Link] {
        &self.links
    }

    pub(crate) fn check(&self, kind: &str, hotkeys: &mut HashSet<String>) -> Result<(), String> {
        if self.misplaced_visible {
            return Err("visible must follow a menu link".into());
        }
        if let Some(error) = self.decor_error {
            return Err(error.into());
        }
        if self.links.is_empty() {
            return Err(format!("{kind} menu has nothing in it"));
        }
        let resources = HashSet::new();
        let pages = HashSet::new();
        let dashboards = HashSet::new();
        let actions = HashMap::new();
        let mut seen = HashSet::new();
        let mut known = Known {
            resources: &resources,
            pages: &pages,
            dashboards: &dashboards,
            actions: &actions,
            seen: &mut seen,
            hotkeys,
        };
        for link in &self.links {
            link.check(&mut known, false)?;
        }
        Ok(())
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        Self::new()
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
            icon: None,
            nested: false,
            items: Vec::new(),
            rule: None,
            decor_error: None,
        }
    }

    /// The resource's list. Someone who may not read it does not see the item.
    #[must_use]
    pub fn resource(self, name: &str) -> Self {
        self.item(Item::Resource {
            name: name.to_string(),
            rule: None,
            face: face(),
        })
    }

    /// A [page](crate::Page) of the app's own.
    #[must_use]
    pub fn page(self, key: &str) -> Self {
        self.item(Item::Page {
            name: key.to_string(),
            rule: None,
            face: face(),
        })
    }

    /// A [named dashboard](crate::Dashboard).
    #[must_use]
    pub fn dashboard(self, key: &str) -> Self {
        self.item(Item::Dashboard {
            name: key.to_string(),
            rule: None,
            face: face(),
        })
    }

    /// A link under this heading.
    #[must_use]
    pub fn link(self, label: &str, href: &str, target: MenuTarget) -> Self {
        self.item(Item::Link(Link::new(label, href, target)))
    }

    /// A collapsible group of items under this heading. A group does not
    /// contain another group.
    #[must_use]
    pub fn group<F>(self, label: &str, build: F) -> Self
    where
        F: FnOnce(Section) -> Section,
    {
        let mut inner = build(Section::new(label));
        inner.nested = true;
        self.item(Item::Group(Box::new(inner)))
    }

    /// A standalone [action](crate::CustomAction) of a resource. It opens the
    /// same dialog the list does, and someone who may not run it does not see it.
    #[must_use]
    pub fn action(self, resource: &str, key: &str) -> Self {
        self.item(Item::Action {
            resource: resource.to_string(),
            key: key.to_string(),
            rule: None,
            face: face(),
        })
    }

    /// A place the app's script draws, under [`window.activeadmin.slots`](crate::Resource::slot).
    /// The key is the name the script registered.
    #[must_use]
    pub fn slot(self, key: &str) -> Self {
        self.item(Item::Slot {
            key: key.to_string(),
            rule: None,
        })
    }

    /// Start this heading folded. The page being looked at still opens it.
    #[must_use]
    pub fn collapsed(mut self) -> Self {
        self.collapsed = true;
        self
    }

    /// A picture before the preceding item, or before this heading when
    /// nothing has been added yet. A name the panel draws, an address the app
    /// serves, or an emoji.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        let written = icon.into();
        if self.items.last().is_some_and(|item| item.group().is_some()) {
            self.refuse("a menu group cannot have an icon");
        } else if self.items.last().is_some_and(|item| item.slot().is_some()) {
            self.refuse("a menu slot cannot have an icon");
        } else if let Some(face) = self.items.last_mut().and_then(Item::face_mut) {
            face.icon = Some(written);
        } else {
            self.icon = Some(written);
        }
        self
    }

    /// The tone of the preceding item's icon: `neutral`, `info`, `success`,
    /// `warning` or `danger`. The words stay the usual color.
    #[must_use]
    pub fn color(mut self, tone: &str) -> Self {
        self.paint(tone);
        self
    }

    /// A shortcut for the preceding item, such as `"g p"`: press g, then p,
    /// from anywhere that is not a text field. One to three letters or digits,
    /// separated by spaces. The same shortcut cannot be used twice.
    #[must_use]
    pub fn hotkey(mut self, hotkey: &str) -> Self {
        match self.items.last_mut().and_then(Item::face_mut) {
            Some(face) => face.hotkey = Some(hotkey.to_string()),
            None => self.refuse("hotkey must follow a menu item"),
        }
        self
    }

    /// Items nested under the preceding link, resource, page or dashboard.
    /// The parent stays a link to its own page. One level only.
    #[must_use]
    pub fn with<F>(mut self, build: F) -> Self
    where
        F: FnOnce(Section) -> Section,
    {
        let built = build(Section::new(""));
        if let Some(error) = built.as_children_error() {
            self.refuse(error);
            return self;
        }
        match self.items.last_mut().and_then(Item::nest_mut) {
            Some(children) => *children = built.items,
            None => self.refuse("with must follow a menu link, resource, page or dashboard"),
        }
        self
    }

    /// Who may see the preceding item. Called before any item, it applies to
    /// the whole heading.
    #[must_use]
    pub fn visible<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let rule = Some(rule_of(rule));
        match self.items.last_mut() {
            Some(
                Item::Resource { rule: slot, .. }
                | Item::Page { rule: slot, .. }
                | Item::Dashboard { rule: slot, .. }
                | Item::Action { rule: slot, .. }
                | Item::Slot { rule: slot, .. },
            ) => *slot = rule,
            Some(Item::Link(link)) => link.rule = rule,
            Some(Item::Group(group)) => group.rule = rule,
            None => self.rule = rule,
        }
        self
    }

    fn item(mut self, item: Item) -> Self {
        self.items.push(item);
        self
    }

    fn paint(&mut self, tone: &str) {
        match self.items.last_mut().and_then(Item::face_mut) {
            Some(face) => face.color = Some(tone.to_string()),
            None => self.refuse("color must follow a menu item"),
        }
    }

    fn refuse(&mut self, message: &'static str) {
        if self.decor_error.is_none() {
            self.decor_error = Some(message);
        }
    }

    fn as_children_error(&self) -> Option<&'static str> {
        if self.decor_error.is_some() {
            return self.decor_error;
        }
        if self.icon.is_some() || self.collapsed {
            return Some("with lists items, not a heading");
        }
        if self.rule.is_some() {
            return Some("visible must follow a menu item");
        }
        None
    }

    pub(crate) async fn shown(&self, ctx: &Context, pid: &str) -> bool {
        allows(&self.rule, ctx, pid).await
    }

    fn check(&self, known: &mut Known<'_>, headings: &mut HashSet<String>) -> Result<(), String> {
        if let Some(error) = self.decor_error {
            return Err(error.into());
        }
        let kind = if self.nested { "group" } else { "section" };
        if self.label.trim().is_empty() || !headings.insert(self.label.clone()) {
            return Err(if self.label.trim().is_empty() {
                format!("menu {kind} needs a label")
            } else {
                format!("menu {kind} `{}` is added twice", self.label)
            });
        }
        if self.nested && self.icon.is_some() {
            return Err(format!("menu group `{}` cannot have an icon", self.label));
        }
        if let Some(icon) = &self.icon {
            check_icon(icon)?;
        }
        if self.items.is_empty() {
            return Err(format!("menu {kind} `{}` has nothing in it", self.label));
        }
        let mut groups = HashSet::new();
        for item in &self.items {
            if let Item::Group(group) = item {
                if self.nested {
                    return Err(format!(
                        "menu group `{}` cannot sit inside a group",
                        group.label
                    ));
                }
                if !groups.insert(group.label.clone()) {
                    return Err(format!("menu group `{}` is added twice", group.label));
                }
            }
            item.check(known, false)?;
        }
        Ok(())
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

    pub(crate) fn action(&self) -> Option<(&str, &str)> {
        match self {
            Self::Action { resource, key, .. } => Some((resource, key)),
            _ => None,
        }
    }

    pub(crate) fn slot(&self) -> Option<&str> {
        match self {
            Self::Slot { key, .. } => Some(key),
            _ => None,
        }
    }

    pub(crate) fn group(&self) -> Option<&Section> {
        match self {
            Self::Group(group) => Some(group),
            _ => None,
        }
    }

    pub(crate) fn face(&self) -> Option<&Face> {
        match self {
            Self::Resource { face, .. }
            | Self::Page { face, .. }
            | Self::Dashboard { face, .. }
            | Self::Action { face, .. } => Some(face),
            Self::Link(link) => Some(&link.face),
            Self::Slot { .. } | Self::Group(_) => None,
        }
    }

    fn face_mut(&mut self) -> Option<&mut Face> {
        match self {
            Self::Resource { face, .. }
            | Self::Page { face, .. }
            | Self::Dashboard { face, .. }
            | Self::Action { face, .. } => Some(face),
            Self::Link(link) => Some(&mut link.face),
            Self::Slot { .. } | Self::Group(_) => None,
        }
    }

    fn nest_mut(&mut self) -> Option<&mut Vec<Item>> {
        match self {
            Self::Resource { face, .. }
            | Self::Page { face, .. }
            | Self::Dashboard { face, .. } => Some(&mut face.children),
            Self::Link(link) => Some(&mut link.face.children),
            Self::Action { .. } | Self::Slot { .. } | Self::Group(_) => None,
        }
    }

    pub(crate) async fn shown(&self, ctx: &Context, pid: &str) -> bool {
        let rule = match self {
            Self::Resource { rule, .. }
            | Self::Page { rule, .. }
            | Self::Dashboard { rule, .. }
            | Self::Action { rule, .. }
            | Self::Slot { rule, .. } => rule,
            Self::Link(link) => &link.rule,
            Self::Group(group) => &group.rule,
        };
        allows(rule, ctx, pid).await
    }

    fn check(&self, known: &mut Known<'_>, nested: bool) -> Result<(), String> {
        if nested
            && (self.group().is_some()
                || self.slot().is_some()
                || self.face().is_some_and(|f| !f.children.is_empty()))
        {
            return Err("a nested menu item cannot contain another".into());
        }
        if let Some(face) = self.face() {
            check_face(face, known.hotkeys)?;
        }
        match self {
            Self::Resource { name, .. } => {
                declared("resource", name, known.resources)?;
                once(known.seen, "resource", name)?;
            }
            Self::Page { name, .. } => {
                declared("page", name, known.pages)?;
                once(known.seen, "page", name)?;
            }
            Self::Dashboard { name, .. } => {
                declared("dashboard", name, known.dashboards)?;
                once(known.seen, "dashboard", name)?;
            }
            Self::Link(link) => link.check_label_and_href()?,
            Self::Action { resource, key, .. } => {
                declared("resource", resource, known.resources)?;
                if !known
                    .actions
                    .get(resource.as_str())
                    .is_some_and(|keys| keys.contains(key.as_str()))
                {
                    return Err(format!(
                        "menu lists action `{key}` on `{resource}`, which is not standalone"
                    ));
                }
                once(known.seen, "action", &format!("{resource}/{key}"))?;
            }
            Self::Slot { key, .. } => {
                if key.trim().is_empty() {
                    return Err("menu slot needs a key".into());
                }
            }
            Self::Group(group) => {
                let mut headings = HashSet::new();
                return group.check(known, &mut headings);
            }
        }
        if let Some(face) = self.face() {
            for child in &face.children {
                child.check(known, true)?;
            }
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
            face: face(),
        }
    }

    pub(crate) async fn shown(&self, ctx: &Context, pid: &str) -> bool {
        allows(&self.rule, ctx, pid).await
    }

    fn check(&self, known: &mut Known<'_>, nested: bool) -> Result<(), String> {
        if nested && !self.face.children.is_empty() {
            return Err("a nested menu item cannot contain another".into());
        }
        check_face(&self.face, known.hotkeys)?;
        self.check_label_and_href()?;
        for child in &self.face.children {
            child.check(known, true)?;
        }
        Ok(())
    }

    fn check_label_and_href(&self) -> Result<(), String> {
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

fn declared(kind: &str, name: &str, set: &HashSet<&str>) -> Result<(), String> {
    if set.contains(name) {
        Ok(())
    } else {
        Err(format!("menu lists {kind} `{name}`, which is not declared"))
    }
}

fn once(seen: &mut HashSet<(String, String)>, kind: &str, name: &str) -> Result<(), String> {
    if seen.insert((kind.to_string(), name.to_string())) {
        Ok(())
    } else {
        Err(format!("menu lists {kind} `{name}` twice"))
    }
}

fn check_face(face: &Face, hotkeys: &mut HashSet<String>) -> Result<(), String> {
    if let Some(icon) = &face.icon {
        check_icon(icon)?;
    }
    if let Some(color) = &face.color {
        if !TONES.contains(&color.as_str()) {
            return Err(format!("menu color `{color}` is not a panel tone"));
        }
    }
    if let Some(hotkey) = &face.hotkey {
        reserve_hotkey(hotkey, hotkeys)?;
    }
    Ok(())
}

fn check_icon(icon: &str) -> Result<(), String> {
    if crate::icon::is_blank_or_control(icon) {
        Err("menu icon needs a picture".into())
    } else {
        Ok(())
    }
}

pub(crate) fn reserve_hotkey(hotkey: &str, hotkeys: &mut HashSet<String>) -> Result<(), String> {
    let keys: Vec<_> = hotkey.split(' ').collect();
    let ok = (1..=3).contains(&keys.len())
        && keys.iter().all(|key| {
            key.len() == 1
                && key
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
    if !ok {
        return Err(format!(
            "menu hotkey `{hotkey}` needs one to three letters or digits, separated by spaces"
        ));
    }
    if hotkeys.contains(hotkey) {
        return Err(format!("menu hotkey `{hotkey}` is used twice"));
    }
    if let Some(other) = hotkeys.iter().find(|other| {
        other
            .strip_prefix(hotkey)
            .is_some_and(|tail| tail.starts_with(' '))
            || hotkey
                .strip_prefix(other.as_str())
                .is_some_and(|tail| tail.starts_with(' '))
    }) {
        return Err(format!(
            "menu hotkeys `{hotkey}` and `{other}` share a prefix"
        ));
    }
    hotkeys.insert(hotkey.to_owned());
    Ok(())
}

async fn allows(rule: &Option<Rule>, ctx: &Context, pid: &str) -> bool {
    match rule {
        Some(rule) => rule(ctx.clone(), pid.to_string()).await,
        None => true,
    }
}

impl ActiveAdmin {
    pub(crate) fn check_menu(&self) -> Result<()> {
        let resources = self
            .resources
            .iter()
            .map(|resource| resource.name.as_str())
            .collect();
        let pages = self.pages.iter().map(|page| page.key.as_str()).collect();
        let dashboards = self
            .dashboards
            .iter()
            .map(|board| board.key.as_str())
            .collect();
        let mut actions: HashMap<&str, HashSet<&str>> = HashMap::new();
        for resource in &self.resources {
            actions.insert(
                resource.name.as_str(),
                resource
                    .actions
                    .iter()
                    .filter(|action| {
                        action.standalone && !action.follow_up && action.association.is_none()
                    })
                    .map(|action| action.key.as_str())
                    .collect(),
            );
        }
        let mut hotkeys = HashSet::new();
        for resource in &self.resources {
            let error =
                |message| Error::Message(format!("admin resource `{}`: {message}", resource.name));
            if resource
                .color
                .as_deref()
                .is_some_and(|color| !crate::appearance::valid_hex_color(color))
            {
                return Err(error(
                    "color needs a six-digit hex value such as #16a34a".to_owned(),
                ));
            }
            if let Some(keys) = &resource.hotkey {
                if resource.singleton {
                    return Err(error("a resource hotkey needs a list".to_owned()));
                }
                crate::menu::reserve_hotkey(keys, &mut hotkeys).map_err(error)?;
            }
        }
        if let Some(menu) = self.menu.as_ref().or(self.menu_extension.as_ref()) {
            menu.check(&resources, &pages, &dashboards, &actions, &mut hotkeys)
                .map_err(|error| Error::Message(format!("activeadmin: {error}")))?;
        }
        if let Some(menu) = &self.profile_menu {
            menu.check("profile", &mut hotkeys)
                .map_err(|error| Error::Message(format!("activeadmin: {error}")))?;
        }
        if let Some(menu) = &self.header_menu {
            menu.check("header", &mut hotkeys)
                .map_err(|error| Error::Message(format!("activeadmin: {error}")))?;
        }
        self.hotkeys
            .check(&hotkeys)
            .map_err(|error| Error::Message(format!("activeadmin: {error}")))
    }
}
