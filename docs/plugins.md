# Plugins

Share field renderers, list views, menu entries, styles and API routes between
apps. A plugin is an ordinary Rust crate: implement `Plugin` in it, and install it
on the host's `ActiveAdmin` before mounting.

```rust
use activeadmin::{ActiveAdmin, Resource};
use activeadmin_badge_plugin::{badge, BadgePlugin};

ActiveAdmin::new("Shop")
    .plugin(BadgePlugin)
    .resource(
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .title("name")
            .field(badge("name"))
            .view_type("example-compact"),
    )
```

This uses the [badge example crate](../examples/badge-plugin), which adds a text
field renderer, a compact list view, a page with an API route, translations, a
documentation link and CSS. It is part of this project's Cargo workspace: compile it
with `cargo check -p activeadmin-badge-plugin`. To use it in another app, add a path
or Git dependency.

## Register an extension

Give each plugin a unique `name()`: a lowercase ASCII letter, then lowercase letters,
digits, hyphens or underscores. The host calls `register(&self, active_admin)` in the
order it installs plugins. There you can use:

| To add | Call |
|---|---|
| A field component | `register_field(key, javascript)`, then `Field::registered_component(key)` in your builder. The JavaScript is an object with `show`, `edit` or both, using the [custom field API](customization.md#your-own-components). The field's kind still decides how values are stored, validated and exported. |
| A list view | `register_view_type(key, label, javascript)`, using the [custom view API](views.md#custom-view-types): an object with `render`. A resource must opt in to the key. |
| Menu entries | `extend_menu(Menu::new()…)`, with the same visibility and declaration checks. |
| CSS | `extend_style(css)`, loaded before the host's stylesheet. |
| Pages, cards, slots | `script(javascript)`. The panel serves these from its configured path. |
| Words | `translations("vi", include_str!("../locales/vi.yml"))`. The app's `translations` and [language files](languages.md) win over them. |
| Changes to the app's resources | `map_resource("products", \|products\| …)` ([more](parts.md#changing-a-resource-declared-elsewhere)). Also export functions the app can attach with [`with`](parts.md). |
| API routes | `routes(key, router)`, below. |

## API routes

```rust
use activeadmin::Context;
use axum::{routing::get, Extension, Json, Router};

async fn totals(Extension(ctx): Extension<Context>) -> Json<Value> {
    let pid = &ctx.request().unwrap().user_pid;
    Json(json!({ "text": ctx.t("reports.ready"), "for": pid }))
}

active_admin.routes("reports", Router::new().route("/totals", get(totals)))
```

This answers at `/admin/api/x/reports/totals`, or
`/admin/api/tenants/{tenant}/x/reports/totals` in a panel with tenants. A script
calls it with the user's session:

```js
activeadmin.request('reports/totals').then(({ text }) => { … });
activeadmin.request('reports/run', { method: 'POST', body: { year: 2026 } });
```

Only users let into the panel reach these routes. **What each of them may do is
up to the handler**: the permissions of a resource aren't checked for queries you
write yourself.

## Names

Prefix renderer keys and CSS classes with your crate's name. `mount` fails on
duplicate plugin names or registrations, empty renderers, missing field components,
invalid menus and malformed CSS. Renderer code runs in the browser.

The host can translate a plugin's menu link or view in its
[language files](languages.md), for example in `config/locales/vi.yml`:

```yaml
menu:
  ActiveAdmin guide: Hướng dẫn ActiveAdmin
view_types:
  example-compact: Danh sách thu gọn
```
