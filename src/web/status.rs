//! The opt-in configuration snapshot for developers.

use axum::{
    extract::State,
    http::header::{self, HeaderName},
    Json,
};
use loco_rs::config::StorageConfig;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, StationState};
use crate::{Action, Rows};

pub(super) async fn show(
    admin: Admin,
    State(state): State<StationState>,
) -> Result<([(HeaderName, &'static str); 1], Json<Value>), Error> {
    if !state.station.shows_status(&state.ctx, &admin.pid).await {
        return Err(Error::NotFound);
    }
    let messages = &admin.lang.messages;
    let mut resources = Vec::new();
    let mut uses_storage = false;
    for resource in &state.station.resources {
        if !admin.may(&state, resource, Action::Read).await
            || matches!(admin.rows(&state, resource).await, Rows::None)
        {
            continue;
        }
        let visible = resource.for_user(&state.ctx, &admin.pid).await;
        uses_storage |= visible
            .fields
            .iter()
            .any(|field| field.holds_files() || field.pictures);
        resources.push(json!({
            "key": resource.name,
            "label": messages.resource_label(resource),
        }));
    }
    let (storage, storage_warning) = match &state.ctx.config.storage {
        StorageConfig::Null => ("default", uses_storage),
        StorageConfig::Local(_) => ("local", false),
        _ => ("external", false),
    };
    let history = state.station.history.is_some();
    let warnings: Vec<_> = [
        (storage_warning, "configuration.storage_default_warning"),
        (!history, "configuration.history_warning"),
    ]
    .into_iter()
    .filter(|(active, _)| *active)
    .map(|(_, key)| messages.t(key, &[]))
    .collect();

    Ok((
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "resources": resources,
            "storage": storage,
            "history": history,
            "warnings": warnings,
        })),
    ))
}
