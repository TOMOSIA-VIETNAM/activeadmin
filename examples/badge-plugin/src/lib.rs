//! A reusable ActiveAdmin component for text badges.

use activeadmin::{ActiveAdmin, Field, Menu, MenuTarget, Plugin};

const COMPONENT: &str = "example-text-badge";

/// A text field with a badge renderer, using ActiveAdmin's text validation.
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

    fn register(&self, active_admin: ActiveAdmin) -> ActiveAdmin {
        active_admin
            .register_field(COMPONENT, include_str!("badge.js"))
            .register_view_type("example-compact", "Compact list", include_str!("list.js"))
            .extend_style(include_str!("badge.css"))
            .extend_menu(Menu::new().link(
                "ActiveAdmin guide",
                "https://github.com/TOMOSIA-VIETNAM/activeadmin",
                MenuTarget::External,
            ))
    }
}
