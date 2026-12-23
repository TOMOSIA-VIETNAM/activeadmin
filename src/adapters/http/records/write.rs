//! Creating, changing and deleting records, and the helpers a form asks for.

use crate::id::{listed, Segment};
use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::show::add_labels;
use crate::adapters::http::request_context::RequestState;
use crate::adapters::http::{auth::Admin, error::Error, totals, AppState};
use crate::resource::repeater::split_address;
use crate::{
    resource::{
        relations::{self, Wanted},
        Write,
    },
    Action, Resource,
};

type Input = Json<Map<String, Value>>;

pub(in crate::adapters::http) async fn reorder(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(mut movement): Json<Value>,
) -> Result<StatusCode, Error> {
    let resource = admin.resource(&state, &name, Action::Update).await?;
    if let Some(ids) = movement.get_mut("ids").and_then(Value::as_array_mut) {
        resource.reveal_ids(ids);
    }
    for key in ["from", "to"] {
        if let Some(id) = movement.get_mut(key) {
            resource.reveal_ids(std::slice::from_mut(id));
        }
    }
    let movement = serde_json::from_value(movement).map_err(|_| Error::BadSelection)?;
    admin.actor(&state).reorder(&name, movement).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::adapters::http) async fn create(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(mut input): Input,
) -> Result<(StatusCode, Json<Value>), Error> {
    let resource = admin.resource(&state, &name, Action::Create).await?;
    resource.reveal_input(&state.active_admin.resources, &mut input);
    let row = admin.actor(&state).create(&name, &input).await?;
    Ok((
        StatusCode::CREATED,
        saved(&admin, &state, &name, row).await?,
    ))
}

