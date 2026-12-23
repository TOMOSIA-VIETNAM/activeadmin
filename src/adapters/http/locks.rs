//! Taking, keeping and letting go of the lock on a record being edited.

use crate::id::Segment;
use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use crate::{
    edit_locks::{self, Taken},
    Action, Id, Resource,
};

#[derive(Deserialize)]
pub(super) struct Taking {
    /// Take it from whoever has it.
    #[serde(default)]
    take: bool,
}

/// The resource, the time its locks last, and the record, if the user may edit
/// it and it can be locked at all. The record comes as it is stored.
async fn lockable(
    admin: &Admin,
    state: &AppState,
    name: &str,
    id: &str,
) -> Result<(Resource, std::time::Duration, Id, Value), Error> {
    let resource = admin
        .resource(state, name, Action::Update)
        .await?
        .into_owned();
    let time = resource.lockable.ok_or(Error::NotFound)?;
    if state.active_admin.edit_locks.is_none() {
        return Err(Error::NotFound);
    }
    let id = resource.id(id).ok_or(Error::NotFound)?;
    // As far as they can tell, there's no such record if it isn't theirs to reach.
    let reach = admin.rows(state, &resource).await;
    let record = resource
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    Ok((resource, time, id, record))
}

pub(super) async fn take(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Query(Taking { take }): Query<Taking>,
) -> Result<Response, Error> {
    let (resource, time, id, record) = lockable(&admin, &state, &name, &id).await?;
    // Only taking it: letting go of one's own lock is always allowed.
    admin
        .actor(&state)
        .check_record(&resource, Action::Update, &record)
        .await?;
    let locks = state
        .active_admin
        .edit_locks
        .as_deref()
        .ok_or(Error::NotFound)?;
    let before = if take {
        edit_locks::holder(locks, &state.ctx.db, &resource.name, id).await?
    } else {
        None
    };
    let taken = edit_locks::take(
        locks,
        &state.ctx.db,
        &resource.name,
        id,
        &admin.pid,
        time,
        take,
    )
    .await?;
    Ok(match taken {
        Taken::Yours => {
            // Taking it from someone is on the record's history.
            if before.is_some_and(|owner| owner != admin.pid) {
                admin
                    .actor(&state)
                    .note(&resource, id, "take_over", None)
                    .await;
            }
            Json(json!({ "mine": true, "expires_in": time.as_secs() })).into_response()
        }
        Taken::Held(owner) => {
            let by = edit_locks::name_of(&state.ctx, state.active_admin.user_name.as_ref(), &owner)
                .await;
            (
                StatusCode::CONFLICT,
                Json(json!({ "mine": false, "by": by })),
            )
                .into_response()
        }
    })
}

pub(super) async fn release(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<StatusCode, Error> {
    let (resource, _, id, _) = lockable(&admin, &state, &name, &id).await?;
    let locks = state
        .active_admin
        .edit_locks
        .as_deref()
        .ok_or(Error::NotFound)?;
    edit_locks::release(locks, &state.ctx.db, &resource.name, id, &admin.pid).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Mark the rows of a list that someone else is editing, with who, as `_held_by`.
pub(super) async fn mark(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    rows: &mut [Value],
) -> Result<(), Error> {
    let (Some(_), Some(locks)) = (resource.lockable, state.active_admin.edit_locks.as_deref())
    else {
        return Ok(());
    };
    let ids: Vec<Id> = rows.iter().filter_map(|r| row_id(resource, r)).collect();
    let held = edit_locks::held_among(locks, &state.ctx.db, &resource.name, &ids).await?;
    let mut names: HashMap<String, String> = HashMap::new();
    for row in rows {
        let Some(owner) = row_id(resource, row)
            .map(|id| id.to_string())
            .and_then(|key| held.get(&key))
            .filter(|owner| **owner != admin.pid)
        else {
            continue;
        };
        if !names.contains_key(owner) {
            let name =
                edit_locks::name_of(&state.ctx, state.active_admin.user_name.as_ref(), owner).await;
            names.insert(owner.clone(), name);
        }
        row["_held_by"] = names[owner].clone().into();
    }
    Ok(())
}

fn row_id(resource: &Resource, row: &Value) -> Option<Id> {
    row["id"]
        .as_str()
        .and_then(|text| resource.id(text))
        .or_else(|| resource.row_id(row))
}
