//! CRUD on the rows of a resource.

use std::{borrow::Cow, collections::HashMap};

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, dashboard, error::Error, locale::Lang, totals, StationState};
use crate::{
    resource::{
        relations::{self, Wanted},
        Write,
    },
    Action, Id, Kind, Resource, ResourceCardContext, Rows, View,
};

type Input = Json<Map<String, Value>>;

pub(super) async fn list(
    admin: Admin,
    State(state): State<StationState>,
    Path(name): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    if resource.singleton {
        return Err(Error::NotFound);
    }
    let rows = admin.rows(&state, resource).await;
    let query = list_query(&admin.lang, resource, &params, rows)?;
    let show_cards = params.get("cards").is_some_and(|value| value == "1");
    let summary_fields = summaries_requested(resource, &params, None);
    page_of(&admin, &state, resource, query, show_cards, &summary_fields).await
}

/// The rows of `child` that point at record `id` of `name`.
pub(super) async fn related(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id, child, key)): Path<(String, String, String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let (child, query) = related_query(&admin, &state, &name, &id, &child, &key, &params).await?;
    let summary_fields = summaries_requested(&child, &params, Some(&key));
    page_of(&admin, &state, &child, query, false, &summary_fields).await
}

pub(super) async fn related_one(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id, child, key)): Path<(String, String, String, String)>,
) -> Result<Json<Value>, Error> {
    let parent = admin.resource(&state, &name, Action::Read).await?;
    if !parent
        .has_one
        .iter()
        .any(|link| link.resource == child && link.key == key)
    {
        return Err(Error::NotFound);
    }
    let id = parent.id(&id).ok_or(Error::NotFound)?;
    let reach = admin.rows(&state, &parent).await;
    let owner = parent
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    if parent.trashed(&owner) {
        return Err(Error::NotFound);
    }
    let resource = admin.resource(&state, &child, Action::Read).await?;
    let field = resource
        .fields
        .iter()
        .find(|field| field.key == key)
        .ok_or(Error::NotFound)?;
    let restrict = (key.clone(), crate::repo::Filter::Equals(id.into()));
    let reach = admin.rows(&state, &resource).await;
    let mut query = resource.first_of(resource.live(&reach));
    query.filters.push(restrict.clone());
    let row = resource.repo.rows(&state.ctx.db, &query, 0, 1).await?.pop();
    if let Some(row) = row {
        let id = Id::from_json(&row["id"]).ok_or(Error::NotFound)?;
        let Json(record) = show(
            admin,
            State(state),
            Path((child, id.to_string())),
            Query(ShowOptions { cards: None }),
        )
        .await?;
        return Ok(Json(json!({ "record": record, "can_create": false })));
    }

    let can_write = if admin.may(&state, &resource, Action::Create).await {
        let writable = admin.resource(&state, &child, Action::Create).await?;
        writable
            .fields
            .iter()
            .any(|candidate| candidate.key == field.key && candidate.writable())
    } else {
        false
    };
    let can_create = if can_write {
        let mut occupied = resource.everything();
        occupied.filters.push(restrict);
        resource.repo.count(&state.ctx.db, &occupied).await? == 0
    } else {
        false
    };
    Ok(Json(json!({ "record": null, "can_create": can_create })))
}

pub(super) async fn distribution(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, field)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    if resource.singleton {
        return Err(Error::NotFound);
    }
    let rows = admin.rows(&state, &resource).await;
    let query = list_query(&admin.lang, &resource, &params, rows)?;
    let scope = params.get("scope").map(String::as_str);
    distribution_of(&admin, &state, &resource, query, &field, scope, None).await
}

pub(super) async fn related_distribution(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id, child, key, field)): Path<(String, String, String, String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let (child, query) = related_query(&admin, &state, &name, &id, &child, &key, &params).await?;
    let scope = params.get("scope").map(String::as_str);
    distribution_of(&admin, &state, &child, query, &field, scope, Some(&key)).await
}

