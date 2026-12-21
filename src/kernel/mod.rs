//! The kernel: what an admin panel *is*, independent of the web framework and
//! the host app it runs in.
//!
//! Resources, fields, actions, filters, menus, dashboards and cards, plus the
//! rules for permissions, validation, history and i18n. Everything here works
//! on plain values, on SeaORM and on the traits in [`ports`]; nothing here may
//! name a web framework or a host application.
//!
//! # Dependency rule
//!
//! `kernel` must not `use` `axum`, `loco_rs`, nor anything under `adapters`.
//! Adapters depend on the kernel, never the other way round. This is what lets the kernel become its own crate later
//! without a rewrite.
//!
//! # Data
//!
//! SeaORM is a fixed dependency of the kernel, on purpose. Relations, custom
//! filters, sort expressions and summaries are SQL-shaped, and a generic data
//! port would cap them. SeaORM already covers Postgres, MySQL and SQLite.
//!
//! # What will move here (from today's layout)
//!
//! - `resource/` (fields, lists, relations, access, custom actions)
//! - `card`, `dashboard`, `menu`, `page`, `layout`, `breadcrumb`, `hotkeys`
//! - `i18n`, `display`, `icon`, `appearance`, `slot`, `callout`
//! - `write/`, `repo/`, and the relation and filter helpers
//! - `history`, `edit_locks`, `versions`, `views`, `tenant`
//!
//! Work is done in small steps; until a piece moves, it stays where it is.

pub(crate) mod context;
pub(crate) mod error;
pub(crate) mod ports;
