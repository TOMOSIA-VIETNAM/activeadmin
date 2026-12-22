use axum::Json;
use serde_json::{json, Value};

use super::auth::Admin;
use crate::adapters::http::request_context::RequestState;

pub(super) async fn list(admin: Admin, RequestState(state): RequestState) -> Json<Value> {
    let mut visible = Vec::new();
    if let Some(tenancy) = &state.station.tenancy {
        let keys = (tenancy.memberships)(state.identity.clone(), admin.pid).await;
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
