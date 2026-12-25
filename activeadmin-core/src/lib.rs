//! An admin panel for Rust. Describe your tables, get lists, forms, dashboards and
//! permissions without writing a frontend. The framework-free core of ActiveAdmin: resources, fields, permissions and
//! history. Use the `activeadmin` crate to mount a panel in Loco or axum.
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

#[doc(hidden)]
pub mod active_admin;
#[doc(hidden)]
pub mod appearance;
#[doc(hidden)]
pub mod assistant;
#[doc(hidden)]
pub mod authentication;
#[doc(hidden)]
pub mod breadcrumb;
#[doc(hidden)]
pub mod callout;
#[doc(hidden)]
pub mod card;
#[doc(hidden)]
pub mod comments;
#[doc(hidden)]
pub mod csp;
#[doc(hidden)]
pub mod dashboard;
#[doc(hidden)]
pub mod developer_tools;
#[doc(hidden)]
pub mod direct_uploads;
#[doc(hidden)]
pub mod display;
#[doc(hidden)]
pub mod edit_locks;
#[doc(hidden)]
pub mod editor;
#[doc(hidden)]
pub mod embed;
#[doc(hidden)]
pub mod extension;
#[doc(hidden)]
pub mod history;
#[doc(hidden)]
pub mod hotkeys;
#[doc(hidden)]
pub mod i18n;
#[doc(hidden)]
pub mod icon;
#[doc(hidden)]
pub mod id;
#[doc(hidden)]
pub mod impersonate;
#[doc(hidden)]
pub mod kernel;
#[doc(hidden)]
pub mod layout;
#[doc(hidden)]
pub mod menu;
#[doc(hidden)]
pub mod mfa;
#[doc(hidden)]
pub mod notifications;
#[doc(hidden)]
pub mod obfuscate;
#[doc(hidden)]
pub mod page;
#[doc(hidden)]
pub mod profile;
#[doc(hidden)]
pub mod realtime;
#[doc(hidden)]
pub mod repo;
#[doc(hidden)]
pub mod resource;
#[doc(hidden)]
pub mod rest_api;
#[doc(hidden)]
pub mod slot;
#[doc(hidden)]
pub mod tenant;
#[doc(hidden)]
pub mod versions;
#[doc(hidden)]
pub mod views;
#[doc(hidden)]
pub mod webhooks;
#[doc(hidden)]
pub mod write;

pub use active_admin::{ActiveAdmin, Density};
pub use appearance::Appearance;
pub use assistant::{
    Assistant, AssistantContext, AssistantMessage, AssistantRequest, AssistantRole,
};
pub use authentication::Identity;
pub use breadcrumb::Breadcrumb;
pub use callout::Callout;
pub use card::{
    Card, CardRow, ChartSeries, DashboardCardContext, MetricFormat, ResourceCardContext,
};
pub use csp::Csp;
pub use dashboard::{Dashboard, DashboardControls};
pub use editor::Editor;
pub use extension::{part::Part, plugin::Plugin};
pub use history::Change;
pub use hotkeys::Hotkeys;
pub use icon::Icon;
pub use id::Id;
pub use kernel::context::{Context, Environment, RequestContext};
pub use kernel::error::Error;
pub use kernel::ports::storage::{
    DirectUploadDriver, PresignedUpload, Storage, StorageDriver, StorageError, StorageKind,
    StoredFile, UploadObject,
};
pub use layout::ContainerWidth;
pub use menu::{Menu, MenuBar, MenuTarget};
pub use notifications::{Notification, NotificationLevel, Notifications};
pub use obfuscate::Sqids;
pub use page::{Page, PageForm, PageFormRequest, PageRequest};
pub use profile::{Profile, StaffRole};
pub use realtime::Realtime;
pub use repo::{CustomRepo, SourceColumn, SourcePage, SourcePredicate, SourceQuery};
pub use resource::relations::Nested;
pub use resource::GridCard;
pub use resource::MapLocation;
pub use resource::PageControls;
pub use resource::SaveDestination;
pub use resource::SearchRequest;
pub use resource::Summary;
pub use resource::{
    Action, ActionContext, ActionFile, ActionParent, ActionResult, AdminResource, Align,
    AssocAction, Block, Breakpoint, CheckboxOption, Choosing, CustomAction, CustomFilter,
    DatePickerOptions, Deletion, Discover, Discreet, DiscreetLink, Errors, ExportFormat, Field,
    FieldActionContext, FieldCard, FileAction, KeyColumns, Kind, Language, LocationStorage,
    Pagination, Panel, Policy, Protocol, Resource, RowControls, Rows, Saved, Saving, Sidebar, Step,
    Tab, Tone, View, Width,
};
pub use rest_api::{RestApi, RestToken};
pub use slot::Slot;
pub use tenant::Tenant;
pub use webhooks::{Event, Webhook};
