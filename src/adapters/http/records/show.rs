//! Reading one record, and shaping a row for what the resource shows.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::list::allowed;
use crate::adapters::http::{auth::Admin, dashboard, error::Error, totals, StationState};
use crate::{
    resource::relations::{self},
    Action, Kind, Resource, ResourceCardContext, View,
};

#[derive(Deserialize)]
pub(in crate::adapters::http) struct ShowOptions {
    pub(in crate::adapters::http) cards: Option<String>,
}

/// Cut a row down to what the resource shows on `view`, keeping its labels.
pub(in crate::adapters::http) fn present(resource: &Resource, mut row: Value, view: View) -> Value {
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
pub(in crate::adapters::http) async fn add_labels(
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

/// The one record of a singleton, if it has been saved: `{ "id": 1 }`, or
/// `{ "id": null }`.
pub(in crate::adapters::http) async fn single(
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

pub(in crate::adapters::http) async fn show(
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
        crate::adapters::http::discreet::timestamps(declared, resource, &row)
    } else {
        Vec::new()
    };
    let published = resource
        .drafts
        .as_ref()
        .map(|(status, _)| row[status.as_str()] == crate::resource::PUBLISHED);
    let mut row = present(resource, row, View::Show);
    resource.add_record_images(&mut row, View::Show);
    if let Some(published) = published {
        row["_published"] = published.into();
    }
    crate::adapters::http::discreet::attach(resource, &timestamps, &mut row, &admin.lang.messages);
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

pub(in crate::adapters::http) async fn preview(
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

pub(in crate::adapters::http) fn readable(field: &crate::Field, view: View) -> bool {
    (if view == View::Index {
        field.on_index
    } else {
        field.on_show
    }) && !matches!(
        field.kind,
        Kind::Hidden | Kind::Password | Kind::Heading | Kind::Preview
    ) && !field.virtual_input
}

pub(in crate::adapters::http) fn project(resource: &Resource, row: Value, view: View) -> Value {
    let mut row = resource.present(row);
    let fields = row.as_object_mut().expect("present returns an object");
    let hidden = fields.remove("_hidden");
    let blank = fields.remove("_blank");
    let named = |mark: &Option<Value>, key: &str| {
        mark.as_ref()
            .and_then(Value::as_array)
            .is_some_and(|keys| keys.iter().any(|name| name == key))
    };
    fields.retain(|key, _| {
        matches!(key.as_str(), "id" | "_version")
            || (!named(&hidden, key)
                && !named(&blank, key)
                && resource
                    .fields
                    .iter()
                    .any(|field| field.key == *key && readable(field, view)))
    });
    row
}
