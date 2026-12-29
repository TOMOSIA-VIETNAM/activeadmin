//! The roles page: who may do what, set from the panel.

use std::collections::HashSet;

use axum::{extract::Path, http::StatusCode, routing, Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::request_context::RequestState;
use activeadmin_core::{
    history,
    resource::{Role, Roles},
    Id, Rows,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/roles", routing::get(list).post(create))
        .route("/roles/{id}", routing::put(replace).delete(remove))
}

const ACTIONS: [&str; 4] = ["read", "create", "update", "delete"];

/// Only superadmins may set roles.
async fn guard(admin: &Admin, state: &AppState) -> Result<std::sync::Arc<Roles>, Error> {
    let roles = state.active_admin.roles.clone().ok_or(Error::NotFound)?;
    if roles.is_super(&state.ctx, &admin.pid).await {
        Ok(roles)
    } else {
        Err(Error::Forbidden)
    }
}

/// Whether the user may open the roles page.
pub(super) async fn manages(state: &AppState, pid: &str) -> bool {
    match &state.active_admin.roles {
        Some(roles) => roles.is_super(&state.ctx, pid).await,
        None => false,
    }
}

fn shown(role: &Role) -> Value {
    let permissions: Map<String, Value> = role
        .permissions
        .iter()
        .map(|(resource, grant)| {
            let sorted = |set: &HashSet<String>| {
                let mut all: Vec<_> = set.iter().cloned().collect();
                all.sort();
                all
            };
            (
                resource.clone(),
                json!({
                    "actions": sorted(&grant.actions),
                    "hidden": sorted(&grant.hidden),
                    "readonly": sorted(&grant.readonly),
                }),
            )
        })
        .collect();
    json!({
        "id": role.id,
        "name": role.name,
        "superadmin": role.superadmin,
        "permissions": permissions,
        "members": role.members,
    })
}

/// `GET`: the roles, and what the matrix is made of.
pub(super) async fn list(
    admin: Admin,
    RequestState(state): RequestState,
) -> Result<Json<Value>, Error> {
    let roles = guard(&admin, &state).await?;
    let messages = &admin.lang.messages;
    let resources: Vec<Value> = state
        .active_admin
        .resources
        .iter()
        .map(|r| {
            let fields: Vec<Value> = r
                .fields
                .iter()
                .map(|f| json!({ "key": f.key, "label": messages.field_label(r, f) }))
                .collect();
            json!({ "name": r.name, "label": messages.resource_label(r), "fields": fields })
        })
        .collect();
    let found = roles.all(&state.ctx).await?;
    Ok(Json(json!({
        "roles": found.iter().map(shown).collect::<Vec<_>>(),
        "resources": resources,
        // Until a superadmin has a member, everyone is one.
        "open": !found.iter().any(|r| r.superadmin && !r.members.is_empty()),
    })))
}

#[derive(Deserialize)]
pub(super) struct Input {
    #[serde(default)]
    name: String,
    #[serde(default)]
    superadmin: bool,
    #[serde(default)]
    permissions: Map<String, Value>,
    #[serde(default)]
    members: Vec<String>,
}

fn problem(admin: &Admin, field: &str, key: &str) -> Error {
    let message = admin.lang.messages.t(key, &[]);
    Error::Invalid(Map::from_iter([(field.to_string(), message.into())]))
}

/// What is kept, from what was sent: only resources, actions and fields that
/// exist.
fn clean(state: &AppState, input: &Input) -> Value {
    let mut permissions = Map::new();
    for resource in &state.active_admin.resources {
        let Some(sent) = input.permissions.get(&resource.name) else {
            continue;
        };
        let known: HashSet<&str> = resource.fields.iter().map(|f| f.key.as_str()).collect();
        let pick = |key: &str, allowed: &dyn Fn(&str) -> bool| -> Vec<String> {
            let mut all: Vec<String> = sent[key]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str())
                        .filter(|v| allowed(v))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            all.sort();
            all.dedup();
            all
        };
        let actions = pick("actions", &|a| ACTIONS.contains(&a));
        let hidden = pick("hidden", &|f| known.contains(f));
        let readonly = pick("readonly", &|f| known.contains(f));
        if !actions.is_empty() {
            permissions.insert(
                resource.name.clone(),
                json!({ "actions": actions, "hidden": hidden, "readonly": readonly }),
            );
        }
    }
    json!(permissions)
}

fn members(input: &Input) -> Vec<String> {
    let mut seen = HashSet::new();
    input
        .members
        .iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty() && seen.insert(m.clone()))
        .collect()
}

/// Refuse to leave no superadmin, if there was one: then no one could set
/// the roles again.
async fn keep_a_superadmin(
    admin: &Admin,
    state: &AppState,
    roles: &Roles,
    after: &[Role],
) -> Result<(), Error> {
    let before = roles.all(&state.ctx).await?;
    let had = before.iter().any(|r| r.superadmin && !r.members.is_empty());
    let has = after.iter().any(|r| r.superadmin && !r.members.is_empty());
    if had && !has {
        return Err(problem(admin, "superadmin", "roles.last_superadmin"));
    }
    Ok(())
}