/// Check one step of a form before the next, writing nothing. `?record=` is
/// the record being edited.
pub(in crate::adapters::http) async fn check_step(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, step)): Path<(String, usize)>,
    Query(params): Query<HashMap<String, String>>,
    Json(mut input): Input,
) -> Result<StatusCode, Error> {
    let action = if params.contains_key("record") {
        Action::Update
    } else {
        Action::Create
    };
    let resource = admin.resource(&state, &name, action).await?;
    resource.reveal_input(&state.active_admin.resources, &mut input);
    let record = params.get("record").map(String::as_str);
    let actor = admin.actor(&state);
    actor.check_step(&name, step, record, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT`: the body describes the whole record.
pub(in crate::adapters::http) async fn replace(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Json(mut input): Input,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Update).await?;
    resource.reveal_input(&state.active_admin.resources, &mut input);
    let actor = admin.actor(&state);
    let row = actor.update(&name, &id, &input, Write::Replace).await?;
    saved(&admin, &state, &name, row).await
}

/// `PATCH`: only the fields in the body change.
pub(in crate::adapters::http) async fn modify(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Json(mut input): Input,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Update).await?;
    resource.reveal_input(&state.active_admin.resources, &mut input);
    let actor = admin.actor(&state);
    let row = actor.update(&name, &id, &input, Write::Patch).await?;
    saved(&admin, &state, &name, row).await
}

/// A record just written, as the user may see it.
pub(in crate::adapters::http) async fn saved(
    admin: &Admin,
    state: &AppState,
    name: &str,
    mut row: Value,
) -> Result<Json<Value>, Error> {
    // Writing it didn't need `Read`, so don't ask for it now.
    let resource = relations::find(&state.active_admin.resources, name).ok_or(Error::NotFound)?;
    let theirs = resource.for_user(&state.ctx, &admin.pid).await;
    let theirs = admin.actor(state).with_through(theirs).await;
    let resource = &*totals::visible(admin, state, theirs).await;
    add_labels(admin, state, resource, std::slice::from_mut(&mut row)).await?;
    totals::add(admin, state, resource, std::slice::from_mut(&mut row)).await?;
    admin
        .actor(state)
        .load_through(resource, std::slice::from_mut(&mut row))
        .await?;
    let mut row = resource.present(row);
    resource.conceal_row(&mut row);
    Ok(Json(row))
}

/// `DELETE`: into the trash if the resource has one, unless `?forever=1`.
pub(in crate::adapters::http) async fn remove(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<StatusCode, Error> {
    let forever = params.get("forever").is_some_and(|f| f == "1");
    admin.actor(&state).delete(&name, &id, forever).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Out of the trash.
pub(in crate::adapters::http) async fn restore(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<StatusCode, Error> {
    admin.actor(&state).restore(&name, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The record `id` as it's stored, links included, if this user may reach it.
async fn stored(
    admin: &Admin,
    state: &AppState,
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

/// Preview a generated field through the same rules as a form write.
pub(in crate::adapters::http) async fn derive_field(
    admin: Admin,
    RequestState(state): RequestState,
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
pub(in crate::adapters::http) struct FieldActionInput {
    record: Option<String>,
    #[serde(default)]
    values: Map<String, Value>,
}

/// Run the button beside a field's input, and hand back the value to fill in.
/// Nothing is saved: the form saves it, through the usual rules.
pub(in crate::adapters::http) async fn field_action(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, key)): Path<(String, String)>,
    Json(input): Json<FieldActionInput>,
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
    let button = field.affix_action.as_ref().ok_or(Error::NotFound)?;
    let record = match &input.record {
        Some(id) => {
            let row = stored(&admin, &state, &resource, id).await?;
            if resource.trashed(&row) {
                return Err(Error::NotFound);
            }
            actor.check_record(&resource, action, &row).await?;
            if resource.locked(&row).iter().any(|f| f.key == key) {
                return Err(Error::NotFound);
            }
            Some(resource.id(id).ok_or(Error::NotFound)?)
        }
        None => None,
    };
    // Only what the form could have held, not whatever was sent.
    let mut values: Map<String, Value> = input
        .values
        .into_iter()
        .filter(|(sent, _)| {
            resource
                .fields
                .iter()
                .any(|f| &f.key == sent && f.writable())
        })
        .collect();
    resource.reveal_input(&state.active_admin.resources, &mut values);
    let refused = |message: String| Error::Invalid(Map::from_iter([(key.clone(), message.into())]));
    let value = button
        .run(crate::FieldActionContext {
            ctx: state.ctx.clone(),
            user_pid: admin.pid.clone(),
            values,
            record,
        })
        .await
        .map_err(refused)?;
    if !matches!(value, Value::String(_) | Value::Number(_)) {
        return Err(refused(
            admin.lang.messages.t("errors.field_action_value", &[]),
        ));
    }
    Ok(Json(json!({ "value": value })))
}

/// The records a `belongs_to` or many-to-many field can point to.
pub(in crate::adapters::http) async fn options(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, field)): Path<(String, String)>,
    Query(asked): Query<Asked>,
    // What the form says in the fields the choices depend on.
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Value>>, Error> {
    let owner = &*admin.resource(&state, &name, Action::Read).await?;
    let address = field.clone();
    let declared = owner
        .field_at(&field)
        .filter(|f| f.kind != crate::Kind::RecordLink);
    let (column, rest) = split_address(&field);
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
            if !rest.is_empty() {
                let list = owner.field_at(column).ok_or(Error::NotFound)?;
                for held in list.values_under(&row[column], rest) {
                    field.keep_value(held);
                }
            } else if owner.moved(&typed, row).iter().all(|f| f.key != field.key) {
                field.keep(row);
            }
        }
        // Its choices are worded under its address.
        if !rest.is_empty() {
            field.key = address;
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
                listed(&ids)
                    .filter_map(|id| other.id(&id))
                    .take(relations::MAX_NAMED)
                    .collect(),
            ),
            None => Wanted::Matching(asked.q.trim().to_string(), None),
        };
        let mut choices = relations::choices(
            &state.ctx.db,
            &state.active_admin.resources,
            target,
            true,
            &reach,
            wanted,
        )
        .await?;
        conceal_choices(other, &mut choices);
        return Ok(Json(choices));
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
    let all = &state.active_admin.resources;
    let other = relations::find(all, &target.resource).ok_or(Error::NotFound)?;
    let named = admin
        .actor(&state)
        .sees_column(other, &target.display)
        .await;
    // Naming what's chosen already isn't choosing.
    let field = owner.field_at(&address);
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
            let narrowed = owner
                .offered(field, &state.ctx, &admin.pid, record.as_ref())
                .await;
            // A record can't go under itself or what's already below it.
            let itself = asked.record.as_deref().and_then(|id| owner.id(id));
            match itself.filter(|_| owner.tree.as_ref().is_some_and(|t| t.parent == field.key)) {
                Some(id) => {
                    let mut condition = owner.not_under(&state.ctx.db, id).await?;
                    if let Some(narrowed) = narrowed {
                        condition = condition.add(narrowed);
                    }
                    Some(condition)
                }
                None => narrowed,
            }
        }
        _ => None,
    };
    if let Some(created) = asked.created {
        let id = other.id(&created).ok_or(Error::NotFound)?;
        let mut reach = other.listed(other.live(reach));
        if let Some(condition) = narrowed {
            reach = reach.and(condition);
        }
        let wanted = Wanted::These(vec![id]);
        let mut choices =
            relations::choices(&state.ctx.db, all, target, named, &reach, wanted).await?;
        conceal_choices(other, &mut choices);
        return Ok(Json(choices));
    }
    let wanted = match asked.ids {
        Some(ids) => Wanted::These(
            listed(&ids)
                .filter_map(|id| other.id(&id))
                .take(relations::MAX_NAMED)
                .collect(),
        ),
        None => Wanted::Matching(asked.q.trim().to_string(), narrowed),
    };
    let mut choices = relations::choices(&state.ctx.db, all, target, named, reach, wanted).await?;
    conceal_choices(other, &mut choices);
    Ok(Json(choices))
}

fn conceal_choices(resource: &Resource, choices: &mut [Value]) {
    for choice in choices {
        resource.conceal_row(choice);
    }
}

#[derive(Deserialize)]
pub(in crate::adapters::http) struct DeriveInput {
    record: Option<String>,
    value: Value,
}

#[derive(Deserialize)]
pub(in crate::adapters::http) struct Asked {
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
