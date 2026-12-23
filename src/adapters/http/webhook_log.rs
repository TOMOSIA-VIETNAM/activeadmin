//! The attempts to deliver webhooks, as far as the viewer may see them.

use std::collections::HashMap;

use axum::{extract::Query, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{
    audit::{visible_records, Readable},
    auth::Admin,
    error::Error,
};
use crate::adapters::http::request_context::RequestState;
use crate::{webhooks, Id};

const SHOWN: usize = 25;
const BATCH: u64 = 100;
/// Most batches read for one answer, as for the audit log.
const BATCHES: usize = 10;

#[derive(Deserialize)]
pub(super) struct Asking {
    before: Option<i64>,
}

pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Query(asking): Query<Asking>,
) -> Result<Json<Value>, Error> {
    let repo = state
        .station
        .webhook_deliveries
        .as_ref()
        .ok_or(Error::NotFound)?;
    if !state
        .station
        .shows_webhook_log(&state.ctx, &admin.pid)
        .await
    {
        return Err(Error::NotFound);
    }
    let mut readable = HashMap::new();
    for resource in &state.station.resources {
        if let Some(theirs) = Readable::of(&admin, &state, resource).await {
            readable.insert(resource.name.as_str(), [theirs]);
        }
    }
    let mut before = asking.before;
    let mut entries = Vec::new();
    let mut next = None;
    'reading: for batch in 0..BATCHES {
        let attempts = webhooks::page(&**repo, &state.ctx.db, before, BATCH).await?;
        let record = |attempt: &Value| -> Option<(&str, Id)> {
            let (name, candidates) = readable.get_key_value(attempt["resource"].as_str()?)?;
            let id = candidates[0]
                .resource
                .stored_id(attempt["record_id"].as_str()?)?;
            Some((name, id))
        };
        let mut asked: HashMap<&str, Vec<Id>> = HashMap::new();
        for (name, id) in attempts.iter().filter_map(record) {
            asked.entry(name).or_default().push(id);
        }
        let mut found = HashMap::new();
        for (name, ids) in asked {
            for (id, (_, live)) in visible_records(&admin, &state, &readable[name], ids).await? {
                found.insert((name, id), live);
            }
        }
        for attempt in &attempts {
            let id = attempt["id"].as_i64().unwrap_or_default();
            before = Some(id);
            let Some((name, record)) = record(attempt) else {
                continue;
            };
            let Some(&exists) = found.get(&(name, record)) else {
                continue;
            };
            entries.push(json!({
                "id": id,
                "delivery": attempt["delivery_id"],
                "url": attempt["url"],
                "event": attempt["event"],
                "resource": name,
                "record": shown_record(&readable[name][0].resource, record),
                "exists": exists,
                "attempt": attempt["attempt"],
                "status": attempt["status"],
                "delivered": attempt["delivered"],
                "response": attempt["response"],
                "at": attempt["created_at"],
            }));
            if entries.len() == SHOWN {
                next = Some(id);
                break 'reading;
            }
        }
        if (attempts.len() as u64) < BATCH {
            break;
        }
        if batch + 1 == BATCHES {
            next = before;
        }
    }
    Ok(Json(json!({ "entries": entries, "next": next })))
}

fn shown_record(resource: &crate::Resource, id: Id) -> Value {
    if resource.ids.is_some() {
        resource.address(id).into()
    } else {
        id.into()
    }
}
