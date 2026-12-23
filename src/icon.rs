//! Icons that the panel ships with.

use crate::icon;
use crate::kernel::error::{Error, Result};
use crate::menu::{Face, Item, MenuEntry, Section};
use crate::ActiveAdmin;

const PREFIX: &str = "heroicon:";
const HEROICONS: &str = include_str!("../frontend/public/static/icons/heroicons.svg");

/// A built-in SVG for a builder's `.icon()` option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon(String);

impl Icon {
    /// A Heroicons 24px Outline icon, such as `"cube"`. The panel checks
    /// the name when it mounts.
    #[must_use]
    pub fn heroicon(name: &str) -> Self {
        Self(format!("{PREFIX}{name}"))
    }
}

impl From<Icon> for String {
    fn from(icon: Icon) -> Self {
        icon.0
    }
}

pub(crate) fn is_blank_or_control(icon: &str) -> bool {
    icon.trim().is_empty() || icon.chars().any(char::is_control)
}

/// Bare icon names, emoji, and app-served paths keep their existing behavior.
pub(crate) fn unknown(icon: &str) -> Option<&str> {
    let name = icon.strip_prefix(PREFIX)?;
    let known = !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && HEROICONS.contains(&format!("<symbol id=\"{name}\""));
    (!known).then_some(name)
}

impl ActiveAdmin {
    pub(crate) fn check_icons(&self) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let error = |where_found: &str, name: &str| {
            let message = messages.t("icons.unknown_heroicon", &[("name", &format!("{name:?}"))]);
            Error::Message(format!("admin {where_found}: {message}"))
        };
        for resource in &self.resources {
            let mut icons = resource
                .icon
                .as_deref()
                .into_iter()
                .chain(
                    resource
                        .actions
                        .iter()
                        .filter_map(|action| action.icon.as_deref()),
                )
                .chain(
                    resource
                        .filters
                        .iter()
                        .filter_map(|filter| filter.icon.as_deref()),
                )
                .chain(resource.discreet.iter().filter_map(|item| match item {
                    crate::Discreet::Link(link) => link.icon.as_deref(),
                    _ => None,
                }));
            if let Some(name) = icons.find_map(icon::unknown) {
                return Err(error(&format!("resource `{}`", resource.name), name));
            }
        }
        for page in &self.pages {
            if let Some(name) = page.icon.as_deref().and_then(icon::unknown) {
                return Err(error(&format!("page `{}`", page.key), name));
            }
        }
        for dashboard in &self.dashboards {
            if let Some(name) = dashboard.icon.as_deref().and_then(icon::unknown) {
                return Err(error(&format!("dashboard `{}`", dashboard.key), name));
            }
        }
        if let Some(name) = self
            .menu
            .as_ref()
            .or(self.menu_extension.as_ref())
            .into_iter()
            .flat_map(|menu| menu.entries())
            .find_map(|entry| match entry {
                MenuEntry::Section(section) => unknown_section_icon(section),
                MenuEntry::Link(link) => unknown_face_icon(&link.face),
            })
        {
            return Err(error("menu", name));
        }
        for (kind, menu) in [
            ("profile menu", &self.profile_menu),
            ("header menu", &self.header_menu),
        ] {
            if let Some(name) = menu
                .iter()
                .flat_map(|menu| menu.links())
                .find_map(|link| unknown_face_icon(&link.face))
            {
                return Err(error(kind, name));
            }
        }
        Ok(())
    }
}

fn unknown_section_icon(section: &Section) -> Option<&str> {
    section
        .icon
        .as_deref()
        .and_then(icon::unknown)
        .or_else(|| section.items.iter().find_map(unknown_item_icon))
}

fn unknown_item_icon(item: &Item) -> Option<&str> {
    match item {
        Item::Group(section) => unknown_section_icon(section),
        _ => item.face().and_then(unknown_face_icon),
    }
}

fn unknown_face_icon(face: &Face) -> Option<&str> {
    face.icon
        .as_deref()
        .and_then(icon::unknown)
        .or_else(|| face.children.iter().find_map(unknown_item_icon))
}
