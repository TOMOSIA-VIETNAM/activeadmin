//! One level of a tree at a time, and moving records about it.

use activeadmin_core::id::Segment;
use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

use super::{list::allowed, show::present};
use crate::adapters::http::request_context::RequestState;
use crate::adapters::http::{auth::Admin, error::Error};
use activeadmin_core::{repo::Filter, Action, Id, View};

/// Records of one level sent at once; "Show more" asks for the next ones.
const LEVEL: u64 = 100;

pub(in crate::adapters::http) async fn level(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let parent_key = &resource.tree_parent().ok_or(Error::NotFound)?.key;
    let text = |key: &str| params.get(key).map_or("", String::as_str);
    let actor = admin.actor(&state);
    let visible = actor.tree_rows(resource, text("scope")).await?;
    let db = &state.ctx.db;

    let mut query = resource.everything();
    query.rows = visible.clone();
    query.sort = resource.tree_sort();
    query.filters.push(match text("parent") {
        "" => (
            String::new(),
            Filter::Matches(actor.tree_top(resource, &visible)?),
        ),
        parent => {
            let parent = resource.id(parent).ok_or(Error::NotFound)?;
            let found = resource.repo.find(db, parent, &visible).await?;
            found.ok_or(Error::NotFound)?;
            (parent_key.clone(), Filter::Equals(parent.into()))
        }
    });
    let offset = text("offset").parse().unwrap_or(0).min(i64::MAX as u64);
    let mut rows = resource.repo.rows(db, &query, offset, LEVEL + 1).await?;
    let more = rows.len() as u64 > LEVEL;
    rows.truncate(LEVEL as usize);

    let ids: Vec<Id> = rows.iter().filter_map(|r| resource.row_id(r)).collect();
    let below: HashMap<Id, Value> = if ids.is_empty() {
        HashMap::new()
    } else {
        resource
            .repo
            .tally(db, parent_key, None, ids, &visible)
            .await?
            .into_iter()
            .collect()
    };
    let can = allowed(&admin, &state, resource, &rows).await;
    actor.load_through(resource, &mut rows).await?;
    // Only what the tree draws, so nothing names a parent they can't see.
    let mut rows: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            let id = row["id"].clone();
            let children = resource.id_kind().read(&id).and_then(|id| below.get(&id));
            let version = resource.lock.as_ref().map(|lock| row[lock].clone());
            let shown = present(resource, row, View::Index);
            let mut node = json!({
                "id": shown["id"],
                "_title": shown["_title"],
                "children": children.cloned().unwrap_or_else(|| 0.into()),
            });
            if let Some(version) = version {
                node["_version"] = version;
            }
            node
        })
        .collect();
    for (row, can) in rows.iter_mut().zip(can) {
        row["_can"] = can;
    }
    crate::adapters::http::locks::mark(&admin, &state, resource, &mut rows).await?;
    Ok(Json(json!({ "rows": rows, "more": more })))
}

pub(in crate::adapters::http) async fn move_node(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Json(mut movement): Json<Value>,
) -> Result<StatusCode, Error> {
    let resource = admin.resource(&state, &name, Action::Update).await?;
    for key in ["parent", "from", "before", "after"] {
        if let Some(id) = movement.get_mut(key) {
            if !id.is_null() {
                resource.reveal_ids(std::slice::from_mut(id));
            }
        }
    }
    let movement = serde_json::from_value(movement).map_err(|_| Error::BadSelection)?;
    admin.actor(&state).move_node(&name, &id, movement).await?;
    Ok(StatusCode::NO_CONTENT)
}
