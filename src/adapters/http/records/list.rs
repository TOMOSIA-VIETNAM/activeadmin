//! Listing rows: a resource's list, a record's related lists, and what they total.

use std::{borrow::Cow, collections::HashMap};

use axum::{
    extract::{Path, Query},
    Json,
};
use serde_json::{json, Value};

use super::show::{add_labels, present, show, ShowOptions};
use crate::adapters::http::request_context::RequestState;
use crate::adapters::http::{
    auth::Admin, dashboard, error::Error, locale::Lang, totals, StationState,
};
use crate::{
    resource::{
        relations::{self, AssocAction},
        CursorError,
    },
    Action, Id, Pagination, Resource, ResourceCardContext, Rows, View,
};

pub(in crate::adapters::http) async fn list(
    admin: Admin,
    RequestState(state): RequestState,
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
    let layout_data = !params.get("trashed").is_some_and(|value| value == "1");
    page_of(
        &admin,
        &state,
        resource,
        query,
        PageAsked {
            cursor: params.get("cursor").map(String::as_str),
            cards: show_cards,
            layout_data,
        },
        &summary_fields,
    )
    .await
}

/// The rows of `child` that point at record `id` of `name`.
pub(in crate::adapters::http) async fn related(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, child, key)): Path<(String, String, String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let (child, query) = related_query(&admin, &state, &name, &id, &child, &key, &params).await?;
    let summary_fields = summaries_requested(&child, &params, Some(&key));
    let asked = PageAsked {
        cursor: params.get("cursor").map(String::as_str),
        cards: false,
        layout_data: false,
    };
    page_of(&admin, &state, &child, query, asked, &summary_fields).await
}

pub(in crate::adapters::http) async fn related_one(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, child, key)): Path<(String, String, String, String)>,
) -> Result<Json<Value>, Error> {
    let parent = admin.resource(&state, &name, Action::Read).await?;
    let relation = parent
        .has_one
        .iter()
        .find(|link| link.resource == child && link.key == key)
        .ok_or(Error::NotFound)?;
    if !relation
        .permits(&state.ctx, &admin.pid, AssocAction::View)
        .await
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
        let address = resource.address(id);
        let Json(record) = show(
            admin,
            RequestState(state),
            Path((child, address)),
            Query(ShowOptions::default()),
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
    let open = if can_write {
        let mut occupied = resource.everything();
        occupied.filters.push(restrict);
        resource.repo.count(&state.ctx.db, &occupied).await? == 0
    } else {
        false
    };
    let can_create = open
        && relation
            .permits(&state.ctx, &admin.pid, AssocAction::Create)
            .await;
    Ok(Json(json!({ "record": null, "can_create": can_create })))
}

pub(in crate::adapters::http) async fn distribution(
    admin: Admin,
    RequestState(state): RequestState,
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

/// For each field with `facets`, how many rows each of its choices leaves.
/// The field's own filter is left out, and any that waits on it; search, scope,
/// the other filters, `rows` and what this person may see all still apply.
pub(in crate::adapters::http) async fn facets(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    if resource.singleton {
        return Err(Error::NotFound);
    }
    let rows = admin.rows(&state, &resource).await;
    // Refused as the list would be, before anything is left out.
    list_query(&admin.lang, &resource, &params, rows.clone())?;
    let fields: Vec<(String, u64)> = resource
        .facet_fields()
        .map(|field| (field.key.clone(), field.facet_limit()))
        .collect();
    let mut counts = serde_json::Map::new();
    for (key, limit) in fields {
        let others = resource.without_filter(&params, &key);
        let query = list_query(&admin.lang, &resource, &others, rows.clone())?;
        counts.insert(
            key.clone(),
            count_field(&admin, &state, &resource, &key, limit, query).await?,
        );
    }
    Ok(Json(Value::Object(counts)))
}

/// The same counts for a related list: only the rows that point at this record.
pub(in crate::adapters::http) async fn related_facets(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, child, key)): Path<(String, String, String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let (resource, _) = related_query(&admin, &state, &name, &id, &child, &key, &params).await?;
    let fields: Vec<(String, u64)> = resource
        .facet_fields()
        .map(|field| (field.key.clone(), field.facet_limit()))
        .collect();
    let mut counts = serde_json::Map::new();
    for (field_key, limit) in fields {
        let others = resource.without_filter(&params, &field_key);
        let (resource, query) =
            related_query(&admin, &state, &name, &id, &child, &key, &others).await?;
        counts.insert(
            field_key.clone(),
            count_field(&admin, &state, &resource, &field_key, limit, query).await?,
        );
    }
    Ok(Json(Value::Object(counts)))
}

async fn count_field(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    key: &str,
    limit: u64,
    mut query: crate::repo::Query,
) -> Result<Value, Error> {
    admin
        .actor(state)
        .through_query(resource, &mut query)
        .await?;
    let groups = resource
        .repo
        .distribution(&state.ctx.db, &query, key, limit)
        .await?;
    Ok(Value::Object(Resource::choice_counts(groups)))
}

pub(in crate::adapters::http) async fn related_distribution(
    admin: Admin,
    RequestState(state): RequestState,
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
    let (child, id) = related_owner(admin, state, name, id, child, key).await?;
    let rows = admin.rows(state, &child).await;
    let mut query = list_query(&admin.lang, &child, params, rows)?;
    query
        .filters
        .push((key.to_string(), crate::repo::Filter::Equals(id.into())));
    Ok((child, query))
}

pub(in crate::adapters::http) async fn related_owner<'a>(
    admin: &'a Admin,
    state: &'a StationState,
    name: &str,
    id: &str,
    child: &str,
    key: &str,
) -> Result<(Cow<'a, Resource>, Id), Error> {
    let parent = admin.resource(state, name, Action::Read).await?;
    let relation = parent
        .has_many
        .iter()
        .find(|relation| relation.resource == child && relation.key == key)
        .ok_or(Error::NotFound)?;
    if !relation
        .permits(&state.ctx, &admin.pid, AssocAction::View)
        .await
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
    Ok((child, id))
}

