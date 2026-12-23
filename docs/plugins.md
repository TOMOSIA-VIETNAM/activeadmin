# Plugins

A plugin is an ordinary Rust dependency. Implement `Plugin` in its crate and
install it explicitly on the host's `ActiveAdmin` before mounting.

The [badge example crate](../examples/badge-plugin) adds a text field renderer,
a compact list view, a documentation link, and CSS. In the host app:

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

The example belongs to this project's Cargo workspace. Run
`cargo check -p activeadmin-badge-plugin` to compile it. Use a path or Git
dependency to install it in a different app.

## Register an extension

- Give each plugin a unique `name()`. Start with a lowercase ASCII letter,
  followed by lowercase letters, digits, hyphens, or underscores. The host
  calls `register(&self, active_admin)` in the order it installs plugins.
- Use `register_field(key, javascript)` to install a component and
  `Field::registered_component(key)` in your field builder. The JavaScript is
  an object expression with `show`, `edit`, or both, using the
  [custom field API](customization.md#your-own-components). The builder's
  existing field kind still decides how values are stored, validated and exported.
- Use `register_view_type(key, label, javascript)` with the existing
  [custom list view API](lists.md#custom-view-types). The JavaScript
  is an object expression with `render`. A resource must opt in to the key.
- Use `extend_menu(Menu::new()…)` to append entries to the host menu.
  The same visibility and declaration checks apply to these entries.
- Use `extend_style(css)` to contribute CSS before the host's stylesheet.
  Use `script(javascript)` for existing script registrations, such as pages,
  cards, and slots. The panel serves these files from its configured path.

Prefer a crate-specific prefix for renderer keys and CSS classes. Duplicate
plugin names or registrations, empty renderers, missing registered field
components, invalid menu declarations and malformed CSS fail at mount. Renderer
code runs in the browser.

Translate a menu link or view with the host's [language files](languages.md).
For example, in `config/locales/vi.yml`:

```yaml
menu:
  ActiveAdmin guide: Hướng dẫn ActiveAdmin
view_types:
  example-compact: Danh sách thu gọn
```
