//! A reusable Stationmaster component for text badges.

use stationmaster::{Field, Menu, MenuTarget, Plugin, Station};

const COMPONENT: &str = "example-text-badge";

/// A text field with a badge renderer, using Stationmaster's text validation.
pub fn badge(key: &str) -> Field {
    Field::text(key).registered_component(COMPONENT)
}

/// Installs the badge and a compact list view. The host opts into the
/// field and the view separately on its resources.
pub struct BadgePlugin;

impl Plugin for BadgePlugin {
    fn name(&self) -> &str {
        "example-badge"
    }

    fn register(&self, station: Station) -> Station {
        station
            .register_field(COMPONENT, include_str!("badge.js"))
            .register_view_type("example-compact", "Compact list", include_str!("list.js"))
            .extend_style(include_str!("badge.css"))
            .extend_menu(Menu::new().link(
                "Stationmaster guide",
                "https://github.com/tungnt1203/stationmaster",
                MenuTarget::External,
            ))
    }
}
