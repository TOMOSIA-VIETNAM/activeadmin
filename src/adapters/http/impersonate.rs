//! Starting and ending a sign-in as someone else.

use crate::id::Segment;
use axum::{extract::Path, Json};
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, StationState};
use crate::adapters::http::request_context::RequestState;
use crate::{impersonate, Action, Resource};

fn key(state: &StationState) -> Result<&str, Error> {
    state
        .station
        .signing_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or(Error::NotFound)
}

/// Whether this admin may sign in as the person `record` is about.
pub(super) async fn may(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    record: &Value,
) -> bool {
    if admin.impersonator.is_some() || resource.impersonate.is_none() {
        return false;
    }
    let Some(pid) = crate::resource::impersonate::pid_of(record) else {
        return false;
    };
    if (state.station.authorize)(state.ctx.clone(), pid.to_string()).await {
        return false;
    }
    resource
        .may_impersonate(&state.ctx, &admin.pid, record)
        .await
}

async fn note(
    state: &StationState,
    resource: &Resource,
    id: crate::Id,
    action: &str,
    admin: &str,
    target: &str,
) {
    let Some(repo) = &state.station.history else {
        return;
    };
    let mut changes = serde_json::Map::new();
    changes.insert("target_pid".into(), json!([Value::Null, target]));
    let event = crate::history::Event {
        table: crate::history::subject(state.station.base(), resource.repo.table()),
        id,
        action,
        user_pid: admin,
        changes: Some(changes),
    };
    if let Err(error) = crate::history::record(&**repo, &state.ctx.db, event, None).await {
        tracing::error!(target: "loco_rs::station", %error, "couldn't write to the admin history");
    }
}

pub(super) async fn start(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<Json<Value>, Error> {
    if admin.impersonator.is_some() {
        return Err(Error::Forbidden);
    }
    let resource = admin.resource(&state, &name, Action::Read).await?;
    if resource.impersonate.is_none() {
        return Err(Error::NotFound);
    }
    let record_id = resource.id(&id).ok_or(Error::NotFound)?;
    let reach = admin.rows(&state, &resource).await;
    let record = resource
        .repo
        .find(&state.ctx.db, record_id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    if !may(&admin, &state, &resource, &record).await {
        return Err(Error::Forbidden);
    }
    let target = crate::resource::impersonate::pid_of(&record).unwrap_or_default();
    let token = impersonate::issue(
        key(&state)?,
        state.station.base(),
        &admin.pid,
        target,
        &resource.name,
        &id,
    );
    note(
        &state,
        &resource,
        record_id,
        "impersonate",
        &admin.pid,
        target,
    )
    .await;
    Ok(Json(json!({ "token": token })))
}

pub(super) async fn stop(
    admin: Admin,
    RequestState(state): RequestState,
) -> Result<Json<Value>, Error> {
    let Some(session) = &admin.impersonation else {
        return Err(Error::Forbidden);
    };
    if let Some(resource) = state
        .station
        .resources
        .iter()
        .find(|resource| resource.name == session.resource)
    {
        if let Some(id) = resource.id(&session.id) {
            note(
                &state,
                resource,
                id,
                "stop_impersonate",
                &session.admin,
                &session.target,
            )
            .await;
        }
    }
    Ok(Json(json!({ "stopped": true })))
}
