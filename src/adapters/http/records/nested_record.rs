//! Existing records addressed through their parent's has_many relation.

use std::borrow::Cow;

use axum::{
    extract::{Path, Query},
    http::Method,
    Json,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{list::related_owner, show, write::saved};
use crate::adapters::http::{auth::Admin, error::Error, request_context::RequestState, AppState};
use activeadmin_core::resource::{relations, Write};
use activeadmin_core::{id::Segment, Id, Resource};

#[derive(Deserialize)]
pub(in crate::adapters::http) struct Address {
    parent: String,
    owner: Segment,
    child: String,
    id: Segment,
}

impl Address {
    async fn resolve<'a>(
        &self,
        admin: &'a Admin,
        state: &'a AppState,
    ) -> Result<(Cow<'a, Resource>, &'a str, Id), Error> {
        let declared = relations::find(&state.active_admin.resources, &self.child)
            .and_then(|child| child.nested_in.as_ref())
            .filter(|nested| nested.resource == self.parent)
            .ok_or(Error::NotFound)?;
        let (child, owner) = related_owner(
            admin,
            state,
            &self.parent,
            &self.owner,
            &self.child,
            &declared.key,
        )
        .await?;
        Ok((child, &declared.key, owner))
    }
}

pub(in crate::adapters::http) async fn show_nested(
    admin: Admin,
    RequestState(state): RequestState,
    Path(address): Path<Address>,
    Query(options): Query<show::ShowOptions>,
) -> Result<Json<Value>, Error> {
    let (resource, key, owner) = address.resolve(&admin, &state).await?;
    let id = resource.id(&address.id).ok_or(Error::NotFound)?;
    let rows = admin
        .rows(&state, &resource)
        .await
        .and(relations::children_of(key, owner));
    let row = resource
        .repo
        .find(&state.ctx.db, id, &rows)
        .await?
        .ok_or(Error::NotFound)?;
    show::render(&admin, &state, &resource, id, row, options).await
}

pub(in crate::adapters::http) async fn update_nested(
    admin: Admin,
    RequestState(state): RequestState,
    Path(address): Path<Address>,
    method: Method,
    Json(mut input): Json<Map<String, Value>>,
) -> Result<Json<Value>, Error> {
    let (resource, key, owner) = address.resolve(&admin, &state).await?;
    resource.reveal_input(&state.active_admin.resources, &mut input);
    let write = if method == Method::PUT {
        Write::Replace
    } else {
        Write::Patch
    };
    let row = admin
        .actor(&state)
        .update_nested(&address.child, &address.id, &input, write, (key, owner))
        .await?;
    saved(&admin, &state, &address.child, row).await
}
