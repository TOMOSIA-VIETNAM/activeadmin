//! API routes a plugin or the app adds to the panel's own.

use axum::{
    extract::{Request, State},
    middleware::{self, Next},
    response::Response,
    Router,
};

use super::{auth::Admin, error::Error, request_context::RequestState, AppState};
use crate::ActiveAdmin;

impl ActiveAdmin {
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
    /// request's [`Context`](crate::Context) as an axum `Extension`.
    ///
    /// The key is made of lowercase letters, digits, `-` and `_`. `mount`
    /// refuses one used twice.
    #[must_use]
    pub fn routes(mut self, key: &str, router: Router) -> Self {
        self.plugins
            .routes
            .push((key.to_string(), Box::new(router)));
        self
    }
}

pub(super) fn routes(api: Router<AppState>, state: &AppState) -> Router<AppState> {
    let added = &state.active_admin.plugins.routes;
    added.iter().fold(api, |api, (key, router)| {
        let router = router
            .downcast_ref::<Router>()
            .expect("only `routes` adds them")
            .clone();
        // Around the fallback too, so that a stranger can't tell what is there.
        let router = router.layer(middleware::from_fn_with_state(state.clone(), signed_in));
        api.nest_service(&format!("/x/{key}"), router)
    })
}

async fn signed_in(
    State(_): State<AppState>,
    _admin: Admin,
    RequestState(state): RequestState,
    mut request: Request,
    next: Next,
) -> Result<Response, Error> {
    request.extensions_mut().insert(state.ctx);
    Ok(next.run(request).await)
}
