//! Starting and ending a sign-in as someone else.

use activeadmin_core::id::Segment;
use axum::{extract::Path, http::request::Parts, routing, Json, Router};
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, locale::Lang, request_context, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{impersonate, Action, Resource};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}/{id}/impersonate", routing::post(start))
        .route("/impersonate/stop", routing::post(stop))
}

fn key(state: &AppState) -> Result<&str, Error> {
    state
        .active_admin
        .signing_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or(Error::NotFound)
}

/// Whether this admin may sign in as the person `record` is about.
pub(super) async fn may(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    record: &Value,
) -> bool {
    if admin.impersonator.is_some() || resource.impersonate.is_none() {
        return false;
    }
    let Some(pid) = activeadmin_core::resource::impersonate::pid_of(record) else {
        return false;
    };
    if (state.active_admin.authorize)(state.ctx.clone(), pid.to_string()).await {
        return false;
    }
    resource
        .may_impersonate(&state.ctx, &admin.pid, record)
        .await
}

/// Whether what let `token` start still holds: the admin is in the tenant, may
/// open the record, and may act as the person it is about.
pub(super) async fn still_may(
    parts: &Parts,
    state: &AppState,
    token: &impersonate::Token,
) -> Result<bool, Error> {
    // The routes outside any tenant are reached with the token too.
    let home = match (&token.tenant, &state.active_admin.tenancy) {
        (None, None) => state.clone(),
        (Some(key), Some(tenancy)) => match tenancy.get(key) {
            _ if state.tenant.as_ref().is_some_and(|here| here != key) => return Ok(false),
            Some(tenant) => state.in_tenant(tenant),
            None => return Ok(false),
        },
        _ => return Ok(false),
    };
    let home = request_context::acting_as(parts, &home, &token.admin).await?;
    if let (Some(key), Some(tenancy)) = (&token.tenant, &home.active_admin.tenancy) {
        let keys = (tenancy.memberships)(home.identity.clone(), token.admin.clone()).await;
        if !keys.contains(key) {
            return Ok(false);
        }
    }
    let admin = Admin::plain(token.admin.clone(), Lang::of(&home, &parts.headers));
    let resource = match admin.resource(&home, &token.resource, Action::Read).await {
        Ok(resource) => resource,
        Err(Error::Forbidden | Error::NotAllowed | Error::NotFound) => return Ok(false),
        Err(error) => return Err(error),
    };
    let record = match admin.record(&home, &resource, &token.id).await {
        Ok((_, record)) => record,
        Err(Error::NotFound) => return Ok(false),
        Err(error) => return Err(error),
    };
    Ok(
        activeadmin_core::resource::impersonate::pid_of(&record) == Some(token.target.as_str())
            && may(&admin, &home, &resource, &record).await,
    )
}

async fn note(
    state: &AppState,
    resource: &Resource,
    id: activeadmin_core::Id,
    action: &str,
    admin: &str,
    target: &str,
) {
    let Some(repo) = &state.active_admin.history else {
        return;
    };
    let mut changes = serde_json::Map::new();
    changes.insert("target_pid".into(), json!([Value::Null, target]));
    let event = activeadmin_core::history::Event {
        table: activeadmin_core::history::subject(state.active_admin.base(), resource.repo.table()),
        id,
        action,
        user_pid: admin,
        changes: Some(changes),
    };
    if let Err(error) = activeadmin_core::history::record(&**repo, &state.ctx.db, event, None).await
    {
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
    let (record_id, record) = admin.record(&state, &resource, &id).await?;
    if !may(&admin, &state, &resource, &record).await {
        return Err(Error::Forbidden);
    }
    let target = activeadmin_core::resource::impersonate::pid_of(&record).unwrap_or_default();
    let token = impersonate::issue(
        key(&state)?,
        &impersonate::Start {
            panel: state.active_admin.base(),
            tenant: state.tenant.as_deref(),
            admin: &admin.pid,
            target,
            resource: &resource.name,
            id: &id,
        },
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
    state.ended.add(session);
    if let Some(resource) = state
        .active_admin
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
