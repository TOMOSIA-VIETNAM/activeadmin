//! An admin panel for Rust. Describe your tables, get lists, forms, dashboards and
//! permissions without writing a frontend. Works with Loco and axum.
//!
//! Describe your tables, mount the panel, and open `/admin`:
//!
//! ```ignore
//! // in `impl Hooks for App`
//! async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
//!     let active_admin = ActiveAdmin::new("My App")
//!         .resource(
//!             Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
//!                 .field(Field::text("name").searchable())
//!                 .field(Field::number("price").sortable()),
//!         )
//!         .authorize(|ctx, user_pid| async move { is_admin(&ctx, &user_pid).await });
//!     active_admin.mount(router, ctx)
//! }
//! ```
//!
//! Sign-in uses the app's `POST /api/auth/login`. Until [`ActiveAdmin::authorize`]
//! is set, nobody is let in.

#[cfg(feature = "loco")]
pub use activeadmin_loco::{context_of, loco_error};

#[cfg(feature = "testing")]
pub use activeadmin_loco::testing;

pub use activeadmin_core::active_admin::{ActiveAdmin, Density};
pub use activeadmin_core::appearance::Appearance;
pub use activeadmin_core::assistant::{
    Assistant, AssistantContext, AssistantMessage, AssistantRequest, AssistantRole,
};
pub use activeadmin_core::authentication::Identity;
pub use activeadmin_core::breadcrumb::Breadcrumb;
pub use activeadmin_core::callout::Callout;
pub use activeadmin_core::card::{
    Card, CardRow, ChartSeries, DashboardCardContext, MetricFormat, ResourceCardContext,
};
pub use activeadmin_core::csp::Csp;
pub use activeadmin_core::dashboard::{Dashboard, DashboardControls};
pub use activeadmin_core::editor::Editor;
pub use activeadmin_core::extension::{part::Part, plugin::Plugin};
pub use activeadmin_core::history::Change;
pub use activeadmin_core::hotkeys::Hotkeys;
pub use activeadmin_core::icon::Icon;
pub use activeadmin_core::id::Id;
pub use activeadmin_core::kernel::context::{Context, Environment, RequestContext};
pub use activeadmin_core::kernel::error::Error;
pub use activeadmin_core::kernel::ports::storage::{
    DirectUploadDriver, PresignedUpload, Storage, StorageDriver, StorageError, StorageKind,
    StoredFile, UploadObject,
};
pub use activeadmin_core::layout::ContainerWidth;
pub use activeadmin_core::menu::{Menu, MenuBar, MenuTarget};
pub use activeadmin_core::notifications::{Notification, NotificationLevel, Notifications};
pub use activeadmin_core::obfuscate::Sqids;
pub use activeadmin_core::page::{Page, PageForm, PageFormRequest, PageRequest};
pub use activeadmin_core::profile::{Profile, StaffRole};
pub use activeadmin_core::realtime::Realtime;
pub use activeadmin_core::repo::{
    CustomRepo, SourceColumn, SourcePage, SourcePredicate, SourceQuery,
};
pub use activeadmin_core::resource::relations::Nested;
pub use activeadmin_core::resource::GridCard;
pub use activeadmin_core::resource::MapLocation;
pub use activeadmin_core::resource::PageControls;
pub use activeadmin_core::resource::SaveDestination;
pub use activeadmin_core::resource::SearchRequest;
pub use activeadmin_core::resource::Summary;
pub use activeadmin_core::resource::{
    Action, ActionContext, ActionFile, ActionParent, ActionResult, AdminResource, Align,
    AssocAction, Block, Breakpoint, CheckboxOption, Choosing, CustomAction, CustomFilter,
    DatePickerOptions, Deletion, Discover, Discreet, DiscreetLink, Errors, ExportFormat, Field,
    FieldActionContext, FieldCard, FileAction, KeyColumns, Kind, Language, LocationStorage,
    Pagination, Panel, Policy, Protocol, Resource, RowControls, Rows, Saved, Saving, Sidebar, Step,
    Tab, Tone, View, Width,
};
pub use activeadmin_core::rest_api::{RestApi, RestToken};
pub use activeadmin_core::slot::Slot;
pub use activeadmin_core::tenant::Tenant;
#[cfg(feature = "loco")]
pub use activeadmin_core::webhooks::{Event, Webhook};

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
        activeadmin_http::mount_with(self, router, context)
    }

    fn routes(self, key: &str, router: axum::Router) -> Self {
        activeadmin_http::add_routes(self, key, router)
    }

    #[cfg(feature = "loco")]
    fn mount(
        self,
        router: axum::Router,
        ctx: &loco_rs::app::AppContext,
    ) -> loco_rs::Result<axum::Router> {
        activeadmin_loco::mount(self, router, ctx)
    }

    #[cfg(feature = "loco")]
    fn connect_webhooks(
        &self,
        ctx: &loco_rs::app::AppContext,
        queue: &loco_rs::bgworker::Queue,
    ) -> impl std::future::Future<Output = loco_rs::Result<()>> + Send {
        activeadmin_loco::connect_webhooks(self, ctx, queue)
    }
}
