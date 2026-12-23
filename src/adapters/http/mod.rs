//! HTTP adapter (axum).
//!
//! Everything HTTP: handlers read the request, call into the core, and shape
//! the response. The panel is served as a `Router` that any axum-based app can
//! nest under a path, which is what makes plain axum, and not only Loco, work.

mod action_steps;
mod actions;
mod assets;
mod assistant;
mod associations;
mod audit;
mod auth;
mod big_numbers;
mod breadcrumbs;
mod bulk;
mod calendar;
mod comments;
mod dashboard;
mod developer;
mod direct_uploads;
mod discreet;
mod error;
mod export;
mod files;
mod hierarchy;
mod history;
mod impersonate;
mod import;
mod jobs;
mod locale;
mod locks;
mod meta;
mod mfa;
mod notifications;
mod page_controls;
mod pages;
mod pivots;
mod realtime;
mod records;
mod request_context;
mod rest;
mod roles;
mod search;
mod status;
mod tenancy;
mod totals;
mod versions;
mod views;
mod webhook_log;

use crate::resource::repeater::every_field;
use std::{collections::HashMap, sync::Arc};

use crate::Context;
use axum::{
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, patch, post, put},
    Router,
};
use tower_http::{
    compression::CompressionLayer,
    trace::{DefaultMakeSpan, TraceLayer},
};
use tracing::Level;

use crate::{resource::MAX_BYTES, ActiveAdmin, Density};

#[derive(Clone)]
struct AppState {
    ctx: Context,
    identity: Context,
    tenant: Option<String>,
    active_admin: Arc<ActiveAdmin>,
    editor_links: Arc<HashMap<String, String>>,
    density: Density,
    jobs: Arc<jobs::Jobs>,
    card_cache: Arc<dashboard::CardCache>,
    attempts: Arc<crate::mfa::Attempts>,
    ended: Arc<crate::impersonate::Ended>,
    action_steps: Arc<action_steps::Steps>,
    import_steps: Arc<action_steps::Steps>,
}

impl AppState {
    fn in_tenant(&self, tenant: &crate::Tenant) -> Self {
        Self {
            ctx: tenant.app.clone(),
            tenant: Some(tenant.key.clone()),
            jobs: Arc::default(),
            card_cache: Arc::default(),
            action_steps: Arc::default(),
            import_steps: Arc::default(),
            ..self.clone()
        }
    }
}

