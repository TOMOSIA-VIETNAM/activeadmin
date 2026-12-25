//! The signed-in user's inbox. A linked notice requires live record access.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU64,
};

use axum::{
    extract::{rejection::QueryRejection, Path, Query},
    http::StatusCode,
    routing, Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    notifications,
    repo::{Repo, Written},
    Action, Id, Notifications,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/notifications", routing::get(list))
        .route("/notifications/unread", routing::get(unread))
        .route("/notifications/{id}/read", routing::patch(mark_read))
}

const PAGE_SIZE: usize = 20;
const BATCH: u64 = 64;
/// Most batches one request looks through for notices the user may still see.
const MOST_BATCHES: usize = 32;
const BADGE_LIMIT: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InboxPage {
    page: Option<NonZeroU64>,
}

pub(super) async fn list(
    admin: Admin,
    RequestState(state): RequestState,
    query: Result<Query<InboxPage>, QueryRejection>,
) -> Result<Json<Value>, Error> {
    let Query(query) = query.map_err(|_| {
        Error::Request(
            StatusCode::UNPROCESSABLE_ENTITY,
            "notifications.invalid_page",
        )
    })?;
    let page = query.page.map_or(1, NonZeroU64::get);
    let skip = page.saturating_sub(1).saturating_mul(PAGE_SIZE as u64);
    let rows = visible_page(&admin, &state, false, skip, PAGE_SIZE + 1).await?;
    let more = rows.len() > PAGE_SIZE;
    let repo = inbox(&state)?.repo.as_ref();
    let items: Vec<_> = rows
        .into_iter()
        .take(PAGE_SIZE)
        .map(|row| present(&state, repo, row))
        .collect();
    Ok(Json(json!({ "notifications": items, "more": more })))
}

pub(super) async fn unread(
    admin: Admin,
    RequestState(state): RequestState,
) -> Result<Json<Value>, Error> {
    let unread = visible_page(&admin, &state, true, 0, BADGE_LIMIT)
        .await?
        .len();
    Ok(Json(json!({ "unread": unread })))
}

pub(super) async fn mark_read(
    admin: Admin,
    RequestState(state): RequestState,
    Path(id): Path<String>,
) -> Result<StatusCode, Error> {
    let repo = &inbox(&state)?.repo;
    let id = repo
        .id_kind("id")
        .and_then(|kind| kind.parse(&id))
        .ok_or(Error::NotFound)?;
    let reach = notifications::active(&admin.pid, false);
    let row = repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    let mut allowed = visible(&admin, &state, &[row]).await?;
    let row = allowed.pop().ok_or(Error::NotFound)?;
    if !row["read_at"].is_null() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let update = Map::from_iter([("read_at".into(), Utc::now().to_rfc3339().into())]);
    let expected = [("read_at".into(), Value::Null)];
    match repo
        .update(&state.ctx.db, id, update, &reach, &expected)
        .await?
    {
        Written::Saved(_) | Written::Stale => Ok(StatusCode::NO_CONTENT),
        Written::NotFound | Written::Outside => Err(Error::NotFound),
    }
}

fn inbox(state: &AppState) -> Result<&Notifications, Error> {
    state
        .active_admin
        .notifications
        .as_ref()
        .ok_or(Error::NotFound)
}

async fn visible_page(
    admin: &Admin,
    state: &AppState,
    unread: bool,
    mut skip: u64,
    limit: usize,
) -> Result<Vec<Value>, Error> {
    let repo = &inbox(state)?.repo;
    let query = notifications::query(notifications::active(&admin.pid, unread), BATCH);
    let mut offset = 0;
    let mut found = Vec::new();
    for _ in 0..MOST_BATCHES {
        let rows = repo.rows(&state.ctx.db, &query, offset, BATCH).await?;
        let raw_count = rows.len() as u64;
        for row in visible(admin, state, &rows).await? {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            found.push(row);
            if found.len() == limit {
                return Ok(found);
            }
        }
        if raw_count < BATCH {
            return Ok(found);
        }
        offset += raw_count;
    }
    Ok(found)
}

fn target<'a>(state: &AppState, row: &'a Value) -> Option<(&'a str, Id)> {
    let name = row["resource"].as_str()?;
    let resource =
        activeadmin_core::resource::relations::find(&state.active_admin.resources, name)?;
    Some((name, resource.stored_id(row["record_id"].as_str()?)?))
}

async fn visible(admin: &Admin, state: &AppState, notices: &[Value]) -> Result<Vec<Value>, Error> {
    let mut by_resource: HashMap<&str, HashSet<Id>> = HashMap::new();
    for (resource, id) in notices.iter().filter_map(|row| target(state, row)) {
        by_resource.entry(resource).or_default().insert(id);
    }
    let mut allowed = HashSet::new();
    for (key, ids) in by_resource {
        let Ok(resource) = admin.resource(state, key, Action::Read).await else {
            continue;
        };
        let reach = admin.rows(state, &resource).await;
        let limit = ids.len() as u64;
        let rows = resource
            .repo
            .pick(
                &state.ctx.db,
                Some(ids.into_iter().collect()),
                limit,
                &resource.live(&reach),
            )
            .await?;
        allowed.extend(
            rows.iter()
                .filter_map(|row| Some((key, resource.row_id(row)?))),
        );
    }
    Ok(notices
        .iter()
        .filter(|row| {
            (row["resource"].is_null() && row["record_id"].is_null())
                || target(state, row).is_some_and(|pair| allowed.contains(&pair))
        })
        .cloned()
        .collect())
}

fn present(state: &AppState, inbox: &dyn Repo, row: Value) -> Value {
    let record = target(state, &row).and_then(|(name, id)| {
        let resource =
            activeadmin_core::resource::relations::find(&state.active_admin.resources, name)?;
        Some(json!({ "resource": name, "id": resource.address(id) }))
    });
    json!({
        "id": inbox
            .read_id("id", &row)
            .map(|id| id.to_string()),
        "title": row["title"],
        "body": row["body"],
        "level": row["level"],
        "created_at": row["created_at"],
        "read": !row["read_at"].is_null(),
        "record": record,
    })
}
