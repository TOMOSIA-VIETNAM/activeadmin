//! The table of records linked through a many-to-many field.

use activeadmin_core::id::{listed, Segment};
use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    http::StatusCode,
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    resource::relations::{self, Wanted},
    write::PivotWrite,
    Id,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/resources/{name}/{id}/many_to_many/{key}",
            routing::get(page),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}/options",
            routing::get(options),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}/members",
            routing::post(attach),
        )
        .route(
            "/resources/{name}/{id}/many_to_many/{key}/members/{target}",
            routing::patch(edit).delete(detach),
        )
}

pub(super) async fn page(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, key)): Path<(String, Segment, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let actor = admin.actor(&state);
    let pivot = actor.pivot(&name, &key, &id, false).await?;
    let table = pivot.field.link.as_ref().ok_or(Error::NotFound)?;
    let resource = &pivot.other;
    let mut query = resource.query(&params);
    query.sort = vec![("id".into(), true)];
    query.order_values.clear();
    query.rows = actor
        .pivot_rows(&pivot, false)
        .await?
        .and(pivot.membership(true)?);
    if let Some(text) = params
        .get("q")
        .map(|s| s.trim())
        .filter(|text| !text.is_empty())
    {
        if pivot.named {
            query.search = Some((text.to_owned(), vec![pivot.target.display.clone()]));
        } else {
            let typed = relations::typed_ids(resource, text);
            query.search = None;
            query.search_also.clear();
            query.rows = query.rows.and(resource.repo.ids_condition(&typed));
        }
    }
    let db = &state.ctx.db;
    let (rows, total) = resource.repo.list(db, &query).await?;
    let ids = rows
        .iter()
        .filter_map(|row| resource.row_id(row))
        .collect::<Vec<_>>();
    let mut attributes = table.0.attributes(db, pivot.owner_id, &ids).await?;
    let model = pivot
        .field
        .pivot_resource(&pivot.owner)
        .ok_or(Error::NotFound)?;
    let rows = rows
        .iter()
        .filter_map(|row| {
            let mut values = model.present(attributes.remove(&resource.row_id(row)?)?);
            let declared = values.as_object_mut()?;
            declared.retain(|key, _| model.fields.iter().any(|field| field.key == *key));
            let label = relations::label_of(resource, row, &pivot.target.display, pivot.named);
            let mut shown = json!({ "id": row["id"], "label": label, "pivot": values });
            pivot.other.conceal_row(&mut shown);
            Some(shown)
        })
        .collect::<Vec<_>>();
    let fields = model
        .fields
        .iter()
        .map(|field| admin.lang.messages.field(&pivot.owner, field))
        .collect::<Vec<_>>();
    let total_pages = total.div_ceil(query.per_page).max(1);
    Ok(Json(json!({
        "rows": rows, "total": total, "page": query.page, "total_pages": total_pages,
        "more": query.page < total_pages, "fields": fields, "editable": actor.may_edit_pivot(&pivot).await,
    })))
}

#[derive(Deserialize)]
pub(super) struct Search {
    q: Option<String>,
    ids: Option<String>,
}

pub(super) async fn options(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, key)): Path<(String, Segment, String)>,
    Query(search): Query<Search>,
) -> Result<Json<Vec<Value>>, Error> {
    let actor = admin.actor(&state);
    let pivot = actor.pivot(&name, &key, &id, true).await?;
    let reach = actor
        .pivot_rows(&pivot, true)
        .await?
        .and(pivot.membership(false)?);
    let wanted = match search.ids {
        Some(ids) => Wanted::These(
            listed(&ids)
                .take(relations::MAX_NAMED)
                .filter_map(|id| pivot.other.id(&id))
                .collect(),
        ),
        None => Wanted::Matching(search.q.unwrap_or_default().trim().to_owned(), None),
    };
    let mut choices = relations::choices(
        &state.ctx.db,
        &state.active_admin.resources,
        &pivot.target,
        pivot.named,
        &reach,
        wanted,
    )
    .await?;
    for choice in &mut choices {
        pivot.other.conceal_row(choice);
    }
    Ok(Json(choices))
}

#[derive(Deserialize)]
pub(super) struct Attachment {
    id: Id,
    #[serde(default)]
    values: Map<String, Value>,
}

pub(super) async fn attach(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, key)): Path<(String, Segment, String)>,
    Json(mut body): Json<Value>,
) -> Result<StatusCode, Error> {
    let actor = admin.actor(&state);
    let pivot = actor.pivot(&name, &key, &id, true).await?;
    if let Some(target) = body.get_mut("id") {
        pivot.other.reveal_ids(std::slice::from_mut(target));
    }
    let input: Attachment = serde_json::from_value(body).map_err(|_| Error::BadSelection)?;
    let target = pivot.other.cast(input.id).ok_or(Error::BadSelection)?;
    actor
        .change_pivot(
            &pivot,
            &pivot.other.address(target),
            PivotWrite::Attach(input.values),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn edit(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, key, target)): Path<(String, Segment, String, Segment)>,
    Json(input): Json<Map<String, Value>>,
) -> Result<StatusCode, Error> {
    let actor = admin.actor(&state);
    let pivot = actor.pivot(&name, &key, &id, true).await?;
    actor
        .change_pivot(&pivot, &target, PivotWrite::Edit(input))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn detach(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, key, target)): Path<(String, Segment, String, Segment)>,
) -> Result<StatusCode, Error> {
    let actor = admin.actor(&state);
    let pivot = actor.pivot(&name, &key, &id, true).await?;
    actor
        .change_pivot(&pivot, &target, PivotWrite::Detach)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
