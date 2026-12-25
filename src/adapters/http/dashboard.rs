//! Load the cards on the front page and resource pages.

mod cache;
mod recent;

pub(super) use cache::CardCache;

use std::collections::{HashMap, HashSet};

use axum::{
    extract::{Path, Query},
    http::header::{self, HeaderName},
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, records, totals, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    card::{ListCard, Ranges, Source, TableCard},
    dashboard::Control,
    resource::relations,
    Action, Card, DashboardCardContext, Id, Resource, ResourceCardContext, View,
};

use cache::LoadPolicy;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/dashboard", routing::get(show))
        .route("/dashboard/{key}", routing::get(card).post(refresh))
        .route("/dashboards/{key}", routing::get(named))
        .route(
            "/dashboards/{key}/{card}",
            routing::get(named_card).post(named_refresh),
        )
}

type DashboardReply = ([(HeaderName, &'static str); 1], Json<Value>);

fn reply(payload: Value) -> DashboardReply {
    ([(header::CACHE_CONTROL, "no-store")], Json(payload))
}

/// The visible dashboard cards in declaration order. Lazy cards initially
/// contribute only their metadata.
pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Query(request): Query<CardRequest>,
) -> DashboardReply {
    let active_admin = &state.active_admin;
    let page = Page {
        key: None,
        cards: &active_admin.cards,
        dividers: &active_admin.card_dividers,
        ranges: &active_admin.card_ranges,
    };
    reply(listed(&admin, &state, page, request).await)
}

/// The front page or a named dashboard.
struct Page<'a> {
    key: Option<&'a str>,
    cards: &'a [Card],
    dividers: &'a [(usize, String)],
    ranges: &'a Ranges,
}

/// One named dashboard. Missing, or hidden from this user, is the same answer.
pub(super) async fn named(
    admin: Admin,
    RequestState(state): RequestState,
    Path(key): Path<String>,
    Query(request): Query<CardRequest>,
) -> Result<DashboardReply, Error> {
    let board = open(&admin, &state, &key).await?;
    let page = Page {
        key: Some(&board.key),
        cards: &board.cards,
        dividers: &board.dividers,
        ranges: &board.ranges,
    };
    let mut shown = listed(&admin, &state, page, request).await;
    if let Some(controls) = &board.controls {
        shown["controls"] = self::controls(&admin, &state, board, controls).await;
        shown["reloads"] = controls.reloads().into();
    }
    Ok(reply(shown))
}

/// Those of the dashboard's controls this user gets. An action is offered on
/// the same terms as on its resource, and checked again when it's run.
async fn controls(
    admin: &Admin,
    state: &AppState,
    board: &activeadmin_core::Dashboard,
    declared: &activeadmin_core::DashboardControls,
) -> Value {
    let mut shown = Vec::new();
    for control in &declared.items {
        match control {
            Control::Refresh => shown.push(json!({ "kind": "refresh" })),
            Control::Link { label, to } => shown.push(json!({
                "kind": "link",
                "label": admin.lang.messages.dashboard_link(&board.key, label),
                "href": to,
            })),
            Control::Action { resource, key } => {
                let Some(owner) = relations::find(&state.active_admin.resources, resource) else {
                    continue;
                };
                let Some(action) = owner.actions.iter().find(|a| &a.key == key) else {
                    continue;
                };
                if admin.may(state, owner, Action::Read).await
                    && admin.may(state, owner, action.requires).await
                    && action.allows(&state.ctx, &admin.pid).await
                {
                    shown.push(json!({ "kind": "action", "resource": resource, "key": key }));
                }
            }
        }
    }
    shown.into()
}

/// A range in the address that isn't offered any more falls back to the
/// initial one, so an old bookmark still opens.
async fn listed(admin: &Admin, state: &AppState, page: Page<'_>, request: CardRequest) -> Value {
    let asked = request.range.as_deref();
    let mut shown = Vec::new();
    let mut followed = false;
    let mut dividers = page.dividers.iter().peekable();
    let mut divider = None;
    for (at, card) in page.cards.iter().enumerate() {
        if dividers.peek().is_some_and(|(start, _)| *start == at) {
            divider = dividers.next().map(|(_, label)| label);
        }
        let Some(resource) = visible(admin, state, card).await else {
            continue;
        };
        let follows = card.loading.follows(page.ranges);
        followed |= follows;
        let range = card.loading.range(page.ranges, asked.filter(|_| follows));
        let data = if card.loading.lazy {
            None
        } else {
            Some(load(admin, state, (page.key, card), resource, range, false).await)
        };
        let mut one = dashboard_card(admin, card, range, data);
        if follows {
            one["range"] = json!(range);
        }
        if let Some(label) = divider.take() {
            one["divider"] = admin.lang.messages.card_divider_label(label).into();
        }
        shown.push(one);
    }
    let mut reply = json!({ "cards": shown });
    if let Some(options) = page.ranges.options.as_ref().filter(|_| followed) {
        let messages = &admin.lang.messages;
        reply["ranges"] = options.iter().map(|(key, label)|
            json!({ "key": key, "label": messages.dashboard_range(page.key, key, label) })
        ).collect();
        reply["range"] = json!(page.ranges.pick(asked));
    }
    reply
}

async fn open<'a>(
    admin: &Admin,
    state: &'a AppState,
    key: &str,
) -> Result<&'a activeadmin_core::Dashboard, Error> {
    let board = state
        .active_admin
        .dashboards
        .iter()
        .find(|board| board.key == key)
        .ok_or(Error::NotFound)?;
    if !board.visible_to(&state.ctx, &admin.pid).await {
        return Err(Error::NotFound);
    }
    Ok(board)
}

