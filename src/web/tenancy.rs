use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
    Json,
};
use serde_json::{json, Value};

use super::{auth::Admin, StationState};

pub(super) async fn list(admin: Admin, State(state): State<StationState>) -> Json<Value> {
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

pub(super) async fn no_store(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let tenant_api = path == "/admin/api/tenants" || path.starts_with("/admin/api/tenants/");
    let mut response = next.run(request).await;
    if tenant_api {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    response
}
