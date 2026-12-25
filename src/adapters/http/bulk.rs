//! Changing or deleting many records at once.

use axum::{extract::Path, routing, Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{actions::MAX_RECORDS, auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{resource::Write, Action, Id, Resource};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}/bulk", routing::post(edit))
        .route("/resources/{name}/bulk-delete", routing::post(delete))
        .route(
            "/resources/{name}/delete-impact",
            routing::post(delete_impact),
        )
}

#[derive(Deserialize)]
pub(super) struct Edit {
    ids: Vec<Id>,
    /// What to set, by field.
    changes: Map<String, Value>,
}

/// Apply the same changes to each record, and say which couldn't take them.
pub(super) async fn edit(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Update).await?;
    let Edit { ids, mut changes } = opened(resource, body)?;
    resource.reveal_input(&state.active_admin.resources, &mut changes);
    let offered: Vec<&str> = resource.bulk_fields().collect();
    if offered.is_empty() || resource.singleton {
        return Err(Error::NotFound);
    }
    let ids = selection(resource, ids)?;
    // Refuse the whole request for what's wrong with it, rather than say the
    // same of every record.
    let messages = &admin.lang.messages;
    let unknown: Map<String, Value> = changes
        .keys()
        .filter(|key| !offered.contains(&key.as_str()))
        .map(|key| {
            let message = messages.t("errors.invalid", &[("field", key)]);
            (key.clone(), message.into())
        })
        .collect();
    if !unknown.is_empty() || changes.is_empty() {
        return Err(Error::Invalid(unknown));
    }
    resource
        .check_input(&changes, messages, Write::Patch, None)
        .map_err(Error::Invalid)?;

    let actor = admin.actor(&state);
    let mut saved = 0;
    let mut failed = Vec::new();
    for id in ids {
        match actor
            .update(&name, &resource.address(id), &changes, Write::Patch)
            .await
        {
            Ok(_) => saved += 1,
            Err(failure) => {
                let reason = Error::from(failure).reason(&admin.lang);
                failed.push(json!({ "id": resource.shown(id), "message": reason }));
            }
        }
    }
    Ok(Json(json!({ "saved": saved, "failed": failed })))
}

#[derive(Deserialize)]
pub(super) struct Selected {
    ids: Vec<Id>,
}

#[derive(Deserialize)]
pub(super) struct Impact {
    ids: Vec<Id>,
    #[serde(default)]
    forever: bool,
}

pub(super) async fn delete_impact(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Delete).await?;
    let Impact { ids, forever } = opened(&resource, body)?;
    let ids = selection(&resource, ids)?;
    let impact = admin
        .actor(&state)
        .delete_impact(&name, &ids, forever)
        .await?;
    Ok(Json(json!(impact)))
}

/// Delete each record, or move it to the trash, and say which couldn't go.
pub(super) async fn delete(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Delete).await?;
    let Selected { ids } = opened(resource, body)?;
    let ids = selection(resource, ids)?;
    let actor = admin.actor(&state);
    let mut deleted = 0;
    let mut failed = Vec::new();
    for id in ids {
        // Never for good from the trash: that's asked one record at a time.
        match actor.delete(&name, &resource.address(id), false).await {
            Ok(()) => deleted += 1,
            Err(failure) => {
                let reason = Error::from(failure).reason(&admin.lang);
                failed.push(json!({ "id": resource.shown(id), "message": reason }));
            }
        }
    }
    Ok(Json(json!({ "deleted": deleted, "failed": failed })))
}

fn opened<T: serde::de::DeserializeOwned>(
    resource: &Resource,
    mut body: Value,
) -> Result<T, Error> {
    if let Some(ids) = body.get_mut("ids").and_then(Value::as_array_mut) {
        resource.reveal_ids(ids);
    }
    serde_json::from_value(body).map_err(|_| Error::BadSelection)
}

/// The records asked for, each once.
fn selection(resource: &Resource, ids: Vec<Id>) -> Result<Vec<Id>, Error> {
    let mut ids: Vec<Id> = ids
        .into_iter()
        .map(|id| resource.cast(id))
        .collect::<Option<_>>()
        .ok_or(Error::BadSelection)?;
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() || ids.len() > MAX_RECORDS {
        return Err(Error::BadSelection);
    }
    Ok(ids)
}
