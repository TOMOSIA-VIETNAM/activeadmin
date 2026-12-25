//! Attaching existing child records from a parent's related list.

use activeadmin_core::id::{listed, Segment};
use std::borrow::Cow;

use axum::{
    extract::{Path, Query},
    http::{Method, StatusCode},
    routing, Json, Router,
};
use sea_orm::{
    sea_query::{Alias, Expr},
    Condition, ExprTrait,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    resource::relations::{label_of, typed_ids, AssocAction, HasMany},
    Action, Id, Kind, Resource,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/options",
            routing::get(options),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/members/{member}",
            routing::put(change).delete(change),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/members",
            routing::post(attach_many),
        )
}

#[derive(Deserialize)]
pub(super) struct Association {
    name: String,
    id: Segment,
    child: String,
    key: String,
}

impl Association {
    async fn editable<'a>(
        &self,
        admin: &'a Admin,
        state: &'a AppState,
        action: AssocAction,
    ) -> Result<(Id, Cow<'a, Resource>, HasMany), Error> {
        let parent = admin.resource(state, &self.name, Action::Read).await?;
        let association = parent
            .has_many
            .iter()
            .find(|relation| {
                relation.attachable && relation.resource == self.child && relation.key == self.key
            })
            .ok_or(Error::NotFound)?
            .clone();
        if !association
            .permits(&state.ctx, &admin.pid, AssocAction::View)
            .await
        {
            return Err(Error::NotFound);
        }
        if !association.permits(&state.ctx, &admin.pid, action).await {
            return Err(Error::NotAllowed);
        }
        let (parent_id, _) = admin.live_record(state, &parent, &self.id).await?;
        let child = admin.resource(state, &self.child, Action::Read).await?;
        if !admin.may(state, &child, Action::Update).await
            || !child
                .fields
                .iter()
                .any(|field| field.key == self.key && field.writable())
        {
            return Err(Error::NotAllowed);
        }
        Ok((parent_id, child, association))
    }
}

#[derive(Deserialize)]
pub(super) struct Search {
    q: Option<String>,
    ids: Option<String>,
    /// How many to offer, in steps of a page; a longer list is asked for again.
    limit: Option<u64>,
}

/// Most records offered at once, and attached in one go.
const MOST: u64 = 500;
const PAGE: u64 = 50;

pub(super) async fn options(
    admin: Admin,
    RequestState(state): RequestState,
    Path(relation): Path<Association>,
    Query(search): Query<Search>,
) -> Result<Json<Value>, Error> {
    let limit = search.limit.unwrap_or(PAGE).clamp(1, MOST);
    let (parent, child, _) = relation
        .editable(&admin, &state, AssocAction::Attach)
        .await?;
    let rows = admin.rows(&state, &child).await;
    let key = Alias::new(&relation.key);
    let not_here = Condition::any()
        .add(Expr::col(key.clone()).is_null())
        .add(Expr::col(key).ne(parent));
    let offered = child.listed(child.live(&rows)).and(not_here);
    let field = child
        .fields
        .iter()
        .find(|field| field.key == relation.key)
        .ok_or(Error::NotFound)?;
    let title = child
        .title
        .as_deref()
        .filter(|key| {
            child.fields.iter().any(|field| {
                field.key == *key
                    && field.stored()
                    && field.show_when.is_none()
                    && !matches!(field.kind, Kind::Hidden | Kind::Password)
            })
        })
        .unwrap_or("id");
    let db = &state.ctx.db;
    let mut matches = if let Some(ids) = search.ids {
        let ids = listed(&ids)
            .take(limit as usize)
            .filter_map(|id| child.id(&id))
            .collect();
        child.repo.pick(db, Some(ids), limit, &offered).await?
    } else {
        let text = search.q.as_deref().unwrap_or_default().trim();
        child
            .repo
            .matching(
                db,
                title,
                text,
                &typed_ids(&child, text),
                limit + 1,
                &offered,
            )
            .await?
    };
    let more = matches.len() as u64 > limit;
    matches.truncate(limit as usize);
    let mut choices = Vec::new();
    for row in matches {
        if child
            .allows_record(&state.ctx, &admin.pid, Action::Update, &row)
            .await
            && child
                .locked(&row)
                .iter()
                .all(|locked| locked.key != field.key)
            && field.show_when.as_ref().is_none_or(|when| when.holds(&row))
        {
            let label = label_of(&child, &row, title, true);
            let mut choice = json!({ "id": row["id"], "label": label });
            child.conceal_row(&mut choice);
            choices.push(choice);
        }
    }
    Ok(Json(json!({ "choices": choices, "more": more })))
}

pub(super) async fn change(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, child, key, member)): Path<(String, Segment, String, String, Segment)>,
    method: Method,
) -> Result<StatusCode, Error> {
    let relation = Association {
        name,
        id,
        child,
        key,
    };
    let action = if method == Method::PUT {
        AssocAction::Attach
    } else {
        AssocAction::Detach
    };
    let (parent, _, association) = relation.editable(&admin, &state, action).await?;
    admin
        .actor(&state)
        .change_links(
            &association,
            &[member.to_string()],
            parent,
            method == Method::PUT,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct Members {
    ids: Vec<String>,
}

/// Attach several records at once: all of them, or none.
pub(super) async fn attach_many(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, child, key)): Path<(String, Segment, String, String)>,
    Json(members): Json<Members>,
) -> Result<StatusCode, Error> {
    let mut ids = Vec::new();
    for id in members.ids {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() || ids.len() as u64 > MOST {
        return Err(Error::BadSelection);
    }
    let relation = Association {
        name,
        id,
        child,
        key,
    };
    let (parent, _, association) = relation
        .editable(&admin, &state, AssocAction::Attach)
        .await?;
    admin
        .actor(&state)
        .change_links(&association, &ids, parent, true)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
