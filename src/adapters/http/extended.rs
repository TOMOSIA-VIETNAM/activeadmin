//! API routes a plugin or the app adds to the panel's own.

use axum::{
    extract::{Request, State},
    middleware::{self, Next},
    response::Response,
    Router,
};

use super::{auth::Admin, error::Error, request_context::RequestState, AppState};
use activeadmin_core::ActiveAdmin;

#[must_use]
pub(crate) fn add_routes(mut active_admin: ActiveAdmin, key: &str, router: Router) -> ActiveAdmin {
    active_admin
        .plugins
        .routes
        .push((key.to_string(), Box::new(router)));
    active_admin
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