#[derive(Deserialize)]
pub(super) struct CardRequest {
    range: Option<String>,
}

pub(super) async fn card(
    admin: Admin,
    RequestState(state): RequestState,
    Path(key): Path<String>,
    Query(request): Query<CardRequest>,
) -> Result<DashboardReply, Error> {
    let active_admin = &state.active_admin;
    one(
        &admin,
        &state,
        (None, &active_admin.cards, &active_admin.card_ranges),
        &key,
        request,
        None,
    )
    .await
}

pub(super) async fn refresh(
    admin: Admin,
    RequestState(state): RequestState,
    Path(key): Path<String>,
    Query(request): Query<CardRequest>,
) -> Result<DashboardReply, Error> {
    let active_admin = &state.active_admin;
    one(
        &admin,
        &state,
        (None, &active_admin.cards, &active_admin.card_ranges),
        &key,
        request,
        Some(false),
    )
    .await
}

pub(super) async fn named_card(
    admin: Admin,
    RequestState(state): RequestState,
    Path((dashboard, key)): Path<(String, String)>,
    Query(request): Query<CardRequest>,
) -> Result<DashboardReply, Error> {
    let board = open(&admin, &state, &dashboard).await?;
    one(
        &admin,
        &state,
        (Some(&board.key), &board.cards, &board.ranges),
        &key,
        request,
        None,
    )
    .await
}

pub(super) async fn named_refresh(
    admin: Admin,
    RequestState(state): RequestState,
    Path((dashboard, key)): Path<(String, String)>,
    Query(request): Query<CardRequest>,
) -> Result<DashboardReply, Error> {
    let board = open(&admin, &state, &dashboard).await?;
    one(
        &admin,
        &state,
        (Some(&board.key), &board.cards, &board.ranges),
        &key,
        request,
        Some(board.controls.as_ref().is_some_and(|c| c.reloads())),
    )
    .await
}

async fn one(
    admin: &Admin,
    state: &AppState,
    (dashboard, cards, page): (Option<&str>, &[Card], &Ranges),
    key: &str,
    request: CardRequest,
    // To load it past its cache: whether the page lets every card be.
    refresh: Option<bool>,
) -> Result<DashboardReply, Error> {
    let card = cards
        .iter()
        .find(|card| card.key == key)
        .ok_or(Error::NotFound)?;
    let resource = visible(admin, state, card).await.ok_or(Error::NotFound)?;
    let force = refresh.is_some();
    if refresh == Some(false) && !card.loading.manual {
        return Err(Error::NotFound);
    }
    let asked = request.range.as_deref();
    let range = card.loading.range(page, asked);
    if asked.is_some() && range != asked {
        let message = admin.lang.messages.t("dashboard.invalid_range", &[]);
        return Err(Error::Invalid(serde_json::Map::from_iter([(
            "range".into(),
            message.into(),
        )])));
    }
    let data = load(admin, state, (dashboard, card), resource, range, force).await;
    Ok(reply(dashboard_card(admin, card, range, Some(data))))
}

