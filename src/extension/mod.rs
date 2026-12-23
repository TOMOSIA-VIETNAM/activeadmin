//! Extension points for plugins and for app-level customization.
//!
//! Plugins are crates compiled together with the host app, so they get checked
//! types and no ABI worries. They depend on the core only, never on an
//! adapter.
//!
//! # What exists
//!
//! - [`part`]: the `Part` trait behind every `with`, for pieces that attach to a
//!   panel, a resource or a field.
//! - [`plugin`]: the `Plugin` trait, installed with `ActiveAdmin::plugin`, and what
//!   a plugin can add: field renderers, view renderers, styles, translations and
//!   changes to the app's resources. `ActiveAdmin::routes`, in the HTTP adapter,
//!   adds API routes.
//! - Lifecycle hooks (`before_save`, `after_save`, `before_delete`,
//!   `after_delete`, `on_link`, `on_unlink`) are set per resource, on
//!   `Resource` and its relations. A plugin sets them from `register`.
//! - Authentication is set directly on `ActiveAdmin` (`authenticate`,
//!   `signing_key`), not through a plugin.
//!
//! # Not built
//!
//! Hooks that apply to every resource at once, and replacing the theme. Each
//! needs a design and a plugin that wants it first.

pub(crate) mod part;
pub(crate) mod plugin;
