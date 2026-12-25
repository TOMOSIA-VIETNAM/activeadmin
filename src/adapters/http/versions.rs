//! Comparing the versions of a record, and going back to one.

use activeadmin_core::id::Segment;
use axum::{
    extract::{Path, Query},
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    history,
    resource::{relations, Write},
    versions, Action, Id, Resource,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}/{id}/versions", routing::get(list))
        .route(
            "/resources/{name}/{id}/versions/compare",
            routing::get(compare),
        )
        .route(
            "/resources/{name}/{id}/versions/{version}/restore",
            routing::post(restore),
        )
}

/// The resource, and the record's id, when the resource keeps versions, the
/// user may do `action` with it, the record rule included, and the record is
/// among their rows.
async fn kept<'a>(
    admin: &'a Admin,
    state: &'a AppState,
    name: &str,
    id: &str,
    action: Action,
) -> Result<(std::borrow::Cow<'a, Resource>, usize, Id), Error> {
    let resource = admin.resource(state, name, action).await?;
    let most = resource.versions.ok_or(Error::NotFound)?;
    state
        .active_admin
        .versions
        .as_ref()
        .ok_or(Error::NotFound)?;
    let (id, record) = admin.record(state, &resource, id).await?;
    admin
        .actor(state)
        .check_record(&resource, action, &record)
        .await?;
    Ok((resource, most, id))
}

fn table(state: &AppState) -> Result<&dyn activeadmin_core::repo::Repo, Error> {
    state
        .active_admin
        .versions
        .as_deref()
        .ok_or(Error::NotFound)
}

/// The versions of a record, newest first.
pub(super) async fn list(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<Json<Vec<Value>>, Error> {
    let (resource, most, id) = kept(&admin, &state, &name, &id, Action::Read).await?;
    let rows = versions::of(
        table(&state)?,
        &state.ctx.db,
        &resource.name,
        id,
        most as u64,
    )
    .await?;
    let names = history::names(&state.ctx, state.active_admin.user_name.as_ref(), &rows).await;
    Ok(Json(
        rows.iter()
            .map(|row| {
                let pid = row["user_pid"].as_str().unwrap_or_default();
                // The first version of a record kept before there were any
                // is nobody's.
                let user = (!pid.is_empty()).then(|| names.get(pid).map_or(pid, String::as_str));
                json!({ "id": row["id"], "user": user, "at": row["created_at"] })
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub(super) struct Comparing {
    from: i64,
    /// The record as it is, when there's none.
    to: Option<i64>,
}

/// What this user may see of a snapshot, by field.
fn seen(resource: &Resource, snapshot: &Map<String, Value>) -> Map<String, Value> {
    resource
        .versioned()
        .filter(|f| f.on_show)
        .filter_map(|f| Some((f.key.clone(), snapshot.get(&f.key)?.clone())))
        .collect()
}

/// How two versions of a record differ, as a history entry's changes are:
/// by field, `[from, to]`.
pub(super) async fn compare(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Query(Comparing { from, to }): Query<Comparing>,
) -> Result<Json<Value>, Error> {
    let (resource, _, id) = kept(&admin, &state, &name, &id, Action::Read).await?;
    let db = &state.ctx.db;
    let repo = table(&state)?;
    let name = resource.name.clone();
    let version = |at: i64| {
        let name = name.clone();
        async move {
            versions::find(repo, db, &name, id, at)
                .await?
                .map(|row| versions::snapshot(&row))
                .ok_or(Error::NotFound)
        }
    };
    let before = version(from).await?;
    let after = match to {
        Some(to) => version(to).await?,
        None => {
            let mut row = admin.find(&state, &resource, id).await?;
            relations::load_links(db, &resource, std::slice::from_mut(&mut row)).await?;
            resource.snapshot_of(&row)
        }
    };
    let (before, after) = (seen(&resource, &before), seen(&resource, &after));
    let mut changes = Map::new();
    for field in resource.versioned().filter(|f| f.on_show) {
        let was = before.get(&field.key).unwrap_or(&Value::Null);
        let now = after.get(&field.key).unwrap_or(&Value::Null);
        if was != now {
            let change = super::history::readable(&resource, &field.key, &json!([was, now]));
            changes.insert(field.key.clone(), change);
        }
    }
    let mut entries = [json!({ "changes": changes })];
    super::history::hide_unseen_links(&admin, &state, &resource, &mut entries).await?;
    let [entry] = entries;
    Ok(Json(entry))
}

/// Save a version of the record over it, as an edit.
pub(super) async fn restore(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, version)): Path<(String, Segment, i64)>,
) -> Result<Json<Value>, Error> {
    let (resource, _, id) = kept(&admin, &state, &name, &id, Action::Update).await?;
    let old = versions::find(table(&state)?, &state.ctx.db, &resource.name, id, version)
        .await?
        .ok_or(Error::NotFound)?;
    // Only what this user may edit.
    let snapshot = versions::snapshot(&old);
    let input: Map<String, Value> = resource
        .versioned()
        .filter_map(|f| Some((f.key.clone(), snapshot.get(&f.key)?.clone())))
        .collect();
    let actor = admin.actor(&state);
    let row = actor
        .update(&name, &resource.address(id), &input, Write::Patch)
        .await?;
    actor.note(&resource, id, "restore_version", None).await;
    super::records::saved(&admin, &state, &name, row).await
}
