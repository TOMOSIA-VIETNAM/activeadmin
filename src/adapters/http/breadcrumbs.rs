//! Resolve a parent in a has-many navigation trail using normal read rules.

use activeadmin_core::id::Segment;
use axum::{
    extract::{Path, Query},
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{resource::relations::AssocAction, Action};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route(
        "/resources/{name}/{id}/has_many/{child}/{key}/parent",
        routing::get(parent),
    )
}

#[derive(Deserialize)]
pub(super) struct Child {
    record: Option<String>,
}

pub(super) async fn parent(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, child, key)): Path<(String, Segment, String, String)>,
    Query(query): Query<Child>,
) -> Result<Json<Value>, Error> {
    let parent = admin.resource(&state, &name, Action::Read).await?;
    let child = admin.resource(&state, &child, Action::Read).await?;
    let relation = parent
        .has_many
        .iter()
        .chain(&parent.has_one)
        .find(|link| link.resource == child.name && link.key == key)
        .ok_or(Error::NotFound)?;
    if !child.fields.iter().any(|field| field.key == key)
        || !relation
            .permits(&state.ctx, &admin.pid, AssocAction::View)
            .await
    {
        return Err(Error::NotFound);
    }

    let id = parent.id(&id).ok_or(Error::NotFound)?;
    if let Some(record) = query.record {
        let (_, row) = admin.record(&state, &child, &record).await?;
        if parent.id_kind().read(&row[&key]) != Some(id) {
            return Err(Error::NotFound);
        }
    } else if !admin.may(&state, &child, Action::Create).await
        || !relation
            .permits(&state.ctx, &admin.pid, AssocAction::Create)
            .await
    {
        return Err(Error::NotFound);
    }

    let row = admin.find(&state, &parent, id).await?;
    let title = parent
        .title
        .as_ref()
        .filter(|key| parent.shows(key, &row))
        .and_then(|key| row.get(key));
    Ok(Json(json!({ "id": parent.shown(id), "_title": title })))
}
