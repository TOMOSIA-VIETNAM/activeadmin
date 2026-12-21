//! Station's own request/host context.
//!
//! Replaces `loco_rs::app::AppContext` inside the kernel. The panel reads very
//! little from it: the database connection (`ctx.db`, by far the most common),
//! file storage (`ctx.storage`) and a little configuration (`ctx.config`).
//!
//! A host adapter builds a [`Context`] from its own application state. For
//! Loco that is a `From<&AppContext>` in `adapters::loco`, so
//! `Station::mount(router, &ctx)` keeps working as it does today.
//!
//! Configuration is not here yet; it follows once the callers that read it move.

use std::{any::Any, sync::Arc};

use sea_orm::DatabaseConnection;

use super::ports::storage::Storage;

/// What the panel needs from the app it is mounted in.
///
/// Cheap to clone: the connection is a handle and the host state is shared.
#[derive(Clone)]
pub struct Context {
    /// The app's database connection.
    pub db: DatabaseConnection,
    /// Where uploaded files live.
    pub storage: Storage,
    host: Arc<dyn Any + Send + Sync>,
}

impl Context {
    /// Builds a context from a connection, file storage and the host app's own
    /// state.
    ///
    /// `host` is kept so callbacks can get the full host state back with
    /// [`Context::host`]; pass `()` when there is none.
    pub fn new<H: Any + Send + Sync>(db: DatabaseConnection, storage: Storage, host: H) -> Self {
        Self {
            db,
            storage,
            host: Arc::new(host),
        }
    }

    /// The host app's own state, if it is a `T`.
    ///
    /// With Loco that is the `AppContext`, for anything the panel does not
    /// carry itself, such as the mailer or the job queue:
    /// `ctx.host::<AppContext>()`.
    pub fn host<T: Any>(&self) -> Option<&T> {
        self.host.downcast_ref()
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}
