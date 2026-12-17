//! Attaching existing child records from a parent's related list.

use std::borrow::Cow;

use axum::{
    extract::{Path, Query, State},
    http::{Method, StatusCode},
    Json,
};
use sea_orm::{
    sea_query::{Alias, Expr},
    Condition, ExprTrait,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, StationState};
use crate::{Action, Id, Kind, Resource};

#[derive(Deserialize)]
pub(super) struct Association {
    name: String,
    id: String,
    child: String,
    key: String,
}

impl Association {
    async fn editable<'a>(
        &self,
        admin: &'a Admin,
        state: &'a StationState,
    ) -> Result<(Id, Cow<'a, Resource>), Error> {
        let parent = admin.resource(state, &self.name, Action::Read).await?;
        if !parent.has_many.iter().any(|relation| {
            relation.attachable && relation.resource == self.child && relation.key == self.key
        }) {
            return Err(Error::NotFound);
        }
        let parent_id = parent.id(&self.id).ok_or(Error::NotFound)?;
        let rows = admin.rows(state, &parent).await;
        parent
            .repo
            .find(&state.ctx.db, parent_id, &parent.live(&rows))
            .await?
            .ok_or(Error::NotFound)?;
        let child = admin.resource(state, &self.child, Action::Read).await?;
        if !admin.may(state, &child, Action::Update).await
            || !child
                .fields
                .iter()
                .any(|field| field.key == self.key && field.writable())
        {
            return Err(Error::NotAllowed);
        }
        Ok((parent_id, child))
    }
}

#[derive(Deserialize)]
pub(super) struct Search {
    q: Option<String>,
    ids: Option<String>,
}

pub(super) async fn options(
    admin: Admin,
    State(state): State<StationState>,
    Path(relation): Path<Association>,
    Query(search): Query<Search>,
) -> Result<Json<Vec<Value>>, Error> {
    const LIMIT: u64 = 50;
    let (parent, child) = relation.editable(&admin, &state).await?;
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
    let matches = if let Some(ids) = search.ids {
        let ids = ids
            .split(',')
            .take(LIMIT as usize)
            .filter_map(|id| child.id(id))
            .collect();
        child.repo.pick(db, Some(ids), LIMIT, &offered).await?
    } else {
        let text = search.q.as_deref().unwrap_or_default().trim();
        child
            .repo
            .matching(db, title, text, LIMIT, &offered)
            .await?
    };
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
            choices.push(json!({ "id": row["id"], "label": row[title] }));
        }
    }
    Ok(Json(choices))
}

pub(super) async fn change(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id, child, key, member)): Path<(String, String, String, String, String)>,
    method: Method,
) -> Result<StatusCode, Error> {
    let relation = Association {
        name,
        id,
        child,
        key,
    };
    let (parent, _) = relation.editable(&admin, &state).await?;
    admin
        .actor(&state)
        .change_link(
            &relation.child,
            &member,
            &relation.key,
            parent,
            method == Method::PUT,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