async fn visible<'a>(
    admin: &Admin,
    state: &'a AppState,
    card: &Card,
) -> Option<Option<&'a Resource>> {
    if !card.visible_to(&state.ctx, &admin.pid).await {
        return None;
    }
    let resource = match card.resource() {
        Some(name) => {
            let resource = relations::find(&state.active_admin.resources, name)?;
            if !admin.may(state, resource, Action::Read).await {
                return None;
            }
            Some(resource)
        }
        None => None,
    };
    Some(resource)
}

fn dashboard_card(
    admin: &Admin,
    card: &Card,
    range: Option<&str>,
    data: Option<Result<Value, String>>,
) -> Value {
    let pending = data.is_none();
    let mut shown = present(admin, card, data);
    if pending {
        shown["pending"] = true.into();
        shown["wide"] = matches!(
            card.source,
            Source::Bars(_)
                | Source::Chart(_)
                | Source::Table(_)
                | Source::List(_)
                | Source::RecentActions
                | Source::Custom(_)
        )
        .into();
    }
    if let Some(interval) = card.loading.interval {
        shown["refresh_ms"] = (interval.as_millis() as u64).into();
    }
    if card.loading.manual {
        shown["refresh_button"] = true.into();
    }
    if let Some(ranges) = &card.loading.ranges.options {
        let ranges: Vec<_> = ranges.iter().map(|(key, label)|
            json!({ "key": key, "label": admin.lang.messages.card_range(&card.key, key, label) })
        ).collect();
        shown["ranges"] = ranges.into();
        shown["range"] = json!(range);
    }
    shown
}

/// The card rules are evaluated after the resource and record have been authorized.
pub(super) async fn on_resource(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    view: View,
    context: ResourceCardContext,
) -> Vec<Value> {
    let mut cards = Vec::new();
    for card in &resource.cards {
        if card.view.is_some_and(|only| only != view)
            || !card.visible_to(&state.ctx, &admin.pid).await
        {
            continue;
        }
        if let Source::ResourceValue(load) = &card.source {
            let data = metric(state, card, load(context.clone()).await).await;
            cards.push(present(admin, card, Some(data)));
        }
    }
    cards
}

fn present(admin: &Admin, card: &Card, data: Option<Result<Value, String>>) -> Value {
    let messages = &admin.lang.messages;
    let label = if matches!(card.source, Source::RecentActions) {
        messages.card_label(&card.key, &messages.t("dashboard.recent_actions", &[]))
    } else {
        messages.card_label(&card.key, &card.label)
    };
    let mut shown = match data {
        None => json!({ "key": card.key, "label": label }),
        Some(Ok(data)) => json!({ "key": card.key, "label": label, "data": data }),
        Some(Err(error)) => {
            // The details may name tables or hosts: log, don't show.
            tracing::error!(target: "loco_rs::station", card = %card.key, %error, "admin panel card failed");
            let message = messages.t("errors.card_failed", &[]);
            json!({ "key": card.key, "label": label, "error": message })
        }
    };
    if let Some((cols, rows)) = card.size {
        shown["size"] = json!({ "cols": cols, "rows": rows });
    }
    if !card.display_header {
        shown["display_header"] = false.into();
    }
    shown
}

async fn metric(
    state: &AppState,
    card: &Card,
    value: Result<Value, String>,
) -> Result<Value, String> {
    let value = value?;
    match &card.metric {
        Some(options) => options.data(state.ctx.clone(), value).await,
        None => Ok(json!({ "value": value })),
    }
}