async fn distribution_of(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    mut query: crate::repo::Query,
    field: &str,
    scope: Option<&str>,
    except: Option<&str>,
) -> Result<Json<Value>, Error> {
    const LIMIT: usize = 20;
    let field = resource
        .distribution_field(field, scope, except)
        .ok_or(Error::NotFound)?;
    admin
        .actor(state)
        .through_query(resource, &mut query)
        .await?;
    let values = resource
        .repo
        .distribution(&state.ctx.db, &query, &field.key, LIMIT as u64 + 1)
        .await?;
    let more = values.len() > LIMIT;
    let values: Vec<_> = values
        .into_iter()
        .take(LIMIT)
        .map(|(value, count)| json!({ "value": value, "count": count }))
        .collect();
    Ok(Json(json!({ "values": values, "more": more })))
}

async fn related_query<'a>(
    admin: &'a Admin,
    state: &'a StationState,
    name: &str,
    id: &str,
    child: &str,
    key: &str,
    params: &HashMap<String, String>,
) -> Result<(Cow<'a, Resource>, crate::repo::Query), Error> {
    let parent = admin.resource(state, name, Action::Read).await?;
    if !parent
        .has_many
        .iter()
        .any(|m| m.resource == child && m.key == key)
    {
        return Err(Error::NotFound);
    }
    let id = parent.id(id).ok_or(Error::NotFound)?;
    let child = admin.resource(state, child, Action::Read).await?;
    // Listing by a field the user can't see would give its values away.
    if !child.fields.iter().any(|f| f.key == key) {
        return Err(Error::NotFound);
    }
    let reach = admin.rows(state, &parent).await;
    parent
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    let rows = admin.rows(state, &child).await;
    let mut query = list_query(&admin.lang, &child, params, rows)?;
    query
        .filters
        .push((key.to_string(), crate::repo::Filter::Equals(id.into())));
    Ok((child, query))
}

pub(super) async fn nested_rows(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id, child, key)): Path<(String, String, String, String)>,
) -> Result<Json<Value>, Error> {
    let parent = admin.resource(&state, &name, Action::Read).await?;
    let options = parent
        .has_many
        .iter()
        .find(|relation| relation.resource == child && relation.key == key)
        .and_then(|relation| relation.nested)
        .ok_or(Error::NotFound)?;
    let (resource, mut query) =
        related_query(&admin, &state, &name, &id, &child, &key, &HashMap::new()).await?;
    admin
        .actor(&state)
        .through_query(&resource, &mut query)
        .await?;
    let mut rows = resource
        .repo
        .rows(&state.ctx.db, &query, 0, u64::from(options.limit) + 1)
        .await?;
    let more = rows.len() > usize::from(options.limit);
    rows.truncate(usize::from(options.limit));
    let can = allowed(&admin, &state, &resource, &rows).await;
    relations::load_links_for(&state.ctx.db, &resource, &mut rows, false).await?;
    add_labels(&admin, &state, &resource, &mut rows).await?;
    admin
        .actor(&state)
        .load_through(&resource, &mut rows)
        .await?;
    let mut rows = rows
        .into_iter()
        .map(|row| present(&resource, row, View::Show))
        .collect::<Vec<_>>();
    for (row, can) in rows.iter_mut().zip(can) {
        row["_can"] = can;
    }
    super::locks::mark(&admin, &state, &resource, &mut rows).await?;
    Ok(Json(json!({ "rows": rows, "more": more })))
}

/// What a list page asks for: page, search, sorting, filters and scope.
pub(super) fn list_query(
    lang: &Lang,
    resource: &Resource,
    params: &HashMap<String, String>,
    rows: Rows,
) -> Result<crate::repo::Query, Error> {
    let mut query = resource.query(params);
    // The trash shows all there is, to find what was deleted.
    let trashed = params.get("trashed").is_some_and(|t| t == "1");
    query.rows = if trashed { rows } else { resource.listed(rows) };
    query.filters = resource
        .filters(params, &lang.messages)
        .map_err(Error::Invalid)?;
    // The list, or its trash.
    match resource.in_trash(trashed) {
        Some(condition) => query
            .filters
            .push((String::new(), crate::repo::Filter::Matches(condition))),
        None if trashed => return Err(Error::NotFound),
        None => {}
    }
    if let Some(key) = params.get("scope").filter(|s| !s.is_empty()) {
        // Like a bad filter: never show every row as if it were the scope.
        query.scope = Some(resource.condition_of(key).ok_or(Error::NotFound)?);
    }
    Ok(query)
}

