//! Running a resource's custom actions.

use crate::Id;
use std::collections::HashMap;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, StationState};
use crate::{
    resource::{validate_input, ActionContext},
    Action, CustomAction, Resource,
};

/// Most records one run, or one bulk edit, may cover.
pub(super) const MAX_RECORDS: usize = 500;

#[derive(Deserialize)]
pub(super) struct Chosen {
    ids: Vec<Id>,
    /// What was typed into the action's form.
    #[serde(default)]
    input: Map<String, Value>,
    /// The text typed to confirm it.
    #[serde(default)]
    confirmation: String,
}

pub(super) async fn run(
    admin: Admin,
    State(state): State<StationState>,
    Path((name, key)): Path<(String, String)>,
    headers: HeaderMap,
    Json(chosen): Json<Chosen>,
) -> Result<Json<Value>, Error> {
    let Chosen {
        mut ids,
        input,
        confirmation,
    } = chosen;
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let action = resource
        .actions
        .iter()
        .find(|a| a.key == key)
        .ok_or(Error::NotFound)?;
    if !admin.may(&state, resource, action.requires).await
        || !action.allows(&state.ctx, &admin.pid).await
    {
        return Err(Error::NotAllowed);
    }
    if let Some(text) = action.confirm_text.as_deref() {
        if confirmation != text {
            let message = admin
                .lang
                .messages
                .t("errors.confirmation", &[("text", text)]);
            // Not a field key, so it can't be taken for one of the inputs.
            return Err(Error::Invalid(Map::from_iter([(
                "_confirmation".to_string(),
                message.into(),
            )])));
        }
    }
    ids.sort_unstable();
    ids.dedup();
    // Run on the records that allow it, and say how many didn't.
    let refused = if !action.standalone {
        refuse(&admin, &state, resource, action, &mut ids).await?
    } else if ids.is_empty() {
        Vec::new()
    } else {
        return Err(Error::BadSelection);
    };
    let input = validate_input(resource, &action.fields, &input, &admin.lang.messages)
        .map_err(Error::Invalid)?;
    let context = ActionContext {
        ctx: state.ctx.clone(),
        user_pid: admin.pid.clone(),
        locale: admin.lang.code.to_string(),
        headers: without_credentials(&headers),
        ids: ids.clone(),
        input,
    };
    let mut message = action.run(context).await.map_err(Error::ActionFailed)?;
    if !refused.is_empty() {
        let count = refused.len().to_string();
        let skipped = admin.lang.messages.t("list.skipped", &[("count", &count)]);
        message = format!("{message} {skipped}").trim_start().to_string();
    }
    let done = format!("action:{key}");
    for id in ids {
        admin.actor(&state).note(resource, id, &done, None).await;
    }
    Ok(Json(json!({ "message": message, "skipped": refused })))
}

/// Take out of `ids`, the chosen records, those the action may not run on,
/// and return them.
async fn refuse(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    action: &CustomAction,
    ids: &mut Vec<Id>,
) -> Result<Vec<Id>, Error> {
    if ids.is_empty() || ids.len() > MAX_RECORDS || !ids.iter().all(|id| resource.takes(*id)) {
        return Err(Error::BadSelection);
    }
    let reach = admin.rows(state, resource).await;
    let found = resource
        .repo
        .pick(&state.ctx.db, Some(ids.clone()), MAX_RECORDS as u64, &reach)
        .await?;
    if found.len() != ids.len() {
        return Err(Error::NotFound);
    }
    let mut refused = Vec::new();
    for record in &found {
        let may = resource.allows_record(&state.ctx, &admin.pid, action.requires, record);
        if resource.trashed(record) || !action.applies_to(record) || !may.await {
            refused.extend(Id::from_json(&record["id"]));
        }
    }
    ids.retain(|id| !refused.contains(id));
    if ids.is_empty() {
        return Err(Error::RecordNotAllowed);
    }
    Ok(refused)
}

/// The headers an action may look at.
fn without_credentials(headers: &HeaderMap) -> HashMap<String, String> {
    headers
        .iter()
        .filter(|(name, _)| *name != header::AUTHORIZATION && *name != header::COOKIE)
        .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_string())))
        .collect()
}
