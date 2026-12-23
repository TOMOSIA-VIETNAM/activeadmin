//! Resolve a parent in a has-many navigation trail using normal read rules.

use crate::id::Segment;
use axum::{
    extract::{Path, Query},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error};
use crate::adapters::http::request_context::RequestState;
use crate::{resource::relations::AssocAction, Action};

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
        let child_id = child.id(&record).ok_or(Error::NotFound)?;
        let reach = admin.rows(&state, &child).await;
        let row = child
            .repo
            .find(&state.ctx.db, child_id, &reach)
            .await?
            .ok_or(Error::NotFound)?;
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

    let reach = admin.rows(&state, &parent).await;
    let row = parent
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    let title = parent
        .title
        .as_ref()
        .filter(|key| parent.shows(key, &row))
        .and_then(|key| row.get(key));
    Ok(Json(json!({ "id": parent.shown(id), "_title": title })))
}
