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

mod adapters;
#[cfg(feature = "loco")]
pub use adapters::loco::{context_of, loco_error};
pub use adapters::Mount;

#[cfg(feature = "testing")]
pub use adapters::loco::testing;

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