pub(crate) fn router(
    ctx: Context,
    active_admin: ActiveAdmin,
    density: Density,
    editor_links: HashMap<String, String>,
) -> Router {
    // Room for the biggest file any field takes; each upload is then held to
    // its own field's limit.
    let biggest = active_admin
        .resources
        .iter()
        .flat_map(|r| every_field(&r.fields))
        .map(|(_, field)| field)
        .filter(|field| !field.direct_upload)
        .filter_map(|f| f.max_size)
        .fold(MAX_BYTES, u64::max);
    let biggest = usize::try_from(biggest).unwrap_or(usize::MAX);
    let action_limit = active_admin
        .resources
        .iter()
        .flat_map(|resource| &resource.actions)
        .map(|action| {
            action
                .fields
                .iter()
                .filter(|field| field.holds_files())
                .map(|field| field.size_limit().div_ceil(3).saturating_mul(4))
                .fold(0u64, u64::saturating_add)
        })
        .max()
        .unwrap_or(0)
        .saturating_add(2 * 1024 * 1024);
    let action_limit = usize::try_from(action_limit).unwrap_or(usize::MAX);
    let state = AppState {
        identity: ctx.clone(),
        ctx,
        tenant: None,
        active_admin: Arc::new(active_admin),
        editor_links: Arc::new(editor_links),
        density,
        jobs: Arc::default(),
        card_cache: Arc::default(),
        attempts: Arc::default(),
        ended: Arc::default(),
        action_steps: Arc::default(),
        import_steps: Arc::default(),
    };
    let api = Router::new()
        .route("/meta", get(meta::meta))
        .route("/status", get(status::show))
        .route("/developer/reference", get(developer::reference))
        .route("/developer/columns", get(developer::columns))
        .route("/dashboard", get(dashboard::show))
        .route(
            "/dashboard/{key}",
            get(dashboard::card).post(dashboard::refresh),
        )
        .route("/dashboards/{key}", get(dashboard::named))
        .route(
            "/dashboards/{key}/{card}",
            get(dashboard::named_card).post(dashboard::named_refresh),
        )
        .route("/search", get(search::search))
        .route("/pages/{key}", get(pages::show))
        .route("/pages/{key}/form", get(pages::form).post(pages::submit))
        .route(
            "/resources/{name}",
            get(records::list).post(records::create),
        )
        .route("/resources/{name}/single", get(records::single))
        .route("/resources/{name}/steps/{step}", post(records::check_step))
        .route(
            "/resources/{name}/views",
            get(views::list).post(views::create),
        )
        .route(
            "/resources/{name}/views/{id}",
            axum::routing::patch(views::modify).delete(views::remove),
        )
        .route("/resources/{name}/options/{field}", get(records::options))
        .route(
            "/resources/{name}/derive/{field}",
            post(records::derive_field),
        )
        .route(
            "/resources/{name}/fields/{field}/action",
            post(records::field_action),
        )
        .route(
            "/resources/{name}/summary/{field}",
            get(records::distribution),
        )
        .route("/resources/{name}/facets", get(records::facets))
        .route("/resources/{name}/export", get(export::download))
        .route("/resources/{name}/import/preview", post(import::preview))
        .route("/resources/{name}/import", post(import::commit))
        .route(
            "/resources/{name}/actions/{key}",
            post(actions::run).layer(DefaultBodyLimit::max(action_limit)),
        )
        .route(
            "/resources/{name}/actions/{key}/options/{field}",
            get(actions::options),
        )
        .route("/roles", get(roles::list).post(roles::create))
        .route(
            "/roles/{id}",
            axum::routing::put(roles::replace).delete(roles::remove),
        )
        .route("/jobs", get(jobs::list))
        .route("/jobs/{id}/cancel", post(jobs::cancel))
        .route("/jobs/{id}/file", get(jobs::file))
        .route("/resources/{name}/bulk", post(bulk::edit))
        .route("/resources/{name}/bulk-delete", post(bulk::delete))
        .route("/resources/{name}/delete-impact", post(bulk::delete_impact))
        .route(
            "/resources/{name}/uploads/{field}",
            post(files::upload).layer(DefaultBodyLimit::max(biggest)),
        )
        .route(
            "/resources/{name}/uploads/{field}/direct",
            post(direct_uploads::begin).layer(DefaultBodyLimit::max(4096)),
        )
        .route(
            "/resources/{name}/uploads/{field}/direct/complete",
            post(direct_uploads::complete).layer(DefaultBodyLimit::max(4096)),
        )
        .route("/resources/{name}/{id}/files/{field}", get(files::download))
        .route("/resources/{name}/date_hierarchy", get(hierarchy::show))
        .route("/resources/{name}/calendar", get(calendar::show))
        .route("/history", get(audit::show))
        .route("/webhook-deliveries", get(webhook_log::show))
        .route("/resources/{name}/{id}/history", get(history::show))
        .route("/resources/{name}/{id}/raw", get(developer::raw))
        .route(
            "/resources/{name}/{id}/comments",
            get(comments::list).post(comments::post),
        )
        .route(
            "/resources/{name}/{id}/comments/{comment}",
            axum::routing::delete(comments::remove),
        )
        .route(
            "/resources/{name}/{id}/history/{event}/revert",
            post(history::revert),
        )
        .route(
            "/resources/{name}/{id}/impersonate",
            post(impersonate::start),
        )
        .route("/impersonate/stop", post(impersonate::stop))
        .route("/resources/{name}/{id}/restore", post(records::restore))
        .route("/resources/{name}/{id}/versions", get(versions::list))
        .route(
            "/resources/{name}/{id}/versions/compare",
            get(versions::compare),
        )
        .route(
            "/resources/{name}/{id}/versions/{version}/restore",
            post(versions::restore),
        )
        .route(
            "/resources/{name}/{id}/lock",
            post(locks::take).delete(locks::release),
        )
        .route(
            "/resources/{name}/{id}/has_one/{child}/{key}",
            get(records::related_one),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}",
            get(records::related),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/nested",
            get(records::nested_rows),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}",
            get(pivots::page),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}/options",
            get(pivots::options),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}/members",
            post(pivots::attach),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}/members/{target}",
            patch(pivots::edit).delete(pivots::detach),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/options",
            get(associations::options),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/members/{member}",
            put(associations::change).delete(associations::change),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/members",
            post(associations::attach_many),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/summary/{field}",
            get(records::related_distribution),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/facets",
            get(records::related_facets),
        )
        .route("/resources/{name}/{id}/preview", get(records::preview))
        .route("/resources/{name}/{id}/expansion", get(records::expansion))
        .route("/resources/{name}/{id}/tabs/{index}", get(records::tab))
        .route("/resources/{name}/reorder", post(records::reorder))
        .route("/resources/{name}/tree", get(records::level))
        .route("/resources/{name}/{id}/move", post(records::move_node))
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/parent",
            get(breadcrumbs::parent),
        )
        .route(
            "/resources/{parent}/{owner}/children/{child}/{id}",
            get(records::show_nested)
                .put(records::update_nested)
                .patch(records::update_nested),
        )
        .route(
            "/resources/{name}/{id}",
            get(records::show)
                .put(records::replace)
                .patch(records::modify)
                .delete(records::remove),
        );
    let api = if state.active_admin.realtime.is_some() {
        api.route(
            "/realtime",
            post(realtime::stream).layer(DefaultBodyLimit::max(256 * 1024)),
        )
    } else {
        api
    };
    let api = if state.active_admin.assistant.is_some() {
        api.route(
            "/assistant",
            post(assistant::reply).layer(DefaultBodyLimit::max(256 * 1024)),
        )
    } else {
        api
    };
    let api = if state.active_admin.notifications.is_some() {
        api.route("/notifications", get(notifications::list))
            .route("/notifications/unread", get(notifications::unread))
            .route("/notifications/{id}/read", patch(notifications::mark_read))
    } else {
        api
    };
    let global_api = Router::new()
        .route("/locale", get(meta::locale))
        .route("/tenants", get(tenancy::list))
        .route("/mfa", get(mfa::status))
        .route("/mfa/setup", post(mfa::setup))
        .route("/mfa/enable", post(mfa::enable))
        .route("/mfa/verify", post(mfa::verify))
        .route("/mfa/disable", post(mfa::disable));
    let api = match &state.active_admin.tenancy {
        Some(tenancy) => tenancy.tenants.iter().fold(global_api, |router, tenant| {
            router.nest(
                &format!("/tenants/{}", tenant.key),
                api.clone().with_state(state.in_tenant(tenant)),
            )
        }),
        None => global_api.merge(api),
    };
    // The interface's own files are text, and worth compressing. Loco's
    // middleware doesn't reach routes added after the app's.
    let base = state.active_admin.base();
    let interface = Router::new().route(&format!("{base}/"), get(assets::ui));
    let interface = if base.is_empty() {
        interface
    } else {
        interface.route(base, get(assets::ui))
    };
    let interface = interface
        // Every page of the panel has its own address, and is the same page.
        .route(&format!("{base}/{{*path}}"), get(assets::ui))
        .route(&format!("{base}/custom.js"), get(assets::custom))
        .route(&format!("{base}/custom.css"), get(assets::style))
        .route_layer(CompressionLayer::new());
    let app = Router::new()
        .nest(
            &format!("{base}/api"),
            api.layer(middleware::map_response(big_numbers::keep_digits)),
        )
        .merge(interface);
    let app = if state.active_admin.rest_api.is_some() {
        app.nest(&format!("{base}{}", rest::PREFIX), rest::router(&state))
    } else {
        app
    };
    app.route(&format!("{base}/pictures/{{*path}}"), get(files::picture))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            error::translate,
        ))
        .with_state(state)
        .layer(request_log())
}

