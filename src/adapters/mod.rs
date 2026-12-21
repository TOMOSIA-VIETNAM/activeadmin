//! Adapters: everything that touches a framework, an ORM or a host app.
//!
//! Each adapter depends on [`crate::kernel`] and nothing else depends on an
//! adapter, except the public `Station` entry point that wires them together.
//!
//! | Adapter | Role |
//! |---|---|
//! | [`http`] | serves the kernel over HTTP (axum `Router`) and the bundled UI |
//! | [`loco`] | glue for Loco apps: context, auth, storage, cache, generators |
//! | [`seaorm`] | the data port on top of SeaORM |
//!
//! Adding support for another framework or ORM means adding a sibling here, not
//! changing the kernel.

pub(crate) mod http;
pub(crate) mod loco;
pub(crate) mod seaorm;
