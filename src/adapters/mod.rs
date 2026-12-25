//! Adapters: everything that touches a web framework or a host app.
//!
//! Each adapter depends on [`activeadmin_core::kernel`] and nothing else depends on an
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

use activeadmin_core::{kernel::context::Context, ActiveAdmin};

/// Mounting a panel in a web app. Bring it into scope with
/// `use activeadmin::Mount;`, then call the method for your host.
pub trait Mount: Sized {
    /// Add the panel's routes at its configured path, for an app that is not
    /// on Loco. The app signs users in with [`ActiveAdmin::authenticate`] and
    /// [`ActiveAdmin::auth_paths`], and sets [`ActiveAdmin::signing_key`] if it uses
    /// MFA. A Loco app uses `ActiveAdmin::mount`, which fills those in from its
    /// `AppContext`.
    ///
    /// Fails if nothing signs users in, or if two resources share a name, a field names a column its table
    /// doesn't have, a field is `filterable` but its kind can't be, a computed
    /// field is sortable or searchable, a password is sortable or searchable,
    /// a JSON field is searchable, a `belongs_to` field names a resource that
    /// isn't registered, a `has_many` has no matching `belongs_to`, two
    /// actions, scopes, panels, tabs or cards share a key, a custom filter's key
    /// is also a field's or holds a `.`, a many-to-many names a column its
    /// join table doesn't have, an action asks for a relation, file or
    /// computed field, anything but a resource's `rich_text` takes pictures,
    /// the history table lacks a column, a field names a component or a page is
    /// added but there's no script, two pages share a key or one has a key that
    /// isn't letters, digits, `-` and `_`, or the title isn't a column that may
    /// be shown.
    fn mount_with(
        self,
        router: axum::Router,
        context: Context,
    ) -> activeadmin_core::kernel::error::Result<axum::Router>;

    /// Serve `router` under `/api/x/{key}` of the panel, such as
    /// `/admin/api/x/reports`, for the scripts of a plugin or a page.
    ///
    /// ```ignore
    /// async fn totals(Extension(ctx): Extension<Context>) -> Json<Value> {
    ///     let pid = &ctx.request().unwrap().user_pid;
    ///     Json(json!({ "text": ctx.t("reports.ready"), "for": pid }))
    /// }
    ///
    /// .routes("reports", Router::new().route("/totals", get(totals)))
    /// ```
    ///
    /// Only someone signed in and let in by
    /// [`authorize`](ActiveAdmin::authorize) reaches them, and in a panel with
    /// tenants only for a tenant of theirs. Requests signed in by a cookie need
    /// `X-ActiveAdmin-Request: 1`, as the panel's do. What the user may do with
    /// a resource isn't asked: that is up to the handler, which gets the
    /// request's [`Context`](activeadmin_core::Context) as an axum `Extension`.
    ///
    /// The key is made of lowercase letters, digits, `-` and `_`. `mount`
    /// refuses one used twice.
    fn routes(self, key: &str, router: axum::Router) -> Self;

    /// Add the panel's routes at its configured path, in a Loco app.
    ///
    /// Users sign in with the app's JWT unless [`ActiveAdmin::authenticate`] is
    /// set, and the JWT secret signs two-step verification proof unless
    /// [`ActiveAdmin::signing_key`] is. Fails in the same cases as
    /// [`ActiveAdmin::mount_with`], which does the rest.
    ///
    /// ```ignore
    /// async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
    ///     activeadmin_core::admin::active_admin().mount(router, ctx)
    /// }
    /// ```
    #[cfg(feature = "loco")]
    fn mount(
        self,
        router: axum::Router,
        ctx: &loco_rs::app::AppContext,
    ) -> loco_rs::Result<axum::Router>;

    /// Register the worker that delivers [`webhooks`](ActiveAdmin::webhook), with
    /// the retries of [`webhook_retries`](ActiveAdmin::webhook_retries). Needed
    /// when the app's workers run in `BackgroundQueue` mode; does nothing
    /// without webhooks.
    ///
    /// ```ignore
    /// async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
    ///     activeadmin_core::admin::active_admin().connect_webhooks(ctx, queue).await
    /// }
    /// ```
    #[cfg(feature = "loco")]
    fn connect_webhooks(
        &self,
        ctx: &loco_rs::app::AppContext,
        queue: &loco_rs::bgworker::Queue,
    ) -> impl std::future::Future<Output = loco_rs::Result<()>> + Send;
}

impl Mount for ActiveAdmin {
    fn mount_with(
        self,
        router: axum::Router,
        context: Context,
    ) -> activeadmin_core::kernel::error::Result<axum::Router> {
        http::mount_with(self, router, context)
    }

    fn routes(self, key: &str, router: axum::Router) -> Self {
        http::add_routes(self, key, router)
    }

    #[cfg(feature = "loco")]
    fn mount(
        self,
        router: axum::Router,
        ctx: &loco_rs::app::AppContext,
    ) -> loco_rs::Result<axum::Router> {
        loco::mount(self, router, ctx)
    }

    #[cfg(feature = "loco")]
    fn connect_webhooks(
        &self,
        ctx: &loco_rs::app::AppContext,
        queue: &loco_rs::bgworker::Queue,
    ) -> impl std::future::Future<Output = loco_rs::Result<()>> + Send {
        loco::connect_webhooks(self, ctx, queue)
    }
}
