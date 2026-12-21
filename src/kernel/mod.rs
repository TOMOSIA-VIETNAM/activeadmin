//! The kernel: the types the core shares with the adapters.
//!
//! The core is what an admin panel *is*, independent of the web framework and
//! the host app it runs in: resources, fields, actions, filters, menus,
//! dashboards and cards, plus the rules for permissions, validation, history
//! and i18n. It is every file in `src/` except the adapters (`web/`,
//! `adapters/` and `testing.rs`). This module holds the few pieces the core
//! and the adapters meet at: the [`context`] a host hands over, the [`error`]
//! of setting the panel up, and the [`ports`] a host fills in.
//!
//! # Dependency rule
//!
//! The core must not name `axum`, `loco_rs`, nor anything under `adapters` or
//! `web`. Adapters depend on the core, never the other way round. The
//! `tests/layering.rs` test enforces it on every core file, and CI checks the
//! build and the tests without the `loco` feature. This is what lets the core
//! become its own crate later without a rewrite.
//!
//! The core does use the `http` crate's types (`HeaderMap`, `Uri`), which are
//! plain data and not a web framework.
//!
//! # Data
//!
//! SeaORM is a fixed dependency of the core, on purpose. Relations, custom
//! filters, sort expressions and summaries are SQL-shaped, and a generic data
//! port would cap them. SeaORM already covers Postgres, MySQL and SQLite.
//!
//! # Where files live
//!
//! The core stays where it is. Moving some two hundred files under `kernel/`
//! would change nothing the layering test cannot already check, so the boundary
//! is the list of adapter paths in that test, not a folder. `web/` is the one
//! that will move, to `adapters/http/`.

pub(crate) mod context;
pub(crate) mod error;
pub(crate) mod ports;
