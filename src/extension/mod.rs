//! Extension points for plugins and for app-level customization.
//!
//! Plugins are crates compiled together with the host app, so they get checked
//! types and no ABI worries. They depend on the kernel only, never on an
//! adapter. The extension points planned here: extra resources, fields, actions
//! and filters; extra pages and routes; lifecycle hooks (before and after
//! create, update, delete); menu entries and dashboard widgets; and replacement
//! of a field renderer or theme. The auth and data ports are plugged in the
//! same way.
//!
//! Will absorb `plugin.rs`, which already holds the first version of this API.