async fn page_of(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    mut query: crate::repo::Query,
    show_cards: bool,
    summary_fields: &[(&str, crate::Summary)],
) -> Result<Json<Value>, Error> {
    query
        .order_values
        .extend(totals::orders(admin, state, resource, &query.sort).await?);
    admin
        .actor(state)
        .through_query(resource, &mut query)
        .await?;
    let counts = if resource.count_scopes {
        Some(scope_counts(state, resource, &mut query).await?)
    } else {
        None
    };
    let (page, per_page) = (query.page, query.per_page);
    // A countless list asks for one row over, to know if there's a next page.
    let (mut rows, total, more) = if resource.countless {
        let offset = (page - 1).saturating_mul(per_page);
        let repo = &resource.repo;
        let mut rows = repo
            .rows(&state.ctx.db, &query, offset, per_page + 1)
            .await?;
        let more = rows.len() as u64 > per_page;
        rows.truncate(per_page as usize);
        (rows, None, more)
    } else {
        let (rows, total) = resource.repo.list(&state.ctx.db, &query).await?;
        (rows, Some(total), page < total.div_ceil(per_page))
    };
    let summaries = if summary_fields.is_empty() {
        None
    } else {
        let ids: Vec<_> = rows
            .iter()
            .filter_map(|row| crate::Id::from_json(&row["id"]))
            .collect();
        let page = resource
            .repo
            .summaries(&state.ctx.db, &query, summary_fields, Some(&ids))
            .await?;
        let all = resource
            .repo
            .summaries(&state.ctx.db, &query, summary_fields, None)
            .await?;
        let mut figures = serde_json::Map::new();
        for ((&(key, measure), page), all) in summary_fields.iter().zip(page).zip(all) {
            let field = figures.entry(key).or_insert_with(|| json!({}));
            field[measure.key()] = json!({ "page": page, "all": all });
        }
        Some(figures)
    };
    let allowed = allowed(admin, state, resource, &rows).await;
    relations::load_links(&state.ctx.db, resource, &mut rows).await?;
    add_labels(admin, state, resource, &mut rows).await?;
    totals::add(admin, state, resource, &mut rows).await?;
    admin.actor(state).load_through(resource, &mut rows).await?;
    let mut rows: Vec<_> = rows
        .into_iter()
        .map(|row| present(resource, row, View::Index))
        .collect();
    for (row, can) in rows.iter_mut().zip(allowed) {
        row["_can"] = can;
    }
    super::locks::mark(admin, state, resource, &mut rows).await?;
    let mut body = json!({
        "rows": rows,
        "total": total,
        "page": page,
        "total_pages": total.map(|total| total.div_ceil(per_page).max(1)),
        "more": more,
    });
    if let Some(summaries) = summaries {
        body["summaries"] = summaries.into();
    }
    if let Some(counts) = counts {
        body["scope_counts"] = counts.into();
    }
    if show_cards && !resource.cards.is_empty() {
        let context = ResourceCardContext::index(state.ctx.db.clone(), resource, query, total);
        let cards = dashboard::on_resource(admin, state, resource, View::Index, context).await;
        body["cards"] = cards.into();
    }
    Ok(Json(body))
}

fn summaries_requested<'a>(
    resource: &'a Resource,
    params: &HashMap<String, String>,
    except: Option<&str>,
) -> Vec<(&'a str, crate::Summary)> {
    if params.get("summaries").is_some_and(|value| value == "1") {
        resource.summary_fields(params.get("scope").map(String::as_str), except)
    } else {
        Vec::new()
    }
}

/// How many rows each tab would show, with the rest of `query` as it is. "All"
/// goes by the empty key.
async fn scope_counts(
    state: &StationState,
    resource: &Resource,
    query: &mut crate::repo::Query,
) -> Result<serde_json::Map<String, Value>, Error> {
    let chosen = query.scope.take();
    let mut counts = serde_json::Map::new();
    let all = (!resource.without_all).then_some("");
    let keys = resource.scopes.iter().map(|s| s.key.as_str());
    for key in all.into_iter().chain(keys) {
        query.scope = resource.condition_of(key);
        let count = resource.repo.count(&state.ctx.db, query).await?;
        counts.insert(key.to_string(), count.into());
    }
    query.scope = chosen;
    Ok(counts)
}

