use axum::{routing, Json, Router};
use serde_json::{json, Value};

use super::{auth::Admin, AppState};
use crate::adapters::http::request_context::RequestState;

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/tenants", routing::get(list))
}

pub(super) async fn list(admin: Admin, RequestState(state): RequestState) -> Json<Value> {
    let mut visible = Vec::new();
    if let Some(tenancy) = &state.active_admin.tenancy {
        let mut keys = (tenancy.memberships)(state.identity.clone(), admin.pid).await;
        // Acting as someone else stays in the tenant it began in.
        if let Some(token) = &admin.impersonation {
            keys.retain(|key| token.tenant.as_ref() == Some(key));
        }
        visible.extend(
            tenancy
                .tenants
                .iter()
                .filter(|tenant| keys.contains(&tenant.key))
                .map(|tenant| json!({ "key": tenant.key, "label": tenant.label })),
        );
    }
    Json(json!({ "tenants": visible }))
}
