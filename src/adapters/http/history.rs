//! Showing what has happened to a record.

use crate::adapters::http::request_context::RequestState;
use activeadmin_core::id::Segment;
use activeadmin_core::Id;
use axum::{extract::Path, routing, Json, Router};
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, AppState};
use activeadmin_core::{
    history,
    resource::{relations, rich_text},
    Action, Field, Kind, Resource, Rows,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}/{id}/history", routing::get(show))
        .route(
            "/resources/{name}/{id}/history/{event}/revert",
            routing::post(revert),
        )
}

/// History includes visible fields and changes to hidden inputs. Password
/// changes appear with their values redacted.
fn listed(field: &Field) -> bool {
    !matches!(field.kind, Kind::Heading | Kind::RecordLink)
        && (field.on_show || matches!(field.kind, Kind::Password | Kind::Hidden))
}

/// A stored change as it may be shown.
pub(super) fn readable(resource: &Resource, key: &str, change: &Value) -> Value {
    let is = |kind| {
        resource
            .fields
            .iter()
            .any(|f| f.key == key && f.kind == kind)
    };
    // A column another resource shows as text may be this one's password.
    if is(Kind::Password) {
        return Value::Null;
    }
    if let Some(field) = resource.fields.iter().find(|field| field.key == key) {
        if let Value::Array(sides) = change {
            if field.as_html {
                return sides
                    .iter()
                    .map(|side| match side {
                        Value::String(text) => {
                            rich_text::plain_text(&rich_text::clean(text)).into()
                        }
                        other => other.clone(),
                    })
                    .collect::<Vec<Value>>()
                    .into();
            }
            if field.has_value_mapping() {
                return sides
                    .iter()
                    .map(|side| field.option_value(side).into_owned())
                    .collect::<Vec<Value>>()
                    .into();
            }
        }
    }
    let list = resource.fields.iter().find(|f| f.key == key && f.is_list());
    if let (Some(field), Value::Array(sides)) = (list, change) {
        return compared(sides.iter().map(|side| shown_items(field, side)).collect());
    }
    match change {
        // Formatted text is compared by its words. When only the formatting
        // changed, two identical lines would say nothing.
        Value::Array(sides) if is(Kind::RichText) => compared(
            sides
                .iter()
                .map(|side| match side {
                    Value::String(html) => rich_text::plain_text(html).into(),
                    other => other.clone(),
                })
                .collect(),
        ),
        _ => change.clone(),
    }
}

/// The two sides of a change as words, or nothing when the words are the same.
fn compared(words: Vec<Value>) -> Value {
    if words.windows(2).all(|pair| pair[0] == pair[1]) {
        Value::Null
    } else {
        words.into()
    }
}

/// `items` of `list` as far as they are declared, their formatted text as
/// words.
fn shown_items(list: &Field, items: &Value) -> Value {
    let mut items = items.clone();
    list.keep_declared(&mut items);
    plain_items(list, &mut items);
    items
}

fn plain_items(list: &Field, items: &mut Value) {
    for item in items.as_array_mut().into_iter().flatten() {
        let (parts, item) = if list.kind == Kind::Blocks {
            let Some(block) = list.block_of(item) else {
                continue;
            };
            (&block.look.list.fields, &mut item["data"])
        } else {
            (&list.look.list.fields, item)
        };
        for part in parts {
            let Some(value) = item.get_mut(&part.key) else {
                continue;
            };
            if part.is_list() {
                plain_items(part, value);
            } else if part.kind == Kind::RichText {
                if let Some(html) = value.as_str() {
                    *value = rich_text::plain_text(html).into();
                }
            }
        }
    }
}

/// Take links to rows the user can't reach out of many-to-many changes.
pub(super) async fn hide_unseen_links(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    entries: &mut [Value],
) -> Result<(), Error> {
    let targets = admin.target_rows(state, resource).await;
    admin
        .actor(state)
        .hide_unseen_references(resource, entries)
        .await?;
    for field in &resource.fields {
        let (Some(_), Some(target)) = (&field.link, &field.target) else {
            continue;
        };
        let Some(reach) = targets.get(target.resource.as_str()) else {
            continue;
        };
        let Some(other) = relations::find(&state.active_admin.resources, &target.resource) else {
            continue;
        };
        if matches!(reach, Rows::All) {
            continue;
        }
        for entry in entries.iter_mut() {
            let Some(sides) = entry["changes"][&field.key].as_array_mut() else {
                continue;
            };
            for side in sides.iter_mut().filter_map(Value::as_array_mut) {
                let kind = other.id_kind();
                let ids: Vec<Id> = side.iter().filter_map(|id| kind.read(id)).collect();
                let wanted = ids.len() as u64;
                let seen = other
                    .repo
                    .pick(&state.ctx.db, Some(ids), wanted, reach)
                    .await?;
                side.retain(|id| seen.iter().any(|row| row["id"] == *id));
            }
        }
    }
    Ok(())
}