/// What this user may do with each record, if the resource judges them one by
/// one; else nothing, and what they may do with the resource holds for all.
async fn allowed(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    records: &[Value],
) -> Vec<Value> {
    if !resource.judges_records() {
        return Vec::new();
    }
    let update = admin.may(state, resource, Action::Update).await;
    let delete = admin.may(state, resource, Action::Delete).await;
    let mut actions = Vec::new();
    for action in &resource.actions {
        if !action.standalone
            && admin.may(state, resource, action.requires).await
            && action.allows(&state.ctx, &admin.pid).await
        {
            actions.push(action);
        }
    }
    let mut allowed = Vec::new();
    for record in records {
        let may = |action| resource.allows_record(&state.ctx, &admin.pid, action, record);
        let trashed = resource.trashed(record);
        let mut runs = Vec::new();
        for action in &actions {
            if !trashed && action.applies_to(record) && may(action.requires).await {
                runs.push(&action.key);
            }
        }
        let edit = update && may(Action::Update).await;
        let mut can = json!({
            "update": edit && !trashed,
            "delete": delete && may(Action::Delete).await,
            "actions": runs,
        });
        if trashed {
            can["restore"] = edit.into();
        }
        allowed.push(can);
    }
    allowed
}

/// Cut a row down to what the resource shows on `view`, keeping its labels.
pub(super) fn present(resource: &Resource, mut row: Value, view: View) -> Value {
    let labels = row.as_object_mut().and_then(|r| r.remove("_labels"));
    // Formatting reads the whole record, as it was.
    let mut shown = resource.present(row.clone());
    if let Some(fields) = shown.as_object_mut() {
        resource.add_formatted(view, &row, fields);
        if view == View::Index {
            for field in resource
                .fields
                .iter()
                .filter(|field| field.kind == crate::Kind::Hidden)
            {
                fields.remove(&field.key);
            }
        }
    }
    if let Some(Value::Object(mut labels)) = labels {
        for field in resource
            .fields
            .iter()
            .filter(|field| field.only_on_preview())
        {
            labels.remove(&field.key);
        }
        shown["_labels"] = labels.into();
    }
    if view == View::Show {
        let holding: Vec<String> = resource
            .callouts
            .iter()
            .filter(|c| c.on_record() && c.applies_to(&row))
            .map(|c| c.id())
            .collect();
        if !holding.is_empty() {
            shown["_callouts"] = holding.into();
        }
    }
    shown
}

