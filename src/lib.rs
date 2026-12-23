//! A declarative admin panel for Loco, in the spirit of Rails' Avo.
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

mod active_admin;
mod adapters;
mod appearance;
mod assistant;
mod authentication;
mod breadcrumb;
mod callout;
mod card;
mod comments;
mod csp;
mod dashboard;
mod developer_tools;
mod direct_uploads;
mod display;
mod edit_locks;
mod editor;
mod embed;
mod extension;
mod history;
mod hotkeys;
mod i18n;
mod icon;
mod id;
mod impersonate;
mod kernel;
mod layout;
mod menu;
mod mfa;
mod notifications;
mod obfuscate;
mod page;
mod profile;
mod realtime;
mod repo;
mod resource;
mod rest_api;
mod slot;
mod tenant;
#[cfg(feature = "testing")]
pub use adapters::loco::testing;
mod versions;
mod views;
#[cfg_attr(not(feature = "loco"), allow(dead_code))]
mod webhooks;
mod write;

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
    AssocAction, Block, Breakpoint, CheckboxOption, Choice, Choosing, CustomAction, CustomFilter,
    DatePickerOptions, Deletion, Discover, Discreet, DiscreetLink, Errors, ExportFormat, Field,
    FieldActionContext, FieldCard, FileAction, KeyColumns, Kind, Language, LocationStorage,
    Pagination, Panel, Policy, Protocol, Resource, RowControls, Rows, Saved, Saving, Sidebar, Step,
    Tab, Target, Tone, View, Width,
};
pub use rest_api::{RestApi, RestToken};
pub use slot::Slot;
pub use tenant::Tenant;
#[cfg(feature = "loco")]
pub use webhooks::{Event, Webhook};

/// The name [`ActiveAdmin`] had before.
#[deprecated(note = "renamed to `ActiveAdmin`")]
pub type Station = ActiveAdmin;

/// Another name for [`Density`].
#[deprecated(note = "use `Density`")]
pub type CardDensity = Density;
