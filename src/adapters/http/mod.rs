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
mod extended;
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
mod record;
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

use std::{collections::HashMap, sync::Arc};

use crate::Context;
use axum::{middleware, routing::get, Router};
use tower_http::{
    compression::CompressionLayer,
    trace::{DefaultMakeSpan, TraceLayer},
};
use tracing::Level;

use crate::{ActiveAdmin, Density};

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
    let first = active_admin.translations[&active_admin.locales[0]].clone();
    let ctx = ctx.speaking(first);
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
    // Rails' `routes.rb`: each feature declares its own.
    let mut api = Router::new()
        .merge(meta::routes())
        .merge(status::routes())
        .merge(developer::routes())
        .merge(dashboard::routes())
        .merge(search::routes())
        .merge(pages::routes())
        .merge(records::routes())
        .merge(views::routes())
        .merge(export::routes())
        .merge(import::routes())
        .merge(actions::routes(&state.active_admin))
        .merge(roles::routes())
        .merge(jobs::routes())
        .merge(bulk::routes())
        .merge(files::routes(&state.active_admin))
        .merge(direct_uploads::routes())
        .merge(hierarchy::routes())
        .merge(calendar::routes())
        .merge(audit::routes())
        .merge(webhook_log::routes())
        .merge(history::routes())
        .merge(comments::routes())
        .merge(impersonate::routes())
        .merge(versions::routes())
        .merge(locks::routes())
        .merge(pivots::routes())
        .merge(associations::routes())
        .merge(breadcrumbs::routes());
    if state.active_admin.realtime.is_some() {
        api = api.merge(realtime::routes());
    }
    if state.active_admin.assistant.is_some() {
        api = api.merge(assistant::routes());
    }
    if state.active_admin.notifications.is_some() {
        api = api.merge(notifications::routes());
    }
    // The same in every tenant, and reached before one is chosen.
    let global_api = Router::new()
        .route("/locale", get(meta::locale))
        .merge(tenancy::routes())
        .merge(mfa::routes());
    let api = match &state.active_admin.tenancy {
        Some(tenancy) => tenancy.tenants.iter().fold(global_api, |router, tenant| {
            let tenant_state = state.in_tenant(tenant);
            router.nest(
                &format!("/tenants/{}", tenant.key),
                extended::routes(api.clone(), &tenant_state).with_state(tenant_state),
            )
        }),
        None => global_api.merge(extended::routes(api, &state)),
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