/// Name what the rows' foreign keys point to, as far as this user may see.
pub(super) async fn add_labels(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    rows: &mut [Value],
) -> Result<(), Error> {
    let hidden = admin.hidden_targets(state, resource).await;
    let targets = admin.target_rows(state, resource).await;
    let all = &state.station.resources;
    relations::add_labels(&state.ctx.db, all, resource, &hidden, &targets, rows).await?;
    admin.actor(state).label_references(resource, rows).await?;
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct ShowOptions {
    cards: Option<String>,
}

/// The one record of a singleton, if it has been saved: `{ "id": 1 }`, or
/// `{ "id": null }`.
pub(super) async fn single(
    admin: Admin,
    State(state): State<StationState>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    if !resource.singleton {
        return Err(Error::NotFound);
    }
    let query = resource.first_of(admin.rows(&state, resource).await);
    let found = resource.repo.rows(&state.ctx.db, &query, 0, 1).await?;
    Ok(Json(
        json!({ "id": found.first().map(|row| row["id"].clone()) }),
    ))
}

pub(super) async fn show(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
    Query(options): Query<ShowOptions>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let reach = admin.rows(&state, resource).await;
    let mut row = resource
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    let can = allowed(&admin, &state, resource, std::slice::from_ref(&row))
        .await
        .pop();
    relations::load_links_for(
        &state.ctx.db,
        resource,
        std::slice::from_mut(&mut row),
        false,
    )
    .await?;
    add_labels(&admin, &state, resource, std::slice::from_mut(&mut row)).await?;
    totals::add(&admin, &state, resource, std::slice::from_mut(&mut row)).await?;
    admin
        .actor(&state)
        .load_through(resource, std::slice::from_mut(&mut row))
        .await?;
    let timestamps = if resource
        .discreet
        .iter()
        .any(|item| matches!(item, crate::Discreet::Timestamps))
    {
        let declared = relations::find(&state.station.resources, &name).ok_or(Error::NotFound)?;
        super::discreet::timestamps(declared, resource, &row)
    } else {
        Vec::new()
    };
    let published = resource
        .drafts
        .as_ref()
        .map(|(status, _)| row[status.as_str()] == crate::resource::PUBLISHED);
    let mut row = present(resource, row, View::Show);
    if let Some(published) = published {
        row["_published"] = published.into();
    }
    super::discreet::attach(resource, &timestamps, &mut row, &admin.lang.messages);
    if let Some(can) = can {
        row["_can"] = can;
    }
    if row["_trashed"] != true {
        if let Some(url) = resource.public_destination(&row) {
            row["_public_url"] = url.into();
        }
    }
    if options.cards.as_deref() == Some("1") && !resource.cards.is_empty() {
        let context = ResourceCardContext::show(id);
        let cards = dashboard::on_resource(&admin, &state, resource, View::Show, context).await;
        row["_cards"] = cards.into();
    }
    Ok(Json(row))
}

pub(super) async fn preview(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let trigger = resource
        .fields
        .iter()
        .find(|field| field.kind == Kind::Preview)
        .ok_or(Error::NotFound)?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let reach = admin.rows(&state, &resource).await;
    let mut row = resource
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    if trigger
        .show_when
        .as_ref()
        .is_some_and(|rule| !rule.holds(&row))
    {
        return Err(Error::NotFound);
    }
    let mut preview = resource.as_ref().clone();
    preview.fields.retain(|field| {
        field.on_preview && field.show_when.as_ref().is_none_or(|rule| rule.holds(&row))
    });
    let rows = std::slice::from_mut(&mut row);
    relations::load_links(&state.ctx.db, &preview, rows).await?;
    add_labels(&admin, &state, &preview, rows).await?;
    totals::add(&admin, &state, &preview, rows).await?;
    admin.actor(&state).load_through(&preview, rows).await?;
    let hidden_targets = admin.hidden_targets(&state, &preview).await;
    let mut shown = preview.present_preview(row.clone());
    let fields = shown.as_object_mut().expect("a record is an object");
    preview.add_formatted(View::Show, &row, fields);
    let blank = fields.remove("_blank").unwrap_or_default();
    let mut list = Vec::new();
    for field in &preview.fields {
        if blank
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key == &field.key))
        {
            fields.remove(&field.key);
            if let Some(formatted) = fields.get_mut("_formatted").and_then(Value::as_object_mut) {
                formatted.remove(&field.key);
            }
            continue;
        }
        let mut visible = admin.lang.messages.field(&preview, field);
        if let Some(target) = &visible.target {
            if hidden_targets.contains(target.resource.as_str()) {
                visible.target = None;
            }
        }
        if let Some(currency) = visible.currency_in.take() {
            if resource.fields.iter().any(|field| field.key == currency) {
                visible.currency = row[&currency].as_str().map(str::to_owned);
            }
        }
        list.push(visible);
    }
    if let Some(labels) = row.get_mut("_labels").and_then(Value::as_object_mut) {
        labels.retain(|key, _| fields.contains_key(key));
        fields.insert("_labels".into(), std::mem::take(labels).into());
    }
    fields.retain(|key, _| {
        matches!(key.as_str(), "id" | "_labels" | "_formatted")
            || list.iter().any(|field| &field.key == key)
    });
    Ok(Json(json!({ "fields": list, "row": shown })))
}

pub(super) async fn create(
    admin: Admin,
    State(state): State<StationState>,
    Path(name): Path<String>,
    Json(input): Input,
) -> Result<(StatusCode, Json<Value>), Error> {
    let row = admin.actor(&state).create(&name, &input).await?;
    Ok((
        StatusCode::CREATED,
        saved(&admin, &state, &name, row).await?,
    ))
}

/// `PUT`: the body describes the whole record.
pub(super) async fn replace(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
    Json(input): Input,
) -> Result<Json<Value>, Error> {
    let actor = admin.actor(&state);
    let row = actor.update(&name, &id, &input, Write::Replace).await?;
    saved(&admin, &state, &name, row).await
}

/// `PATCH`: only the fields in the body change.
pub(super) async fn modify(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
    Json(input): Input,
) -> Result<Json<Value>, Error> {
    let actor = admin.actor(&state);
    let row = actor.update(&name, &id, &input, Write::Patch).await?;
    saved(&admin, &state, &name, row).await
}

