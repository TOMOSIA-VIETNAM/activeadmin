//! Saved views of a list: lists, creates, renames, shares and deletes them.

use axum::{extract::Path, http::StatusCode, routing, Json, Router};
use sea_orm::TransactionTrait;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    repo::Repo,
    views::{self, MAX_NAME, MAX_QUERY},
    Action, Id, Rows,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}/views", routing::get(list).post(create))
        .route(
            "/resources/{name}/views/{id}",
            routing::patch(modify).delete(remove),
        )
}

#[derive(Deserialize)]
pub(super) struct Sent {
    name: Option<String>,
    shared: Option<bool>,
    query: Option<String>,
    columns: Option<Value>,
}

fn repo(state: &AppState) -> Result<&dyn Repo, Error> {
    state
        .active_admin
        .saved_views
        .as_deref()
        .ok_or(Error::NotFound)
}

fn invalid(admin: &Admin, field: &str, key: &str) -> Error {
    Error::Invalid(Map::from_iter([(
        field.to_string(),
        admin.lang.messages.t(key, &[]).into(),
    )]))
}

/// The name, if it's one.
fn named(admin: &Admin, name: Option<String>) -> Result<String, Error> {
    let name = name.map(|n| n.trim().to_string()).unwrap_or_default();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(invalid(admin, "name", "errors.view_name"));
    }
    Ok(name)
}

pub(super) async fn list(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
) -> Result<Json<Value>, Error> {
    let repo = repo(&state)?;
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let found = views::of(repo, &state.ctx.db, &resource.name, &admin.pid).await?;
    let shown: Vec<Value> = found.iter().map(|v| views::shown(v, &admin.pid)).collect();
    Ok(Json(json!({ "views": shown })))
}

pub(super) async fn create(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(sent): Json<Sent>,
) -> Result<(StatusCode, Json<Value>), Error> {
    let repo = repo(&state)?;
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let view_name = named(&admin, sent.name)?;
    let query = sent.query.unwrap_or_default();
    if query.len() > MAX_QUERY {
        return Err(invalid(&admin, "query", "errors.view_query"));
    }
    let shared = sent.shared.unwrap_or(false);
    // Everyone who reads sees a shared view, so those who may only look can't
    // make one.
    if shared && !admin.may(&state, resource, Action::Update).await {
        return Err(Error::NotAllowed);
    }
    let columns = sent.columns.filter(Value::is_object).unwrap_or(Value::Null);
    let row = views::row(
        &resource.name,
        &admin.pid,
        &view_name,
        shared,
        &query,
        &columns,
    );
    let made = repo
        .create(&state.ctx.db, row, &Rows::All)
        .await?
        .ok_or(Error::NotFound)?;
    Ok((StatusCode::CREATED, Json(views::shown(&made, &admin.pid))))
}

/// The view `id` of `name`, if it's the user's own.
async fn own(admin: &Admin, state: &AppState, name: &str, id: &str) -> Result<(Id, Value), Error> {
    let repo = repo(state)?;
    let resource = &*admin.resource(state, name, Action::Read).await?;
    let id = repo
        .id_kind("id")
        .and_then(|kind| kind.parse(id))
        .ok_or(Error::NotFound)?;
    let view = views::find(repo, &state.ctx.db, &resource.name, id)
        .await?
        .ok_or(Error::NotFound)?;
    // What isn't shared isn't there to anyone else.
    if view["owner_pid"] != admin.pid {
        return Err(if view["shared"] == true {
            Error::RecordNotAllowed
        } else {
            Error::NotFound
        });
    }
    Ok((id, view))
}

pub(super) async fn modify(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, String)>,
    Json(sent): Json<Sent>,
) -> Result<Json<Value>, Error> {
    let (id, _) = own(&admin, &state, &name, &id).await?;
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let mut changes = Map::new();
    if sent.name.is_some() {
        changes.insert("name".into(), named(&admin, sent.name)?.into());
    }
    if let Some(shared) = sent.shared {
        if shared && !admin.may(&state, resource, Action::Update).await {
            return Err(Error::NotAllowed);
        }
        changes.insert("shared".into(), shared.into());
    }
    if let Some(query) = sent.query {
        if query.len() > MAX_QUERY {
            return Err(invalid(&admin, "query", "errors.view_query"));
        }
        changes.insert("query".into(), query.into());
    }
    if let Some(columns) = sent.columns {
        changes.insert(
            "columns".into(),
            if columns.is_object() {
                columns
            } else {
                Value::Null
            },
        );
    }
    let repo = repo(&state)?;
    let saved = repo
        .update(&state.ctx.db, id, changes, &Rows::All, &[])
        .await?;
    match saved {
        activeadmin_core::repo::Written::Saved(view) => Ok(Json(views::shown(&view, &admin.pid))),
        _ => Err(Error::NotFound),
    }
}

pub(super) async fn remove(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, String)>,
) -> Result<StatusCode, Error> {
    let (id, _) = own(&admin, &state, &name, &id).await?;
    let transaction = state.ctx.db.begin().await?;
    let gone = repo(&state)?.delete(&transaction, id, &Rows::All).await?;
    transaction.commit().await?;
    if gone {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Error::NotFound)
    }
}