async fn load(
    admin: &Admin,
    state: &AppState,
    (dashboard, card): (Option<&str>, &Card),
    resource: Option<&Resource>,
    range: Option<&str>,
    force: bool,
) -> Result<Value, String> {
    let policy = LoadPolicy {
        cache: &state.card_cache,
        key: json!([dashboard, card.key, admin.pid, admin.lang.code, range]).to_string(),
        ttl: card.loading.ttl,
        force,
    };
    let messages = &admin.lang.messages;
    let empty = || messages.card_empty(&card.key, card.empty_message.as_deref());
    let density = card.density.unwrap_or(state.density);
    let selection = || DashboardCardContext {
        app: state.ctx.clone(),
        user_pid: admin.pid.clone(),
        locale: admin.lang.code.clone(),
        range: range.map(str::to_owned),
    };
    match &card.source {
        Source::RecentActions => {
            let items = recent::load(admin, state)
                .await
                .map_err(|error| error.to_string())?;
            let fallback = messages.t("dashboard.recent_actions_empty", &[]);
            Ok(
                json!({ "recent_actions": items, "empty": messages.card_empty(
                &card.key, card.empty_message.as_deref().or(Some(&fallback))
            ) }),
            )
        }
        Source::Value(load) => {
            policy
                .read(async { metric(state, card, load(state.ctx.clone()).await).await })
                .await
        }
        Source::DashboardValue(load) => {
            policy
                .read(async { metric(state, card, load(selection()).await).await })
                .await
        }
        Source::Custom(load) => {
            policy
                .read(async {
                    Ok(json!({ "custom": {
                        "component": card.component,
                        "value": load(selection()).await?,
                    } }))
                })
                .await
        }
        Source::ResourceValue(_) => Err("a resource card needs Index or Show".into()),
        Source::Bars(load) => {
            policy
                .read(async { Ok(json!({ "bars": load(selection()).await? })) })
                .await
        }
        Source::Chart(load) => {
            policy
                .read(async {
                    let chart = load(selection()).await?;
                    let mut data = json!({ "chart": chart, "empty": empty() });
                    if !card.colors.is_empty() {
                        data["colors"] = json!(card.colors);
                    }
                    Ok(data)
                })
                .await
        }
        Source::Table(declared) => {
            let headers: Vec<_> = declared
                .headers
                .iter()
                .map(|(key, label)| messages.card_header(&card.key, key, label))
                .collect();
            let rows = table_rows(admin, state, declared, resource, &policy).await?;
            Ok(json!({ "table": { "headers": headers, "rows": rows,
                "resource": card.resource(), "empty": empty(), "density": density } }))
        }
        Source::List(declared) => {
            let Some(resource) = resource else {
                return Err("a list card needs a resource".into());
            };
            let (fields, rows) = list_rows(admin, state, declared, resource, &policy).await?;
            Ok(json!({ "list": { "fields": fields, "rows": rows,
                "resource": resource.name, "empty": empty(), "density": density } }))
        }
    }
}

async fn table_rows(
    admin: &Admin,
    state: &AppState,
    table: &TableCard,
    resource: Option<&Resource>,
    policy: &LoadPolicy<'_>,
) -> Result<Vec<Value>, String> {
    let mut rows: Vec<activeadmin_core::CardRow> = policy
        .read(async {
            let rows = (table.load)(state.ctx.clone()).await?;
            if rows.iter().any(|row| {
                row.cells.len() != table.headers.len()
                    || row
                        .cells
                        .iter()
                        .any(|cell| cell.is_object() || cell.is_array())
            }) {
                return Err("a table needs one scalar cell per header in every row".into());
            }
            if rows
                .iter()
                .filter_map(|row| row.record)
                .any(|id| resource.is_none_or(|resource| resource.cast(id).is_none()))
            {
                return Err("a table row needs an ID matching its linked resource".into());
            }
            Ok(rows)
        })
        .await?;
    // Read as the linked table holds them: the app made them, and a cache
    // hands them back without their kind.
    if let Some(resource) = resource {
        for row in &mut rows {
            row.record = row.record.and_then(|id| resource.cast(id));
        }
    }
    let ids: Vec<_> = rows.iter().filter_map(|row| row.record).collect();
    if ids.is_empty() {
        return Ok(rows.iter().map(|row| json!(row)).collect());
    }
    let resource = resource.ok_or("table rows with records need `row_links`")?;
    let reach = resource.live(&admin.rows(state, resource).await);
    let records = resource
        .repo
        .pick(&state.ctx.db, Some(ids), 0, &reach)
        .await
        .map_err(|error| error.to_string())?;
    let readable: HashSet<_> = records
        .iter()
        .filter_map(|row| resource.row_id(row))
        .collect();
    rows.retain(|row| row.record.is_none_or(|id| readable.contains(&id)));
    Ok(rows
        .into_iter()
        .map(|row| {
            let record = row.record.map(|id| resource.shown(id));
            json!({ "cells": row.cells, "record": record })
        })
        .collect())
}

