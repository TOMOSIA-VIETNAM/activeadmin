//! Resolve links to the typed resource the current viewer can open.

use std::collections::HashMap;

use serde_json::Value;

use activeadmin_core::{Action, Id, Kind, Resource};

use super::super::{auth::Admin, error::Error, AppState};
use activeadmin_core::resource::relations;

pub(in crate::adapters::http) async fn destinations<'a>(
    admin: &Admin,
    state: &'a AppState,
    source: &Resource,
    mut ids: Vec<Id>,
) -> Result<HashMap<Id, &'a str>, Error> {
    if ids.is_empty() || source.singleton || source.discriminator.is_some() {
        return Ok(HashMap::new());
    }
    ids.sort_unstable();
    ids.dedup();
    let mut resolved: HashMap<Id, Option<&str>> = HashMap::new();
    for child in state
        .active_admin
        .resources
        .iter()
        .filter(|other| other.discriminator.is_some() && source.shares_table(other))
    {
        if !admin.may(state, child, Action::Read).await {
            continue;
        }
        let rows = child.live(&admin.rows(state, child).await);
        for batch in ids.chunks(500) {
            let found = child
                .repo
                .pick(
                    &state.ctx.db,
                    Some(batch.to_vec()),
                    batch.len() as u64,
                    &rows,
                )
                .await?;
            for id in found.iter().filter_map(|row| child.row_id(row)) {
                resolved
                    .entry(id)
                    .and_modify(|route| *route = None)
                    .or_insert(Some(&child.name));
            }
        }
    }
    Ok(resolved
        .into_iter()
        .filter_map(|(id, route)| route.map(|name| (id, name)))
        .collect())
}

pub(super) async fn attach(
    admin: &Admin,
    state: &AppState,
    source: &Resource,
    rows: &mut [Value],
) -> Result<(), Error> {
    for row in rows.iter_mut().filter_map(Value::as_object_mut) {
        row.remove("_record_resource");
        row.remove("_association_resources");
    }
    if state
        .active_admin
        .resources
        .iter()
        .all(|resource| resource.discriminator.is_none())
    {
        return Ok(());
    }
    let ids = rows
        .iter()
        .filter(|row| !source.trashed(row))
        .filter_map(|row| source.row_id(row))
        .collect();
    let own = destinations(admin, state, source, ids).await?;
    for row in rows.iter_mut() {
        if let Some(name) = source.row_id(row).and_then(|id| own.get(&id)) {
            row["_record_resource"] = (*name).into();
        }
    }
    for field in &source.fields {
        if !matches!(
            field.kind,
            Kind::BelongsTo | Kind::RecordLink | Kind::ManyToMany
        ) {
            continue;
        }
        let Some(target) = field
            .target
            .as_ref()
            .and_then(|target| relations::find(&state.active_admin.resources, &target.resource))
        else {
            continue;
        };
        // The label lookup has already checked the relationship's own target and row scope.
        let ids = rows
            .iter()
            .flat_map(|row| linked_ids(row, target, &field.key))
            .collect();
        let links = destinations(admin, state, target, ids).await?;
        if links.is_empty() {
            continue;
        }
        for row in rows.iter_mut() {
            let names: serde_json::Map<String, Value> = linked_ids(row, target, &field.key)
                .filter_map(|id| links.get(&id).map(|name| (id.to_string(), (*name).into())))
                .collect();
            if !names.is_empty() {
                row["_association_resources"][&field.key] = names.into();
            }
        }
    }
    Ok(())
}

fn linked_ids<'a>(row: &'a Value, target: &Resource, field: &str) -> impl Iterator<Item = Id> + 'a {
    let kind = target.id_kind();
    let value = &row[field];
    let values = if row["_labels"].get(field).is_none() {
        &[]
    } else {
        value
            .as_array()
            .map_or_else(|| std::slice::from_ref(value), Vec::as_slice)
    };
    values.iter().filter_map(move |value| kind.read(value))
}
