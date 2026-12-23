//! Reading one record, and shaping a row for what the resource shows.

use crate::id::Segment;
use std::borrow::Cow;

use axum::{
    extract::{Path, Query},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::list::allowed;
use crate::adapters::http::request_context::RequestState;
use crate::adapters::http::{auth::Admin, dashboard, error::Error, totals, StationState};
use crate::{
    resource::{relations, repeater::split_address},
    Action, Id, Kind, Resource, ResourceCardContext, View,
};

#[derive(Default, Deserialize)]
pub(in crate::adapters::http) struct ShowOptions {
    pub(in crate::adapters::http) cards: Option<String>,
    pub(in crate::adapters::http) defer_tabs: Option<String>,
}

/// Cut a row down to what the resource shows on `view`, keeping its labels.
pub(in crate::adapters::http) fn present(resource: &Resource, mut row: Value, view: View) -> Value {
    let mut labels = row.as_object_mut().and_then(|r| r.remove("_labels"));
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
    // What names another record stays with a field that isn't shown here.
    let hidden = shown["_hidden"].as_array().cloned().unwrap_or_default();
    let kept = |key: &str| {
        let column = split_address(key).0;
        !hidden.iter().any(|name| name == column)
            && !resource.fields.iter().any(|field| {
                field.key == column && (field.only_on_preview() || resource.expansion_only(field))
            })
    };
    if let Some(Value::Object(labels)) = &mut labels {
        labels.retain(|key, _| kept(key));
        shown["_labels"] = std::mem::take(labels).into();
    }
    if let Some(value) = row.get("_record_resource") {
        shown["_record_resource"] = value.clone();
    }
    if let Some(mut names) = row.get("_association_resources").cloned() {
        if let Some(names) = names.as_object_mut() {
            names.retain(|key, _| kept(key));
        }
        shown["_association_resources"] = names;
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
    resource.conceal_row(&mut shown);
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
    let actor = admin.actor(state);
    let unnamed = actor.unnamed_fields(resource).await;
    let all = &state.station.resources;
    let db = &state.ctx.db;
    relations::add_labels(db, all, resource, &hidden, &unnamed, &targets, rows).await?;
    actor.label_references(resource, rows).await?;
    super::routes::attach(admin, state, resource, rows).await?;
    Ok(())
}

/// The one record of a singleton, if it has been saved: `{ "id": 1 }`, or
/// `{ "id": null }`.
pub(in crate::adapters::http) async fn single(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    if !resource.singleton {
        return Err(Error::NotFound);
    }
    let query = resource.first_of(admin.rows(&state, resource).await);
    let found = resource.repo.rows(&state.ctx.db, &query, 0, 1).await?;
    let id = found.first().and_then(|row| resource.row_id(row));
    Ok(Json(json!({ "id": id.map(|id| resource.shown(id)) })))
}

pub(in crate::adapters::http) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Query(options): Query<ShowOptions>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let row = find_record(&admin, &state, &resource, id).await?;
    render(&admin, &state, &resource, id, row, options).await
}

pub(super) async fn render(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    id: Id,
    mut row: Value,
    options: ShowOptions,
) -> Result<Json<Value>, Error> {
    let sections = resource.section_status(&row);
    let mut can = allowed(admin, state, resource, std::slice::from_ref(&row))
        .await
        .pop();
    if resource.impersonate.is_some() {
        let may = crate::adapters::http::impersonate::may(admin, state, resource, &row).await;
        let mut rights = match can {
            Some(rights) => rights,
            None => json!({
                "update": admin.may(state, resource, Action::Update).await,
                "delete": admin.may(state, resource, Action::Delete).await,
                "actions": [],
            }),
        };
        rights["impersonate"] = may.into();
        can = Some(rights);
    }
    let shown = if options.defer_tabs.as_deref() == Some("1")
        && resource.sections.iter().any(|section| section.deferred())
    {
        let mut eager = (*resource).clone();
        eager.fields.retain(|f| {
            f.section
                .is_none_or(|index| !resource.sections[index].deferred())
        });
        Cow::Owned(eager)
    } else {
        Cow::Borrowed(resource)
    };
    load_record_fields(admin, state, &shown, &mut row).await?;
    let timestamps = if resource
        .discreet
        .iter()
        .any(|item| matches!(item, crate::Discreet::Timestamps))
    {
        let declared =
            relations::find(&state.station.resources, &resource.name).ok_or(Error::NotFound)?;
        crate::adapters::http::discreet::timestamps(declared, resource, &row)
    } else {
        Vec::new()
    };
    let published = resource
        .drafts
        .as_ref()
        .map(|(status, _)| row[status.as_str()] == crate::resource::PUBLISHED);
    let mut row = present(&shown, row, View::Show);
    shown.add_record_images(&mut row, View::Show);
    if !sections.is_empty() {
        row["_sections"] = sections.into();
    }
    if let Some(published) = published {
        row["_published"] = published.into();
    }
    crate::adapters::http::discreet::attach(&shown, &timestamps, &mut row, &admin.lang.messages);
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
        let cards = dashboard::on_resource(admin, state, resource, View::Show, context).await;
        row["_cards"] = cards.into();
    }
    Ok(Json(row))
}

