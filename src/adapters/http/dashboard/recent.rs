use std::collections::HashMap;

use sea_orm::DbErr;
use serde_json::{json, Value};

use crate::{history, Action, Id, Resource, Rows};

use super::super::{auth::Admin, history::action_label, StationState};

const SHOWN: usize = 10;
const BATCH: u64 = 50;

/// History identifies a table, which can have multiple resource pages. Use
/// the first page in declaration order that currently allows the record.
pub(super) async fn load(admin: &Admin, state: &StationState) -> Result<Vec<Value>, DbErr> {
    let Some(repo) = &state.station.history else {
        return Ok(Vec::new());
    };
    let mut resources: HashMap<String, Vec<(Resource, Rows)>> = HashMap::new();
    for resource in &state.station.resources {
        if admin.may(state, resource, Action::Read).await {
            let resource = resource.for_user(&state.ctx, &admin.pid).await.into_owned();
            let rows = resource.live(&admin.rows(state, &resource).await);
            if !matches!(rows, Rows::None) {
                resources
                    .entry(history::subject(
                        state.station.base(),
                        resource.repo.table(),
                    ))
                    .or_default()
                    .push((resource, rows));
            }
        }
    }
    if resources.is_empty() {
        return Ok(Vec::new());
    }
    let tables: Vec<_> = resources.keys().cloned().map(Into::into).collect();
    let mut offset = 0;
    let mut items = Vec::new();
    while items.len() < SHOWN {
        let events = history::by_user(
            &**repo,
            &state.ctx.db,
            &admin.pid,
            tables.clone(),
            offset,
            BATCH,
        )
        .await?;
        let mut subjects: HashMap<&str, Vec<Id>> = HashMap::new();
        for event in &events {
            if let (Some(table), Some(id)) =
                (event["subject_table"].as_str(), subject(&resources, event))
            {
                subjects.entry(table).or_default().push(id);
            }
        }
        let mut links = HashMap::new();
        for (table, mut ids) in subjects {
            ids.sort_unstable();
            ids.dedup();
            let Some(readable) = resources.get(table) else {
                continue;
            };
            for (resource, reach) in readable {
                let asked = ids
                    .iter()
                    .copied()
                    .filter(|id| resource.takes(*id) && !links.contains_key(&(table, *id)))
                    .collect::<Vec<_>>();
                if asked.is_empty() {
                    continue;
                }
                for row in resource
                    .repo
                    .pick(&state.ctx.db, Some(asked), 0, reach)
                    .await?
                {
                    if let Some(id) = resource.row_id(&row) {
                        let title = resource.title.as_ref().and_then(|key| {
                            let title_field =
                                resource.fields.iter().find(|field| &field.key == key);
                            if title_field
                                .and_then(|field| field.show_when.as_ref())
                                .is_some_and(|rule| !rule.holds(&row))
                            {
                                return None;
                            }
                            match &row[key] {
                                Value::String(text) if !text.trim().is_empty() => {
                                    Some(text.clone())
                                }
                                Value::Number(number) => Some(number.to_string()),
                                _ => None,
                            }
                        });
                        links.insert((table, id), (resource, title));
                    }
                }
            }
        }
        for event in &events {
            let Some(table) = event["subject_table"].as_str() else {
                continue;
            };
            let Some(id) = subject(&resources, event) else {
                continue;
            };
            let Some((resource, title)) = links.get(&(table, id)) else {
                continue;
            };
            let (action, label) = action_label(
                admin,
                resource,
                event["action"].as_str().unwrap_or_default(),
            );
            items.push(json!({
                "key": event["id"], "record": resource.shown(id), "title": title, "resource": resource.name,
                "resource_label": admin.lang.messages.resource_label(resource),
                "action": action, "label": label, "at": event["created_at"],
            }));
            if items.len() == SHOWN {
                break;
            }
        }
        if (events.len() as u64) < BATCH {
            break;
        }
        offset += BATCH;
    }
    Ok(items)
}

/// The record an event is about, read as its table's ids are.
fn subject(resources: &HashMap<String, Vec<(Resource, Rows)>>, event: &Value) -> Option<Id> {
    let (resource, _) = resources.get(event["subject_table"].as_str()?)?.first()?;
    resource.id_kind().read(&event["subject_id"])
}
