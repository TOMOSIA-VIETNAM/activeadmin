//! `Field::through`: who gets the column of a linked record, and fetching it.

use std::{borrow::Cow, collections::HashMap};

use sea_orm::DbErr;
use serde_json::Value;

use super::{auth::Admin, StationState};
use crate::{
    resource::{relations, Through},
    Action, Id, Resource,
};

/// The resource a `belongs_to` field of `resource` points at.
fn other<'a>(
    state: &'a StationState,
    resource: &Resource,
    through: &Through,
) -> Option<&'a Resource> {
    let target = resource
        .fields
        .iter()
        .find(|f| f.key == through.key)?
        .target
        .as_ref()?;
    relations::find(&state.station.resources, &target.resource)
}

/// `resource` without the fields of linked records this user may not have:
/// those of a resource they may not read, or a column of it they may not see.
pub(super) async fn visible<'a>(
    admin: &Admin,
    state: &StationState,
    resource: Cow<'a, Resource>,
) -> Cow<'a, Resource> {
    let mut denied = Vec::new();
    for field in &resource.fields {
        let Some(through) = &field.through else {
            continue;
        };
        if !may(admin, state, &resource, through).await {
            denied.push(field.key.clone());
        }
    }
    if denied.is_empty() {
        return resource;
    }
    let mut theirs = resource.into_owned();
    theirs.fields.retain(|f| !denied.contains(&f.key));
    Cow::Owned(theirs)
}

async fn may(admin: &Admin, state: &StationState, resource: &Resource, through: &Through) -> bool {
    let Some(linked) = other(state, resource, through) else {
        return false;
    };
    if !admin.may(state, linked, Action::Read).await {
        return false;
    }
    let theirs = linked.for_user(&state.ctx, &admin.pid).await;
    theirs.fields.iter().any(|f| f.key == through.column)
}

/// Put each row's linked values in it.
pub(super) async fn add(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    rows: &mut [Value],
) -> Result<(), DbErr> {
    for field in &resource.fields {
        let Some(through) = &field.through else {
            continue;
        };
        let Some(linked) = other(state, resource, through) else {
            continue;
        };
        let mut ids: Vec<Id> = rows
            .iter()
            .filter_map(|row| Id::from_json(&row[&through.key]))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            continue;
        }
        // What the user may reach there, without what's in its trash.
        let reach = admin.rows(state, linked).await;
        let among = linked.listed(linked.live(&reach));
        let limit = ids.len() as u64;
        let found: HashMap<Id, Value> = linked
            .repo
            .pick(&state.ctx.db, Some(ids), limit, &among)
            .await?
            .into_iter()
            .filter_map(|row| Some((Id::from_json(&row["id"])?, row[&through.column].clone())))
            .collect();
        for row in rows.iter_mut() {
            let value = Id::from_json(&row[&through.key]).and_then(|id| found.get(&id));
            row[&field.key] = value.cloned().unwrap_or(Value::Null);
        }
    }
    Ok(())
}