/// One line when a request starts and one when it finishes, as Loco writes for
/// its own routes. Loco's middleware doesn't reach routes added after the
/// app's, so without this nothing under the panel's path would be logged. The
/// lines are debug, except that a request that failed is a warning, or an
/// error if the server was at fault, so that they show at a quieter level.
fn request_log() -> RequestLog {
    TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::DEBUG))
        .on_response(finished as FinishedFn)
}

type FinishedFn = fn(&axum::http::Response<axum::body::Body>, std::time::Duration, &tracing::Span);
type RequestLog = TraceLayer<
    tower_http::classify::SharedClassifier<tower_http::classify::ServerErrorsAsFailures>,
    DefaultMakeSpan,
    tower_http::trace::DefaultOnRequest,
    FinishedFn,
>;

fn finished(
    response: &axum::http::Response<axum::body::Body>,
    latency: std::time::Duration,
    _: &tracing::Span,
) {
    let status = response.status().as_u16();
    let latency = latency.as_millis();
    if response.status().is_server_error() {
        tracing::error!(target: "tower_http::trace::on_response", latency, status, "finished processing request");
    } else if response.status().is_client_error() {
        tracing::warn!(target: "tower_http::trace::on_response", latency, status, "finished processing request");
    } else {
        tracing::debug!(target: "tower_http::trace::on_response", latency, status, "finished processing request");
    }
}

impl ActiveAdmin {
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
    pub fn mount_with(
        self,
        router: Router,
        context: Context,
    ) -> crate::kernel::error::Result<Router> {
        let prepared = self.prepare(&context)?;
        let base = prepared.active_admin.base().to_string();
        let conflict = prepared.active_admin.translations[&prepared.active_admin.locales[0]].t(
            "errors.panel_path_conflict",
            &[("path", if base.is_empty() { "/" } else { &base })],
        );
        let panel = self::router(
            context,
            prepared.active_admin,
            prepared.density,
            prepared.editor_links,
        );
        // Axum reports duplicate routes by panicking while merging the two
        // routers. Convert only registration conflicts to a mount error.
        use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
        match catch_unwind(AssertUnwindSafe(move || router.merge(panel))) {
            Ok(router) => Ok(router),
            Err(error) => {
                let message = error
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| error.downcast_ref::<&str>().copied())
                    .unwrap_or_default();
                if message.contains("Overlapping method route")
                    || message.contains("conflict with previously registered route")
                {
                    Err(crate::kernel::error::Error::Message(conflict))
                } else {
                    resume_unwind(error)
                }
            }
        }
    }
}