/// A record just written, as the user may see it.
pub(super) async fn saved(
    admin: &Admin,
    state: &StationState,
    name: &str,
    mut row: Value,
) -> Result<Json<Value>, Error> {
    // Writing it didn't need `Read`, so don't ask for it now.
    let resource = relations::find(&state.station.resources, name).ok_or(Error::NotFound)?;
    let theirs = resource.for_user(&state.ctx, &admin.pid).await;
    let theirs = admin.actor(state).with_through(theirs).await;
    let resource = &*totals::visible(admin, state, theirs).await;
    add_labels(admin, state, resource, std::slice::from_mut(&mut row)).await?;
    totals::add(admin, state, resource, std::slice::from_mut(&mut row)).await?;
    admin
        .actor(state)
        .load_through(resource, std::slice::from_mut(&mut row))
        .await?;
    Ok(Json(resource.present(row)))
}

/// `DELETE`: into the trash if the resource has one, unless `?forever=1`.
pub(super) async fn remove(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<StatusCode, Error> {
    let forever = params.get("forever").is_some_and(|f| f == "1");
    admin.actor(&state).delete(&name, &id, forever).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Out of the trash.
pub(super) async fn restore(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
) -> Result<StatusCode, Error> {
    admin.actor(&state).restore(&name, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The record `id` as it's stored, links included, if this user may reach it.
async fn stored(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    id: &str,
) -> Result<Value, Error> {
    let id = resource.id(id).ok_or(Error::NotFound)?;
    let reach = admin.rows(state, resource).await;
    let mut row = resource
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)?;
    relations::load_links(&state.ctx.db, resource, std::slice::from_mut(&mut row)).await?;
    Ok(row)
}

#[derive(Deserialize)]
pub(super) struct DeriveInput {
    record: Option<String>,
    value: Value,
}

/// Preview a generated field through the same rules as a form write.
pub(super) async fn derive_field(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, key)): Path<(String, String)>,
    Json(input): Json<DeriveInput>,
) -> Result<Json<Value>, Error> {
    let actor = admin.actor(&state);
    let action = if input.record.is_some() {
        Action::Update
    } else {
        Action::Create
    };
    let resource = actor.resource(&name, action).await?;
    let field = resource
        .fields
        .iter()
        .find(|f| f.key == key && f.writable())
        .ok_or(Error::NotFound)?;
    let derived = field.derivation.as_ref().ok_or(Error::NotFound)?;
    let source = resource
        .fields
        .iter()
        .find(|f| f.key == derived.source && f.writable())
        .ok_or(Error::NotFound)?;
    let before = if let Some(id) = input.record {
        let row = stored(&admin, &state, &resource, &id).await?;
        if resource.trashed(&row) {
            return Err(Error::NotFound);
        }
        actor.check_record(&resource, action, &row).await?;
        if resource.locked(&row).iter().any(|f| f.key == source.key) {
            return Err(Error::NotFound);
        }
        Some(row)
    } else {
        None
    };
    let value = resource
        .preview_derivation(
            field,
            source,
            derived,
            &input.value,
            before.as_ref(),
            &admin.lang.messages,
        )
        .map_err(Error::Invalid)?;
    Ok(Json(json!({ "value": value })))
}

#[derive(Deserialize)]
pub(super) struct Asked {
    /// Text typed to narrow the choices.
    #[serde(default)]
    q: String,
    /// Or the ids to name, separated by commas.
    ids: Option<String>,
    /// Name one newly saved record only if it matches the field's choice scope.
    created: Option<String>,
    /// The record being chosen for, if it's one that exists.
    record: Option<String>,
    /// Everything there is, as a filter needs, not only what may be chosen.
    any: Option<String>,
}

/// The records a `belongs_to` or many-to-many field can point to.
pub(super) async fn options(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, field)): Path<(String, String)>,
    Query(asked): Query<Asked>,
    // What the form says in the fields the choices depend on.
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Value>>, Error> {
    let owner = &*admin.resource(&state, &name, Action::Read).await?;
    let declared = owner
        .fields
        .iter()
        .find(|f| f.key == field && f.kind != crate::Kind::RecordLink);
    // The app's own choices, read afresh.
    if let Some(declared) = declared.filter(|f| f.source.is_some()) {
        let row = match &asked.record {
            Some(id) => Some(stored(&admin, &state, owner, id).await?),
            None => None,
        };
        let mut field = declared.clone();
        if !field.depends_on.is_empty() {
            let typed = owner.typed_parents(&field, &params);
            let record = Resource::chosen_for(&field, row.as_ref(), &typed);
            let can_choose = Resource::can_choose(&field, &record);
            if can_choose {
                let filled = field.fill_choices(&state.ctx, &admin.pid, Some(record));
                filled.await;
            } else {
                field.options.clear();
            }
        }
        // What the record holds stays on offer, unless it has to be made again.
        if let Some(row) = &row {
            let typed = owner.typed_parents(&field, &params);
            if owner.moved(&typed, row).iter().all(|f| f.key != field.key) {
                field.keep(row);
            }
        }
        let choices = admin.lang.messages.field(owner, &field).options;
        return Ok(Json(
            choices
                .into_iter()
                .map(|c| {
                    let mut choice = json!({ "id": c.value, "label": c.label });
                    if let Some(group) = c.group {
                        choice["group"] = group.into();
                    }
                    choice
                })
                .collect(),
        ));
    }
    if let Some(reference) = declared.and_then(|field| field.reference.as_ref()) {
        let target = params
            .get("type")
            .and_then(|kind| {
                reference
                    .targets
                    .iter()
                    .find(|target| &target.resource == kind)
            })
            .ok_or(Error::NotFound)?;
        let actor = admin.actor(&state);
        let other = actor
            .reference_target(target)
            .await
            .ok_or(Error::NotFound)?;
        let reach = other.live(&admin.rows(&state, other).await);
        let wanted = match asked.ids {
            Some(ids) => Wanted::These(
                ids.split(',')
                    .filter_map(|id| other.id(id))
                    .take(relations::MAX_NAMED)
                    .collect(),
            ),
            None => Wanted::Matching(asked.q.trim().to_string(), None),
        };
        return Ok(Json(
            relations::choices(
                &state.ctx.db,
                &state.station.resources,
                target,
                &reach,
                wanted,
            )
            .await?,
        ));
    }
    let target = declared
        .and_then(|f| f.target.as_ref())
        .ok_or(Error::NotFound)?;
    if admin
        .hidden_targets(&state, owner)
        .await
        .contains(target.resource.as_str())
    {
        return Ok(Json(Vec::new()));
    }
    let targets = admin.target_rows(&state, owner).await;
    let Some(reach) = targets.get(target.resource.as_str()) else {
        return Ok(Json(Vec::new()));
    };
    let all = &state.station.resources;
    let other = relations::find(all, &target.resource).ok_or(Error::NotFound)?;
    // Naming what's chosen already isn't choosing.
    let field = owner.fields.iter().find(|f| f.key == field);
    let narrowed = match field {
        Some(field) if asked.ids.is_none() && asked.any.is_none() => {
            let mut record = match &asked.record {
                Some(id) => Some(stored(&admin, &state, owner, id).await?),
                None => None,
            };
            if !field.depends_on.is_empty() {
                let typed = owner.typed_parents(field, &params);
                let chosen = Resource::chosen_for(field, record.as_ref(), &typed);
                if !Resource::can_choose(field, &chosen) {
                    return Ok(Json(Vec::new()));
                }
                record = Some(chosen);
            }
            owner
                .offered(field, &state.ctx, &admin.pid, record.as_ref())
                .await
        }
        _ => None,
    };
    if let Some(created) = asked.created {
        let id = other.id(&created).ok_or(Error::NotFound)?;
        let mut reach = other.listed(other.live(reach));
        if let Some(condition) = narrowed {
            reach = reach.and(condition);
        }
        let choices =
            relations::choices(&state.ctx.db, all, target, &reach, Wanted::These(vec![id])).await?;
        return Ok(Json(choices));
    }
    let wanted = match asked.ids {
        Some(ids) => Wanted::These(
            ids.split(',')
                .filter_map(|id| other.id(id))
                .take(relations::MAX_NAMED)
                .collect(),
        ),
        None => Wanted::Matching(asked.q.trim().to_string(), narrowed),
    };
    let choices = relations::choices(&state.ctx.db, all, target, reach, wanted).await?;
    Ok(Json(choices))
}