pub(in crate::adapters::http) async fn nested_rows(
    admin: Admin,
    RequestState(state): RequestState,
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
    crate::adapters::http::locks::mark(&admin, &state, &resource, &mut rows).await?;
    Ok(Json(json!({ "rows": rows, "more": more })))
}

/// What a list page asks for: page, search, sorting, filters and scope.
pub(in crate::adapters::http) fn list_query(
    lang: &Lang,
    resource: &Resource,
    params: &HashMap<String, String>,
    rows: Rows,
) -> Result<crate::repo::Query, Error> {
    let mut params = params.clone();
    crate::obfuscate::reveal_filters(resource, &mut params);
    let params = &params;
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

/// What a list's page holds besides the rows the query finds.
struct PageAsked<'a> {
    cursor: Option<&'a str>,
    cards: bool,
    /// What the grid, board and map are drawn from.
    layout_data: bool,
}

async fn page_of(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    mut query: crate::repo::Query,
    asked: PageAsked<'_>,
    summary_fields: &[(&str, crate::Summary)],
) -> Result<Json<Value>, Error> {
    let PageAsked {
        cursor,
        cards: show_cards,
        layout_data,
    } = asked;
    prepare_query(admin, state, resource, &mut query).await?;
    let counts = if resource.count_scopes {
        Some(scope_counts(state, resource, &mut query).await?)
    } else {
        None
    };
    let (page, per_page) = (query.page, query.per_page);
    let Fetched {
        mut rows,
        total,
        more,
        cursors,
    } = fetch_page(admin, state, resource, &query, cursor).await?;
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
        .map(|row| {
            let marker = layout_data.then(|| resource.map_marker(&row)).flatten();
            let mut shown = present(resource, row, View::Index);
            resource.add_record_images(&mut shown, View::Index);
            if let Some(tone) = resource
                .row_tone
                .as_ref()
                .and_then(|tone| tone(&resource.list_values(&shown)))
            {
                shown["_tone"] = json!(tone);
            }
            if layout_data {
                if let Some(card) = resource.grid_card(&shown) {
                    shown["_grid"] = json!(card);
                }
                if let Some(card) = resource.kanban_card(&shown) {
                    shown["_kanban"] = json!(card);
                }
            }
            if let Some(marker) = marker {
                shown["_map"] = marker;
            }
            shown
        })
        .collect();
    for (row, can) in rows.iter_mut().zip(allowed) {
        row["_can"] = can;
    }
    crate::adapters::http::locks::mark(admin, state, resource, &mut rows).await?;
    let mut body = json!({
        "rows": rows,
        "total": total,
        "page": page,
        "total_pages": total.map(|total| total.div_ceil(per_page).max(1)),
        "more": more,
    });
    if let Some(cursors) = cursors {
        body["cursors"] = cursors.json();
    }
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

pub(in crate::adapters::http) async fn prepare_query(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    query: &mut crate::repo::Query,
) -> Result<(), Error> {
    query
        .order_values
        .extend(totals::orders(admin, state, resource, &query.sort).await?);
    admin.actor(state).through_query(resource, query).await?;
    Ok(())
}

/// A page of a list.
pub(in crate::adapters::http) struct Fetched {
    pub rows: Vec<Value>,
    /// `None` on a list that isn't counted.
    pub total: Option<u64>,
    pub more: bool,
    /// On a list paged by cursor.
    pub cursors: Option<Cursors>,
}

/// Where the pages next to this one start.
pub(in crate::adapters::http) struct Cursors {
    pub next: Option<String>,
    pub previous: Option<String>,
}

impl Cursors {
    pub(in crate::adapters::http) fn json(&self) -> Value {
        json!({ "next": self.next, "previous": self.previous })
    }
}

/// `cursor` is only read by a list paged by cursor, `query.page` only by others.
pub(in crate::adapters::http) async fn fetch_page(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    query: &crate::repo::Query,
    cursor: Option<&str>,
) -> Result<Fetched, Error> {
    let (page, per_page) = (query.page, query.per_page);
    if resource.seeks(query) {
        // `mount` has refused a station without one.
        let key = state.station.signing_key.as_deref().unwrap_or_default();
        let found = resource
            .cursor_page(&state.ctx.db, query, cursor, key)
            .await
            .map_err(|error| match error {
                CursorError::Invalid => {
                    let message = admin.lang.messages.t("errors.cursor", &[]);
                    Error::Invalid(
                        [("cursor".to_string(), message.into())]
                            .into_iter()
                            .collect(),
                    )
                }
                CursorError::Database(error) => error.into(),
            })?;
        Ok(Fetched {
            more: found.next.is_some(),
            rows: found.rows,
            total: None,
            cursors: Some(Cursors {
                next: found.next,
                previous: found.previous,
            }),
        })
    } else if resource.pagination != Pagination::Numbered {
        // A countless list asks for one row over, to know if there's a next
        // page.
        let offset = (page - 1).saturating_mul(per_page);
        let repo = &resource.repo;
        let mut rows = repo
            .rows(&state.ctx.db, query, offset, per_page + 1)
            .await?;
        let more = rows.len() as u64 > per_page;
        rows.truncate(per_page as usize);
        Ok(Fetched {
            rows,
            total: None,
            more,
            cursors: None,
        })
    } else {
        let (rows, total) = resource.repo.list(&state.ctx.db, query).await?;
        Ok(Fetched {
            rows,
            total: Some(total),
            more: page < total.div_ceil(per_page),
            cursors: None,
        })
    }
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
pub(super) async fn allowed(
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
            && !action.follow_up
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
