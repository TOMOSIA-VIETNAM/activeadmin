//! `Field::count` and `Field::sum`: who gets them, and working them out.

use std::{borrow::Cow, collections::HashMap};

use sea_orm::{sea_query::SimpleExpr, DbErr};
use serde_json::Value;

use super::{auth::Admin, AppState};
use activeadmin_core::{
    resource::{relations, Tally},
    Action, Id, Resource, Rows,
};

/// `resource` without the figures this user may not have: those over records
/// they may not read, or over a column of theirs they may not see.
pub(super) async fn visible<'a>(
    admin: &Admin,
    state: &AppState,
    resource: Cow<'a, Resource>,
) -> Cow<'a, Resource> {
    let mut denied = Vec::new();
    for field in &resource.fields {
        let Some(tally) = &field.tally else {
            continue;
        };
        if !may(admin, state, tally).await {
            denied.push(field.key.clone());
        }
    }
    if denied.is_empty() {
        return resource;
    }
    let mut theirs = resource.into_owned();
    theirs.fields.retain(|f| !denied.contains(&f.key));
    theirs.sort.retain(|(key, _)| !denied.contains(key));
    Cow::Owned(theirs)
}

async fn may(admin: &Admin, state: &AppState, tally: &Tally) -> bool {
    let Some(child) = relations::find(&state.active_admin.resources, &tally.resource) else {
        return false;
    };
    if !admin.may(state, child, Action::Read).await {
        return false;
    }
    let theirs = child.for_user(&state.ctx, &admin.pid).await;
    let seen = |key: &str| theirs.fields.iter().any(|f| f.key == key);
    // A column that isn't declared is the developer's to add up.
    let kept_from_them = |key: &str| child.fields.iter().any(|f| f.key == key) && !seen(key);
    seen(&tally.key) && !tally.sum.as_deref().is_some_and(kept_from_them)
}

/// The records of `tally`'s resource that count for this user.
async fn counted<'a>(
    admin: &Admin,
    state: &'a AppState,
    tally: &Tally,
) -> Option<(&'a Resource, Rows)> {
    let child = relations::find(&state.active_admin.resources, &tally.resource)?;
    let reach = admin.rows(state, child).await;
    Some((child, child.listed(child.live(&reach))))
}

/// Put each row's figures in it.
pub(super) async fn add(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    rows: &mut [Value],
) -> Result<(), DbErr> {
    let ids: Vec<Id> = rows.iter().filter_map(|r| resource.row_id(r)).collect();
    if ids.is_empty() {
        return Ok(());
    }
    for field in &resource.fields {
        let Some(tally) = &field.tally else {
            continue;
        };
        let Some((child, among)) = counted(admin, state, tally).await else {
            continue;
        };
        let sum = tally.sum.as_deref();
        let found: HashMap<Id, Value> = child
            .repo
            .tally(&state.ctx.db, &tally.key, sum, ids.clone(), &among)
            .await?
            .into_iter()
            .collect();
        for row in rows.iter_mut() {
            let figure = resource.row_id(row).and_then(|id| found.get(&id));
            row[&field.key] = figure.cloned().unwrap_or_else(|| 0.into());
        }
    }
    Ok(())
}

/// What to order by for the figures named in `sort`.
pub(super) async fn orders(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    sort: &[(String, bool)],
) -> Result<Vec<(String, SimpleExpr)>, DbErr> {
    let backend = state.ctx.db.get_database_backend();
    let table = resource.repo.table();
    let mut orders = Vec::new();
    for (name, _) in sort {
        let tally = resource
            .fields
            .iter()
            .find(|f| &f.key == name)
            .and_then(|f| f.tally.as_ref());
        let Some(tally) = tally else {
            continue;
        };
        if let Some((child, among)) = counted(admin, state, tally).await {
            let sum = tally.sum.as_deref();
            let figure = child
                .repo
                .tally_of(backend, &tally.key, sum, &table, &among)?;
            orders.push((name.clone(), activeadmin_core::repo::subquery_value(figure)));
        }
    }
    Ok(orders)
}
