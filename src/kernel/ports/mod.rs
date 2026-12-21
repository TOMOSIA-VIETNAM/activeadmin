//! Ports: the things the kernel needs from the outside world.
//!
//! Each port is a trait defined here and implemented in `adapters`. The kernel
//! only ever sees the trait.
//!
//! | Port | Purpose | Implemented by (first) |
//! |---|---|---|
//! | [`data`] | read and write records | `adapters::seaorm` |
//! | [`auth`] | who is signed in, and as what | `adapters::loco` |
//! | [`storage`] | uploaded files | `adapters::loco` |
//! | [`cache`] | short-lived dashboard and lookup values | `adapters::loco` |

pub(crate) mod auth;
pub(crate) mod cache;
pub(crate) mod data;
pub(crate) mod storage;
