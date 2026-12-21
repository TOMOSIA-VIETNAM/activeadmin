//! Loco integration.
//!
//! A thin layer on top of the HTTP adapter: build the kernel context from a
//! Loco `AppContext`, implement the auth, storage and cache ports with Loco's
//! own, and keep the Loco-specific parts of the CLI generators in step. Nothing
//! outside this module and `adapters::http` should name `loco_rs`.

use loco_rs::app::AppContext;

use crate::kernel::context::Context;

impl From<&AppContext> for Context {
    /// The database comes from the app; the `AppContext` itself is kept as the
    /// host state, so `ctx.host::<AppContext>()` returns it.
    fn from(app: &AppContext) -> Self {
        Context::new(app.db.clone(), app.clone())
    }
}

impl From<AppContext> for Context {
    fn from(app: AppContext) -> Self {
        Context::from(&app)
    }
}
