//! Everything in the history on one page, as far as the viewer may see it.

use std::collections::{HashMap, HashSet};

use axum::{extract::Query, routing, Json, Router};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{
    auth::Admin,
    error::Error,
    history::{action_label, conceal_changes, event_id, event_json, hide_unseen_links, readable},
};
use crate::adapters::http::{request_context::RequestState, AppState};
use activeadmin_core::{history, write::revertible, Action, Id, Kind, Resource, Rows};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/history", routing::get(show))
}

const SHOWN: usize = 25;
const BATCH: u64 = 100;
/// Most batches read for one answer. A viewer who may see little of a long
/// history gets a short page and a link to go on, not a slow request.
const BATCHES: usize = 10;

#[derive(Deserialize)]
pub(super) struct Asking {
    user: Option<String>,
    resource: Option<String>,
    action: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    before: Option<String>,
}

/// A resource the viewer can read, as they have it.
pub(super) struct Readable {
    pub(super) resource: Resource,
    rows: Rows,
    may_edit: bool,
}

impl Readable {
    /// `resource` as the viewer may read it, unless they may not at all or no
    /// record of it is within their reach.
    pub(super) async fn of(admin: &Admin, state: &AppState, resource: &Resource) -> Option<Self> {
        if !admin.may(state, resource, Action::Read).await {
            return None;
        }
        let may_edit = admin.may(state, resource, Action::Update).await;
        let theirs = resource.for_user(&state.ctx, &admin.pid).await.into_owned();
        let rows = admin.rows(state, &theirs).await;
        (!matches!(rows, Rows::None)).then_some(Self {
            resource: theirs,
            rows,
            may_edit,
        })
    }
}

/// Which of the records `ids` the viewer may read about: for each, the first of
/// `candidates` that lets them, and whether it is still there.
pub(super) async fn visible_records<'r>(
    admin: &Admin,
    state: &AppState,
    candidates: &'r [Readable],
    mut ids: Vec<Id>,
) -> Result<HashMap<Id, (&'r Readable, bool)>, Error> {
    ids.sort_unstable();
    ids.dedup();
    let db = &state.ctx.db;
    let mut found = HashMap::new();
    for readable in candidates {
        let resource = &readable.resource;
        let wanted: Vec<Id> = ids
            .iter()
            .copied()
            .filter(|id| resource.takes(*id))
            .filter(|id| !found.contains_key(id))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let rows = resource
            .repo
            .pick(db, Some(wanted.clone()), 0, &readable.rows)
            .await?;
        let mut present = HashSet::new();
        for row in rows {
            let Some(id) = resource.row_id(&row) else {
                continue;
            };
            present.insert(id);
            if resource
                .allows_record(&state.ctx, &admin.pid, Action::Read, &row)
                .await
            {
                found.insert(id, (readable, !resource.trashed(&row)));
            }
        }
        // A record that is gone has no row to check the rules on, so only
        // someone no rule narrows gets to read about it.
        if matches!(readable.rows, Rows::All) && !resource.has_record_rule() {
            for id in wanted.into_iter().filter(|id| !present.contains(id)) {
                found.insert(id, (readable, false));
            }
        }
    }
    Ok(found)
}

/// The record an event is about, read as its table's ids are.
fn subject(tables: &HashMap<String, Vec<Readable>>, event: &Value) -> Option<Id> {
    let readable = tables.get(event["subject_table"].as_str()?)?.first()?;
    readable.resource.id_kind().read(&event["subject_id"])
}

fn filled(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.is_empty())
}

pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Query(asking): Query<Asking>,
) -> Result<Json<Value>, Error> {
    let repo = state.active_admin.history.as_ref().ok_or(Error::NotFound)?;
    if !state
        .active_admin
        .shows_audit_log(&state.ctx, &admin.pid)
        .await
    {
        return Err(Error::NotFound);
    }
    let db = &state.ctx.db;
    let chosen = filled(asking.resource);
    let mut offered = Vec::new();
    // History names a table, which several resources may show.
    let mut tables: HashMap<String, Vec<Readable>> = HashMap::new();
    for resource in &state.active_admin.resources {
        if !admin.may(&state, resource, Action::Read).await {
            continue;
        }
        offered.push(json!({
            "name": resource.name,
            "label": admin.lang.messages.resource_label(resource),
        }));
        if chosen.as_ref().is_some_and(|name| name != &resource.name) {
            continue;
        }
        if let Some(readable) = Readable::of(&admin, &state, resource).await {
            tables
                .entry(history::subject(
                    state.active_admin.base(),
                    readable.resource.repo.table(),
                ))
                .or_default()
                .push(readable);
        }
    }

    let mut asked = history::Asked {
        tables: tables.keys().cloned().map(Into::into).collect(),
        user_pid: filled(asking.user),
        action: filled(asking.action),
        from: asking.from.map(|day| format!("{day}T00:00:00Z")),
        to: asking.to.map(|day| format!("{day}T23:59:59Z")),
        before: asking
            .before
            .as_deref()
            .and_then(|text| event_id(&state, text)),
    };
    let mut entries = Vec::new();
    let mut next = None;
    'reading: for batch in 0..BATCHES {
        if asked.tables.is_empty() {
            break;
        }
        let events = history::page(&**repo, db, &asked, BATCH).await?;
        let mut subjects: HashMap<&str, Vec<Id>> = HashMap::new();
        for event in &events {
            if let (Some(table), Some(id)) =
                (event["subject_table"].as_str(), subject(&tables, event))
            {
                subjects.entry(table).or_default().push(id);
            }
        }
        let mut found: HashMap<(String, Id), (&Readable, bool)> = HashMap::new();
        for (table, ids) in subjects {
            let candidates = tables.get(table).map_or(&[][..], Vec::as_slice);
            for (id, seen) in visible_records(&admin, &state, candidates, ids).await? {
                found.insert((table.to_string(), id), seen);
            }
        }
        let names =
            history::names(&state.ctx, state.active_admin.user_name.as_ref(), &events).await;
        for event in &events {
            let event_id = event["id"].as_i64().unwrap_or_default();
            asked.before = Some(event_id);
            let (Some(table), Some(id)) =
                (event["subject_table"].as_str(), subject(&tables, event))
            else {
                continue;
            };
            let Some((seen, live)) = found.get(&(table.to_string(), id)) else {
                continue;
            };
            let resource = &seen.resource;
            let stored = event["action"].as_str().unwrap_or_default();
            let (action, label) = action_label(&admin, resource, stored);
            let changes: Map<String, Value> = event["changes"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(key, change)| {
                    let field = resource.fields.iter().find(|f| &f.key == key)?;
                    let listed = !matches!(field.kind, Kind::Heading | Kind::RecordLink)
                        && (field.on_show || matches!(field.kind, Kind::Password | Kind::Hidden));
                    listed.then(|| (key.clone(), readable(resource, key, change)))
                })
                .collect();
            let pid = event["user_pid"].as_str().unwrap_or_default();
            let mut entry = [json!({
                "id": event_json(&state, &event["id"]),
                "action": action,
                "label": label,
                "user": names.get(pid).map_or(pid, String::as_str),
                "user_pid": pid,
                "at": event["created_at"],
                "changes": changes,
                "resource": resource.name,
                "record": resource.shown(id),
                "exists": live,
                "revertible": *live
                    && seen.may_edit
                    && revertible(resource, stored, &event["changes"]),
            })];
            hide_unseen_links(&admin, &state, resource, &mut entry).await?;
            let [mut entry] = entry;
            conceal_changes(resource, &mut entry["changes"]);
            entries.push(entry);
            if entries.len() == SHOWN {
                next = Some(event_json(&state, &event["id"]));
                break 'reading;
            }
        }
        if (events.len() as u64) < BATCH {
            break;
        }
        if batch + 1 == BATCHES {
            next = asked.before.map(|id| event_json(&state, &json!(id)));
        }
    }
    Ok(Json(json!({
        "entries": entries,
        "next": next,
        "resources": offered,
    })))
}
