//! The opt-in configuration snapshot for developers.

use crate::adapters::http::request_context::RequestState;
use activeadmin_core::StorageKind;
use axum::{
    http::header::{self, HeaderName},
    routing, Json, Router,
};
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, AppState};
use activeadmin_core::resource::repeater::every_field;
use activeadmin_core::{Action, Rows, StaffRole};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/status", routing::get(show))
}

pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
) -> Result<([(HeaderName, &'static str); 1], Json<Value>), Error> {
    let staff_role = state
        .active_admin
        .staff_role_of(&state.identity, &admin.pid)
        .await;
    if !state
        .active_admin
        .shows_status(&state.ctx, &admin.pid, staff_role)
        .await
    {
        return Err(Error::NotFound);
    }
    let messages = &admin.lang.messages;
    let mut resources = Vec::new();
    let mut uses_files = false;
    let mut uses_public_pictures = false;
    for resource in &state.active_admin.resources {
        if !admin.may(&state, resource, Action::Read).await
            || matches!(admin.rows(&state, resource).await, Rows::None)
        {
            continue;
        }
        let visible = resource.for_user(&state.ctx, &admin.pid).await;
        for (_, field) in every_field(&visible.fields) {
            uses_files |= field.holds_files();
            uses_public_pictures |= field.pictures;
        }
        resources.push(json!({
            "key": resource.name,
            "label": messages.resource_label(resource),
        }));
    }
    let (storage, storage_warning) = match state.ctx.storage.kind() {
        StorageKind::Unconfigured => ("default", uses_files || uses_public_pictures),
        StorageKind::Local => ("local", false),
        StorageKind::External => ("external", false),
    };
    let history = state.active_admin.history.is_some();
    let unruled = &state.active_admin.unruled;
    let closed = !state.active_admin.open_by_default;
    // Of the open ones, only those listed above: the viewer can read them.
    let open: Vec<&str> = resources
        .iter()
        .filter(|r| unruled.iter().any(|name| r["key"] == **name))
        .filter_map(|r| r["label"].as_str())
        .collect();
    let rules_warning = if closed && !unruled.is_empty() {
        Some(messages.t(
            "configuration.closed_resources_warning",
            &[("count", &unruled.len().to_string())],
        ))
    } else if !open.is_empty() {
        Some(messages.t(
            "configuration.open_resources_warning",
            &[("resources", &open.join(", "))],
        ))
    } else {
        None
    };
    let mut warnings: Vec<_> = [
        (storage_warning, "configuration.storage_default_warning"),
        (!history, "configuration.history_warning"),
    ]
    .into_iter()
    .filter(|(active, _)| *active)
    .map(|(_, key)| messages.t(key, &[]))
    .collect();
    warnings.extend(rules_warning);

    let mut snapshot = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "resources": resources,
        "storage": storage,
        "history": history,
        "warnings": warnings,
        "security": {
            "explicit_authorization": closed,
            "panel_csp": state.active_admin.csp.is_some(),
            "public_pictures": uses_public_pictures,
        },
    });
    if staff_role == Some(StaffRole::Developer) {
        snapshot["diagnostics"] = json!({
            "environment": state.ctx.environment.to_string(),
            "database": state.ctx.db.get_database_backend().as_str(),
        });
    }
    Ok((
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(snapshot),
    ))
}
