//! Comment requests must resolve a live record through the panel's read rules.

use activeadmin_core::id::Segment;
use axum::{
    extract::{Path, Query},
    http::{header::CACHE_CONTROL, StatusCode},
    response::IntoResponse,
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    comments::{Thread, MAX_BODY, PAGE},
    Action, Id,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/resources/{name}/{id}/comments",
            routing::get(list).post(post),
        )
        .route(
            "/resources/{name}/{id}/comments/{comment}",
            routing::delete(remove),
        )
}

async fn thread<'a>(
    admin: &Admin,
    state: &'a AppState,
    name: &'a str,
    raw_record: &str,
) -> Result<(Thread<'a>, bool), Error> {
    let resource = admin.resource(state, name, Action::Read).await?;
    let repo = state
        .active_admin
        .comments
        .as_deref()
        .ok_or(Error::NotFound)?;
    if resource.comments.is_none() {
        return Err(Error::NotFound);
    }
    let (record, row) = admin.live_record(state, &resource, raw_record).await?;
    admin
        .actor(state)
        .check_record(&resource, Action::Read, &row)
        .await?;
    let may_write = resource.may_comment(&state.ctx, &admin.pid).await;
    Ok((
        Thread {
            repo,
            db: &state.ctx.db,
            tenant: state.tenant.as_deref().unwrap_or_default(),
            resource: name,
            record,
        },
        may_write,
    ))
}

#[derive(Deserialize)]
pub(super) struct Older {
    before: Option<String>,
}

pub(super) async fn list(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Query(older): Query<Older>,
) -> Result<impl IntoResponse, Error> {
    let (thread, may_write) = thread(&admin, &state, &name, &id).await?;
    let before = older
        .before
        .map(|value| {
            comment_id(&state, &value)
                .and_then(Id::as_i64)
                .filter(|id| *id > 0)
                .ok_or_else(|| invalid(&admin, "before", "comments.invalid_cursor"))
        })
        .transpose()?;
    let mut rows = thread.list(before).await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let before = if more {
        rows.last()
            .and_then(|row| row["id"].as_i64())
            .map(|id| comment_address(&state, id))
    } else {
        None
    };
    let comments = present(&admin, &state, &rows, may_write).await;
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(json!({ "comments": comments, "before": before, "may_write": may_write })),
    ))
}

pub(super) async fn post(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Json(input): Json<Value>,
) -> Result<impl IntoResponse, Error> {
    let (thread, may_write) = thread(&admin, &state, &name, &id).await?;
    if !may_write {
        return Err(Error::NotAllowed);
    }
    let body = input["body"].as_str().unwrap_or_default().trim();
    if body.is_empty() {
        return Err(invalid(&admin, "body", "comments.required"));
    }
    if body.chars().take(MAX_BODY + 1).count() > MAX_BODY || body.contains('\0') {
        return Err(invalid(&admin, "body", "comments.invalid_body"));
    }
    let row = thread
        .post(&admin.pid, body)
        .await?
        .ok_or(Error::NotFound)?;
    let mut comments = present(&admin, &state, &[row], true).await;
    Ok((
        StatusCode::CREATED,
        Json(comments.pop().ok_or(Error::NotFound)?),
    ))
}

pub(super) async fn remove(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, comment)): Path<(String, Segment, String)>,
) -> Result<StatusCode, Error> {
    let (thread, may_write) = thread(&admin, &state, &name, &id).await?;
    if !may_write {
        return Err(Error::NotAllowed);
    }
    let comment = comment_id(&state, &comment).ok_or(Error::NotFound)?;
    if !thread.remove(comment, &admin.pid).await? {
        return Err(Error::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

fn invalid(admin: &Admin, field: &str, message: &str) -> Error {
    Error::Invalid(Map::from_iter([(
        field.into(),
        admin.lang.messages.t(message, &[]).into(),
    )]))
}

async fn present(admin: &Admin, state: &AppState, rows: &[Value], may_write: bool) -> Vec<Value> {
    let names =
        activeadmin_core::history::names(&state.ctx, state.active_admin.user_name.as_ref(), rows)
            .await;
    rows.iter()
        .map(|row| {
            let pid = row["user_pid"].as_str().unwrap_or_default();
            json!({
                "id": row["id"].as_i64().map(|id| comment_address(state, id)),
                "user": names.get(pid).map_or(pid, String::as_str),
                "body": row["body"],
                "at": row["created_at"],
                "removable": may_write && pid == admin.pid,
            })
        })
        .collect()
}

fn comment_address(state: &AppState, id: i64) -> String {
    state
        .active_admin
        .obfuscate_ids
        .as_ref()
        .and_then(|coder| coder.encode(id))
        .unwrap_or_else(|| id.to_string())
}

fn comment_id(state: &AppState, text: &str) -> Option<Id> {
    match &state.active_admin.obfuscate_ids {
        Some(coder) => coder.decode(text).map(Id::Int),
        None => text.parse().ok().map(Id::Int),
    }
}