pub(in crate::adapters::http) async fn tab(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, index)): Path<(String, Segment, usize)>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let section = resource
        .sections
        .get(index)
        .filter(|section| section.visible && section.tab && section.deferred())
        .ok_or(Error::NotFound)?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let mut row = find_record(&admin, &state, &resource, id).await?;
    if !section.shown(&row) {
        return Err(Error::NotFound);
    }
    let mut shown = resource.into_owned();
    shown
        .fields
        .retain(|field| field.section == Some(index) && field.on_show);
    if shown.fields.is_empty() {
        return Err(Error::NotFound);
    }
    shown.callouts.clear();
    load_record_fields(&admin, &state, &shown, &mut row).await?;
    let mut row = present(&shown, row, View::Show);
    row.as_object_mut()
        .expect("a record is an object")
        .retain(|key, _| {
            matches!(
                key.as_str(),
                "id" | "_blank" | "_hidden" | "_labels" | "_association_resources" | "_formatted"
            ) || shown.fields.iter().any(|field| field.key == *key)
        });
    Ok(Json(row))
}

pub(in crate::adapters::http) async fn find_record(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    id: Id,
) -> Result<Value, Error> {
    let reach = admin.rows(state, resource).await;
    resource
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .ok_or(Error::NotFound)
}

async fn load_record_fields(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    row: &mut Value,
) -> Result<(), Error> {
    let rows = std::slice::from_mut(row);
    relations::load_links_for(&state.ctx.db, resource, rows, false).await?;
    add_labels(admin, state, resource, rows).await?;
    totals::add(admin, state, resource, rows).await?;
    admin.actor(state).load_through(resource, rows).await?;
    Ok(())
}

pub(in crate::adapters::http) async fn preview(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let trigger = resource
        .fields
        .iter()
        .find(|field| field.kind == Kind::Preview)
        .ok_or(Error::NotFound)?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let reach = admin.rows(&state, &resource).await;
    let row = resource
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
    Ok(Json(
        preview_payload(&admin, &state, &resource, preview, row).await?,
    ))
}

pub(in crate::adapters::http) async fn expansion(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    if !resource.has_expanded_fields() {
        return Err(Error::NotFound);
    }
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let row = find_record(&admin, &state, &resource, id).await?;
    let mut preview = resource.as_ref().clone();
    preview.fields = resource
        .expanded_fields
        .iter()
        .filter_map(|key| {
            let mut field = resource
                .fields
                .iter()
                .find(|field| &field.key == key)?
                .clone();
            if field
                .show_when
                .as_ref()
                .is_some_and(|rule| !rule.holds(&row))
            {
                return None;
            }
            field.on_preview = true;
            Some(field)
        })
        .collect();
    Ok(Json(
        preview_payload(&admin, &state, &resource, preview, row).await?,
    ))
}

async fn preview_payload(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    preview: Resource,
    mut row: Value,
) -> Result<Value, Error> {
    let rows = std::slice::from_mut(&mut row);
    relations::load_links(&state.ctx.db, &preview, rows).await?;
    add_labels(admin, state, &preview, rows).await?;
    totals::add(admin, state, &preview, rows).await?;
    admin.actor(state).load_through(&preview, rows).await?;
    let hidden_targets = admin.hidden_targets(state, &preview).await;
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
        labels.retain(|key, _| fields.contains_key(split_address(key).0));
        fields.insert("_labels".into(), std::mem::take(labels).into());
    }
    fields.retain(|key, _| {
        matches!(
            key.as_str(),
            "id" | "_labels" | "_association_resources" | "_formatted"
        ) || list.iter().any(|field| &field.key == key)
    });
    preview.conceal_row(&mut shown);
    Ok(json!({ "fields": list, "row": shown }))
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
    resource.conceal_row(&mut row);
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
