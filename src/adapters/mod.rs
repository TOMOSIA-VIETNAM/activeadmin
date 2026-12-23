//! Adapters: everything that touches a web framework or a host app.
//!
//! Each adapter depends on [`crate::kernel`] and nothing else depends on an
//! adapter, except the public `ActiveAdmin` entry point that wires them together.
//!
//! | Adapter | Role |
//! |---|---|
//! | [`http`] | serves the kernel over HTTP (axum `Router`) and the bundled UI |
//! | [`loco`] | glue for Loco apps: context, auth, storage, generators |
//!
//! Adding support for another web framework or host app means adding a sibling
//! here, not changing the kernel.

pub(crate) mod http;
#[cfg(feature = "loco")]
pub(crate) mod loco;