async fn note(
    state: &AppState,
    admin: &Admin,
    id: Id,
    action: &str,
    changes: Option<Map<String, Value>>,
) {
    let Some(repo) = &state.active_admin.history else {
        return;
    };
    let event = history::Event {
        table: state
            .active_admin
            .roles
            .as_ref()
            .map_or_else(String::new, |r| r.repo.table()),
        id,
        action,
        user_pid: &admin.pid,
        changes,
    };
    if let Err(error) = history::record(&**repo, &state.ctx.db, event, None).await {
        tracing::error!(target: "loco_rs::station", %error, "couldn't write to the admin history");
    }
}

fn values(input: &Input, permissions: Value) -> Map<String, Value> {
    let mut row = Map::new();
    row.insert("name".into(), input.name.trim().into());
    row.insert("superadmin".into(), input.superadmin.into());
    row.insert("permissions".into(), permissions);
    row.insert("members".into(), json!(members(input)));
    row
}

/// `[before, after]` of what differs.
fn changes(before: Option<&Value>, after: &Map<String, Value>) -> Map<String, Value> {
    after
        .iter()
        .filter(|(key, value)| before.is_none_or(|b| &b[key.as_str()] != *value))
        .map(|(key, value)| {
            let was = before.map_or(Value::Null, |b| b[key.as_str()].clone());
            (key.clone(), json!([was, value]))
        })
        .collect()
}

/// What a role granted, for the history of its removal.
fn removed(before: &Value) -> Map<String, Value> {
    ["name", "superadmin", "permissions"]
        .into_iter()
        .map(|key| (key.into(), json!([before[key], Value::Null])))
        .collect()
}

/// A role as it would be with `row`, among `others`.
fn with(others: &[Role], row: &Map<String, Value>, id: Option<&Value>) -> Vec<Role> {
    let mut all: Vec<Role> = others
        .iter()
        .filter(|r| Some(&r.id) != id)
        .cloned()
        .collect();
    let mut made = Role::from_row(&Value::Object(row.clone()));
    made.id = id.cloned().unwrap_or(Value::Null);
    all.push(made);
    all
}

/// `POST`: a new role.
pub(super) async fn create(
    admin: Admin,
    RequestState(state): RequestState,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Value>), Error> {
    let roles = guard(&admin, &state).await?;
    if input.name.trim().is_empty() {
        return Err(problem(&admin, "name", "roles.name_blank"));
    }
    let row = values(&input, clean(&state, &input));
    let after = with(&roles.all(&state.ctx).await?, &row, None);
    keep_a_superadmin(&admin, &state, &roles, &after).await?;
    let made = roles
        .repo
        .create(&state.ctx.db, row.clone(), &Rows::All)
        .await?
        .ok_or(Error::Forbidden)?;
    roles.forget(&state.ctx);
    if let Some(id) = roles.repo.read_id("id", &made) {
        note(&state, &admin, id, "create", Some(changes(None, &row))).await;
    }
    Ok((StatusCode::CREATED, Json(made)))
}

/// `PUT`: change a role.
pub(super) async fn replace(
    admin: Admin,
    RequestState(state): RequestState,
    Path(id): Path<String>,
    Json(input): Json<Input>,
) -> Result<Json<Value>, Error> {
    let roles = guard(&admin, &state).await?;
    let id = roles
        .repo
        .id_kind("id")
        .and_then(|kind| kind.parse(&id))
        .ok_or(Error::NotFound)?;
    if input.name.trim().is_empty() {
        return Err(problem(&admin, "name", "roles.name_blank"));
    }
    let before = roles
        .repo
        .find(&state.ctx.db, id, &Rows::All)
        .await?
        .ok_or(Error::NotFound)?;
    let row = values(&input, clean(&state, &input));
    let after = with(&roles.all(&state.ctx).await?, &row, Some(&before["id"]));
    keep_a_superadmin(&admin, &state, &roles, &after).await?;
    let changed = changes(Some(&before), &row);
    roles
        .repo
        .update(&state.ctx.db, id, row, &Rows::All, &[])
        .await?;
    roles.forget(&state.ctx);
    if !changed.is_empty() {
        note(&state, &admin, id, "update", Some(changed)).await;
    }
    Ok(Json(json!({ "saved": true })))
}

/// `DELETE`: remove a role, unless it is the last that lets anyone set roles.
pub(super) async fn remove(
    admin: Admin,
    RequestState(state): RequestState,
    Path(id): Path<String>,
) -> Result<StatusCode, Error> {
    use sea_orm::TransactionTrait;
    let roles = guard(&admin, &state).await?;
    let id = roles
        .repo
        .id_kind("id")
        .and_then(|kind| kind.parse(&id))
        .ok_or(Error::NotFound)?;
    let before = roles
        .repo
        .find(&state.ctx.db, id, &Rows::All)
        .await?
        .ok_or(Error::NotFound)?;
    let others: Vec<Role> = roles
        .all(&state.ctx)
        .await?
        .iter()
        .filter(|r| r.id != before["id"])
        .cloned()
        .collect();
    keep_a_superadmin(&admin, &state, &roles, &others).await?;
    let transaction = state.ctx.db.begin().await?;
    roles.repo.delete(&transaction, id, &Rows::All).await?;
    transaction.commit().await?;
    roles.forget(&state.ctx);
    note(&state, &admin, id, "delete", Some(removed(&before))).await;
    Ok(StatusCode::NO_CONTENT)
}
