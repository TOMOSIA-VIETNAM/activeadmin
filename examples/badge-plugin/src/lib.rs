//! A reusable ActiveAdmin component for text badges.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Context, Field, Menu, MenuTarget, Page, Plugin, Resource};
use axum::{routing::get, Extension, Json, Router};
use serde_json::{json, Value};

const COMPONENT: &str = "example-text-badge";

/// A text field with a badge renderer, using ActiveAdmin's text validation.
pub fn badge(key: &str) -> Field {
    Field::text(key).registered_component(COMPONENT)
}

/// The look of a badge list, for any resource with a field to show as one:
/// `products::resource().with(badges("name"))`.
pub fn badges(key: &str) -> impl FnOnce(Resource) -> Resource + '_ {
    move |resource| resource.field(badge(key)).view_type("example-compact")
}

/// Installs the badge, a compact list view and a page about them. The host opts
/// into the field and the view separately on its resources.
pub struct BadgePlugin;

/// `GET /admin/api/x/example-badge/about`, for the page. Only users let into the
/// panel get here.
async fn about(Extension(ctx): Extension<Context>) -> Json<Value> {
    Json(json!({ "text": ctx.t("example_badge.about") }))
}

impl Plugin for BadgePlugin {
    fn name(&self) -> &str {
        "example-badge"
    }

    fn register(&self, active_admin: ActiveAdmin) -> ActiveAdmin {
        active_admin
            .register_field(COMPONENT, include_str!("badge.js"))
            .register_view_type("example-compact", "Compact list", include_str!("list.js"))
            .extend_style(include_str!("badge.css"))
            .translations("en", include_str!("../locales/en.yml"))
            .translations("vi", include_str!("../locales/vi.yml"))
            .routes("example-badge", Router::new().route("/about", get(about)))
            .page(Page::new("example-badge", "About badges"))
            .script(include_str!("about.js"))
            .extend_menu(Menu::new().link(
                "ActiveAdmin guide",
                "https://github.com/TOMOSIA-VIETNAM/activeadmin",
                MenuTarget::External,
            ))
    }
}
