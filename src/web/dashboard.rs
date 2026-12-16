//! Load the cards on the front page and resource pages.

use std::collections::{HashMap, HashSet};

use axum::{extract::State, Json};
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, records, totals, StationState};
use crate::{
    card::{ListCard, Source, TableCard},
    resource::relations,
    Action, Card, Id, Resource, ResourceCardContext, View,
};

/// Every card this user may see, loaded. One that fails doesn't take the
/// others down.
pub(super) async fn show(admin: Admin, State(state): State<StationState>) -> Json<Value> {
    let mut cards = Vec::new();
    let mut dividers = state.station.card_dividers.iter().peekable();
    let mut divider = None;
    for (at, card) in state.station.cards.iter().enumerate() {
        if dividers.peek().is_some_and(|(start, _)| *start == at) {
            divider = dividers.next().map(|(_, label)| label);
        }
        if !card.visible_to(&state.ctx, &admin.pid).await {
            continue;
        }
        let resource = if let Some(name) = card.resource() {
            let Some(resource) = relations::find(&state.station.resources, name) else {
                continue;
            };
            if !admin.may(&state, resource, Action::Read).await {
                continue;
            }
            Some(resource)
        } else {
            None
        };
        let mut shown = present(&admin, card, load(&admin, &state, card, resource).await);
        if let Some(label) = divider.take() {
            shown["divider"] = admin.lang.messages.card_divider_label(label).into();
        }
        cards.push(shown);
    }
    Json(json!({ "cards": cards }))
}

/// The card rules are evaluated after the resource and record have been authorized.
pub(super) async fn on_resource(
    admin: &Admin,
    state: &StationState,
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
            cards.push(present(admin, card, data));
        }
    }
    cards
}

fn present(admin: &Admin, card: &Card, data: Result<Value, String>) -> Value {
    let messages = &admin.lang.messages;
    let label = messages.card_label(&card.key, &card.label);
    let mut shown = match data {
        Ok(data) => json!({ "key": card.key, "label": label, "data": data }),
        Err(error) => {
            // The details may name tables or hosts: log, don't show.
            tracing::error!(target: "loco_rs::stationmaster", card = %card.key, %error, "admin panel card failed");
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
    state: &StationState,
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
    state: &StationState,
    card: &Card,
    resource: Option<&Resource>,
) -> Result<Value, String> {
    let messages = &admin.lang.messages;
    let empty = || messages.card_empty(&card.key, card.empty_message.as_deref());
    let density = card.density.unwrap_or(state.density);
    match &card.source {
        Source::Value(load) => metric(state, card, load(state.ctx.clone()).await).await,
        Source::ResourceValue(_) => Err("a resource card needs Index or Show".into()),
        Source::Bars(load) => Ok(json!({ "bars": load(state.ctx.clone()).await? })),
        Source::Chart(load) => {
            let chart = load(state.ctx.clone()).await?;
            Ok(json!({ "chart": chart, "empty": empty() }))
        }
        Source::Table(declared) => {
            let headers: Vec<_> = declared
                .headers
                .iter()
                .map(|(key, label)| messages.card_header(&card.key, key, label))
                .collect();
            let rows = table_rows(admin, state, declared, resource).await?;
            Ok(json!({ "table": { "headers": headers, "rows": rows,
                "resource": card.resource(), "empty": empty(), "density": density } }))
        }
        Source::List(declared) => {
            let Some(resource) = resource else {
                return Err("a list card needs a resource".into());
            };
            let (fields, rows) = list_rows(admin, state, declared, resource)
                .await
                .map_err(|error| error.reason(&admin.lang))?;
            Ok(json!({ "list": { "fields": fields, "rows": rows,
                "resource": resource.name, "empty": empty(), "density": density } }))
        }
    }
}

async fn table_rows(
    admin: &Admin,
    state: &StationState,
    table: &TableCard,
    resource: Option<&Resource>,
) -> Result<Vec<crate::CardRow>, String> {
    let mut rows = (table.load)(state.ctx.clone()).await?;
    if rows.iter().any(|row| {
        row.cells.len() != table.headers.len()
            || row
                .cells
                .iter()
                .any(|cell| cell.is_object() || cell.is_array())
    }) {
        return Err("a table needs one scalar cell per header in every row".into());
    }
    let ids: Vec<_> = rows.iter().filter_map(|row| row.record).collect();
    if ids.is_empty() {
        return Ok(rows);
    }
    let resource = resource.ok_or("table rows with records need `row_links`")?;
    if ids.iter().any(|id| !resource.takes(*id)) {
        return Err("a table row has the wrong id type for its resource".into());
    }
    let reach = resource.live(&admin.rows(state, resource).await);
    let records = resource
        .repo
        .pick(&state.ctx.db, Some(ids), 0, &reach)
        .await
        .map_err(|error| error.to_string())?;
    let readable: HashSet<_> = records
        .iter()
        .filter_map(|row| Id::from_json(&row["id"]))
        .collect();
    rows.retain(|row| row.record.is_none_or(|id| readable.contains(&id)));
    Ok(rows)
}

async fn list_rows(
    admin: &Admin,
    state: &StationState,
    list: &ListCard,
    resource: &Resource,
) -> Result<(Vec<String>, Vec<Value>), Error> {
    let theirs = resource.for_user(&state.ctx, &admin.pid).await;
    let theirs = admin.actor(state).with_through(theirs).await;
    let mut resource = totals::visible(admin, state, theirs).await.into_owned();
    let reach = admin.rows(state, &resource).await;
    let mut query = records::list_query(&admin.lang, &resource, &HashMap::new(), reach)?;
    query.totals = totals::orders(admin, state, &resource, &query.sort).await?;
    admin
        .actor(state)
        .through_query(&resource, &mut query)
        .await?;
    let mut rows = resource
        .repo
        .rows(&state.ctx.db, &query, 0, list.limit)
        .await?;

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
    relations::load_links(&state.ctx.db, &resource, &mut rows).await?;
    records::add_labels(admin, state, &resource, &mut rows).await?;
    totals::add(admin, state, &resource, &mut rows).await?;
    let rows = rows
        .into_iter()
        .map(|row| records::present(&resource, row, View::Index))
        .collect();
    Ok((fields, rows))
}
