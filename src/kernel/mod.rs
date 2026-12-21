//! The kernel: what an admin panel *is*, independent of how it is hosted.
//!
//! Resources, fields, actions, filters, menus, dashboards and cards, plus the
//! rules for permissions, validation, history and i18n. Everything here works
//! on plain values and on the traits in [`ports`]; nothing here may name a web
//! framework, an ORM or a host application.
//!
//! # Dependency rule
//!
//! `kernel` must not `use` `axum`, `loco_rs`, `sea_orm`, nor anything under
//! `adapters`. Adapters depend on the kernel, never the other way round. This
//! is what lets the kernel become its own crate later without a rewrite.
//!
//! # What will move here (from today's layout)
//!
//! - `resource/` (fields, lists, relations, access, custom actions)
//! - `card`, `dashboard`, `menu`, `page`, `layout`, `breadcrumb`, `hotkeys`
//! - `i18n`, `display`, `icon`, `appearance`, `slot`, `callout`
//! - the parts of `write/` that decide *what* is saved (validation, hooks,
//!   history, versions), as opposed to *how* a row is stored
//! - `history`, `edit_locks`, `versions`, `views`, `tenant`
//!
//! Work is done in small steps; until a piece moves, it stays where it is.

pub(crate) mod context;
pub(crate) mod error;
pub(crate) mod ports;