async fn list_rows(
    admin: &Admin,
    state: &AppState,
    list: &ListCard,
    resource: &Resource,
    policy: &LoadPolicy<'_>,
) -> Result<(Vec<String>, Vec<Value>), String> {
    let theirs = resource.for_user(&state.ctx, &admin.pid).await;
    let theirs = admin.actor(state).with_through(theirs).await;
    let mut resource = totals::visible(admin, state, theirs).await.into_owned();
    let reach = admin.rows(state, &resource).await;
    let mut query = records::list_query(&admin.lang, &resource, &HashMap::new(), reach)
        .map_err(|error| error.reason(&admin.lang))?;
    query.order_values.extend(
        totals::orders(admin, state, &resource, &query.sort)
            .await
            .map_err(|error| error.to_string())?,
    );
    admin
        .actor(state)
        .through_query(&resource, &mut query)
        .await
        .map_err(|error| error.to_string())?;
    let mut rows = if policy.ttl.is_some() {
        let ids: Vec<Id> = policy
            .read(async {
                let rows = resource
                    .repo
                    .rows(&state.ctx.db, &query, 0, list.limit)
                    .await
                    .map_err(|error| error.to_string())?;
                Ok(rows.iter().filter_map(|row| resource.row_id(row)).collect())
            })
            .await?;
        // A cache hands them back without their kind.
        let ids: Vec<Id> = ids.into_iter().filter_map(|id| resource.cast(id)).collect();
        let reach = resource.live(&query.rows);
        let current = resource
            .repo
            .pick(&state.ctx.db, Some(ids.clone()), 0, &reach)
            .await
            .map_err(|error| error.to_string())?;
        let mut current: HashMap<_, _> = current
            .into_iter()
            .filter_map(|row| Some((resource.row_id(&row)?, row)))
            .collect();
        ids.into_iter()
            .filter_map(|id| current.remove(&id))
            .collect()
    } else {
        resource
            .repo
            .rows(&state.ctx.db, &query, 0, list.limit)
            .await
            .map_err(|error| error.to_string())?
    };

    let fields: Vec<_> = list
        .fields
        .iter()
        .filter(|key| resource.fields.iter().any(|field| &field.key == *key))
        .cloned()
        .collect();
    // A money field needs its currency to keep the resource's formatting.
    let currencies: HashSet<_> = resource
        .fields
        .iter()
        .filter(|field| fields.contains(&field.key))
        .filter_map(|field| field.currency_in.clone())
        .collect();
    resource
        .fields
        .retain(|field| fields.contains(&field.key) || currencies.contains(&field.key));
    resource.title = None;
    resource.lock = None;
    relations::load_links(&state.ctx.db, &resource, &mut rows)
        .await
        .map_err(|error| error.to_string())?;
    records::add_labels(admin, state, &resource, &mut rows)
        .await
        .map_err(|error| error.reason(&admin.lang))?;
    totals::add(admin, state, &resource, &mut rows)
        .await
        .map_err(|error| error.to_string())?;
    let rows = rows
        .into_iter()
        .map(|row| records::present(&resource, row, View::Index))
        .collect();
    Ok((fields, rows))
}