pub(super) fn action_label<'a>(
    admin: &Admin,
    resource: &Resource,
    stored: &'a str,
) -> (&'a str, Option<String>) {
    let Some(key) = stored.strip_prefix("action:") else {
        return (stored, None);
    };
    let label = resource
        .actions
        .iter()
        .find(|action| action.key == key)
        .map_or_else(
            || key.to_string(),
            |action| {
                admin
                    .lang
                    .messages
                    .action_label(resource, key, &action.label)
            },
        );
    ("action", Some(label))
}

/// What has happened to one record, newest first.
pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<Json<Vec<Value>>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let repo = state.active_admin.history.as_ref().ok_or(Error::NotFound)?;
    let (id, subject) = admin.record(&state, resource, &id).await?;
    admin
        .actor(&state)
        .check_record(resource, Action::Read, &subject)
        .await?;
    let table = history::subject(state.active_admin.base(), resource.repo.table());
    let rows = history::of(&**repo, &state.ctx.db, table, id).await?;
    let names = history::names(&state.ctx, state.active_admin.user_name.as_ref(), &rows).await;

    let may_edit = admin.may(&state, resource, Action::Update).await;
    let entries: Vec<Value> = rows
        .iter()
        .map(|row| {
            let stored = row["action"].as_str().unwrap_or_default();
            let (action, label) = action_label(&admin, resource, stored);
            // Only what this resource shows: the table may hold changes made
            // through another one that shows more.
            let changes: Map<String, Value> = row["changes"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| resource.fields.iter().any(|f| {
                    &f.key == *key && listed(f) &&
                        (resource.comments.is_none() || (f.on_show && f.show_when.is_none()
                            && f.target.is_none() && f.reference.is_none()
                            && f.through.is_none() && f.kind != Kind::Hidden))
                }))
                .map(|(key, change)| (key.clone(), readable(resource, key, change)))
                .collect();
            let all_changes_visible = resource.comments.is_none() || row["changes"].as_object()
                .is_some_and(|all| all.len() == changes.len());
            let pid = row["user_pid"].as_str().unwrap_or_default();
            json!({
                "id": event_json(&state, &row["id"]),
                "action": action,
                "label": label,
                "user": names.get(pid).map_or(pid, String::as_str),
                "at": row["created_at"],
                "changes": changes,
                "revertible": may_edit && all_changes_visible && activeadmin_core::write::revertible(resource, stored, &row["changes"]),
            })
        })
        .collect();
    let mut entries = entries;
    hide_unseen_links(&admin, &state, resource, &mut entries).await?;
    for entry in &mut entries {
        conceal_changes(resource, &mut entry["changes"]);
    }
    Ok(Json(entries))
}

pub(super) fn conceal_changes(resource: &Resource, changes: &mut Value) {
    let Some(changes) = changes.as_object_mut() else {
        return;
    };
    for field in &resource.fields {
        let Some(sides) = changes.get_mut(&field.key).and_then(Value::as_array_mut) else {
            continue;
        };
        if !matches!(
            field.kind,
            Kind::BelongsTo | Kind::ManyToMany | Kind::BelongsToAny
        ) {
            continue;
        }
        for side in sides {
            let mut row = json!({ field.key.clone(): side.clone() });
            resource.conceal_row(&mut row);
            *side = row[&field.key].clone();
        }
    }
}

/// Take back one edit of a record.
pub(super) async fn revert(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, event)): Path<(String, Segment, String)>,
) -> Result<Json<Value>, Error> {
    let event = event_id(&state, &event).ok_or(Error::NotFound)?;
    let row = admin.actor(&state).revert(&name, &id, event).await?;
    super::records::saved(&admin, &state, &name, row).await
}

pub(super) fn event_json(state: &AppState, id: &Value) -> Value {
    match (state.active_admin.obfuscate_ids.as_ref(), id.as_i64()) {
        (Some(coder), Some(n)) => coder.encode(n).map_or_else(|| id.clone(), Into::into),
        _ => id.clone(),
    }
}

pub(super) fn event_id(state: &AppState, text: &str) -> Option<i64> {
    match &state.active_admin.obfuscate_ids {
        Some(coder) => coder.decode(text),
        None => text.parse().ok(),
    }
}
