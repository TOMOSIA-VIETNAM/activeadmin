//! Searching every resource at once.

use std::collections::HashMap;

use axum::{extract::Query, routing, Json, Router};
use futures_util::future::try_join_all;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, records, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{id::IdKind, resource::rich_text, Action, Kind, Resource};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/search", routing::get(search))
}

/// Most results shown for one resource; its own list has the rest.
const SHOWN: u64 = 5;

/// What matches `q`, by resource, among what this user may read. Resources
/// with nothing to show are left out.
pub(super) async fn search(
    admin: Admin,
    RequestState(state): RequestState,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Value>>, Error> {
    let text = params.get("q").map_or("", |q| q.trim());
    if text.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let searched = state
        .active_admin
        .resources
        .iter()
        .filter(|r| r.global_search);
    let found = try_join_all(searched.map(|r| within(&admin, &state, r, text))).await?;
    Ok(Json(found.into_iter().flatten().collect()))
}

/// What matches in one resource, if the user may search it and anything does.
async fn within(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    text: &str,
) -> Result<Option<Value>, Error> {
    if !admin.may(state, resource, Action::Read).await {
        return Ok(None);
    }
    // Only the columns this user sees are searched.
    let theirs = resource.for_user(&state.ctx, &admin.pid).await;
    let resource = &*admin.actor(state).with_through(theirs).await;
    if !resource.searches() {
        return Ok(None);
    }
    let reach = admin.rows(state, resource).await;
    let params = HashMap::from([("q".to_string(), text.to_string())]);
    let mut query = records::list_query(&admin.lang, resource, &params, reach.clone())?;
    // A search engine that fails takes away its own results, not the others'.
    let failed = match admin
        .actor(state)
        .through_query(resource, &mut query)
        .await
        .map_err(Error::from)
    {
        Ok(()) => None,
        Err(error @ Error::SearchUnavailable) => Some(error.reason(&admin.lang)),
        Err(error) => return Err(error),
    };
    // One over, to say there are more without counting them.
    let repo = &resource.repo;
    let mut rows = match failed {
        // Its search matches nothing until the engine has answered.
        Some(_) => Vec::new(),
        None => repo.rows(&state.ctx.db, &query, 0, SHOWN + 1).await?,
    };
    let more = rows.len() as u64 > SHOWN;
    rows.truncate(SHOWN as usize);

    // What was typed may be an id: that record comes first. `#` is part of a
    // string id.
    let typed = match resource.id_kind() {
        IdKind::Text => text,
        _ => text.trim_start_matches('#'),
    };
    if let Some(id) = resource.id(typed) {
        let live = resource.listed(resource.live(&reach));
        if let Some(row) = resource.repo.find(&state.ctx.db, id, &live).await? {
            rows.retain(|other| other["id"] != row["id"]);
            rows.insert(0, row);
            rows.truncate(SHOWN as usize);
        }
    }
    if rows.is_empty() && failed.is_none() {
        return Ok(None);
    }
    let routes = records::destinations(
        admin,
        state,
        resource,
        rows.iter().filter_map(|row| resource.row_id(row)).collect(),
    )
    .await?;
    let results: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut hit = json!({ "id": row["id"], "title": name_of(resource, row) });
            resource.conceal_row(&mut hit);
            if let Some(route) = resource.row_id(row).and_then(|id| routes.get(&id)) {
                hit["resource"] = (*route).into();
            }
            hit
        })
        .collect();
    let mut group = json!({
        "resource": resource.name,
        "label": admin.lang.messages.resource_label(resource),
        "results": results,
        "more": more,
    });
    if let Some(failed) = failed {
        group["error"] = failed.into();
    }
    Ok(Some(group))
}

/// What to call a record: its title column, else the first thing searched, if
/// that is shown on this record.
fn name_of(resource: &Resource, row: &Value) -> Option<String> {
    let searched = resource.fields.iter().find(|f| f.searchable);
    let column = resource
        .title
        .as_ref()
        .or_else(|| searched.map(|f| &f.key))
        .filter(|column| resource.shows(column, row))?;
    let formatted = resource
        .fields
        .iter()
        .any(|f| &f.key == column && f.kind == Kind::RichText);
    let name = match &row[column] {
        Value::Null => return None,
        Value::String(html) if formatted => rich_text::plain_text(html),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    Some(name).filter(|n| !n.trim().is_empty())
}
