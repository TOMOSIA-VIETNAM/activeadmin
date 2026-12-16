//! Running a resource's custom actions.

use crate::Id;
use std::collections::HashMap;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, jobs, StationState};
use crate::{
    resource::{validate_input, ActionContext, ActionResult, MOST_RECORDS_IN_BACKGROUND},
    Action, CustomAction, Resource,
};

/// Most records one run, or one bulk edit, may cover.
pub(super) const MAX_RECORDS: usize = 500;

/// The largest file an action may hand over. It travels in the reply itself,
/// as a plain link couldn't send the token.
const MAX_DOWNLOAD: usize = 10 * 1024 * 1024;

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
    if action.background {
        return queue(
            state.clone(),
            admin.clone(),
            resource,
            action,
            ids,
            input,
            &headers,
            refused,
        );
    }
    let context = ActionContext {
        ctx: state.ctx.clone(),
        user_pid: admin.pid.clone(),
        locale: admin.lang.code.to_string(),
        headers: without_credentials(&headers),
        ids: ids.clone(),
        input,
    };
    let ActionResult {
        mut message,
        mut feedback,
        redirect,
        download,
    } = action.run(context).await.map_err(Error::ActionFailed)?;
    if !refused.is_empty() {
        let count = refused.len().to_string();
        let skipped = admin.lang.messages.t("list.skipped", &[("count", &count)]);
        message = format!("{message} {skipped}").trim_start().to_string();
        if !feedback.is_empty() {
            feedback.push(crate::resource::ActionFeedback {
                tone: crate::resource::FeedbackTone::Warning,
                message: skipped.trim().to_owned(),
            });
        }
    }
    let done = format!("action:{key}");
    for id in ids {
        admin.actor(&state).note(resource, id, &done, None).await;
    }
    let mut reply = json!({ "message": message, "skipped": refused });
    if !feedback.is_empty() {
        reply["feedback"] = json!(feedback);
    }
    // It has run and is noted; only what it sent back is at fault.
    let unusable = |what: &str| {
        tracing::error!("admin action `{key}` of `{name}` {what}");
        Error::ActionFailed(admin.lang.messages.t("errors.action_result", &[]))
    };
    if let Some(to) = redirect {
        if !followable(&to) {
            return Err(unusable(&format!("redirects to `{to}`")));
        }
        reply["redirect"] = to.into();
    }
    if let Some((file, bytes)) = download {
        if bytes.len() > MAX_DOWNLOAD {
            return Err(unusable("hands over a file of more than 10 MiB"));
        }
        reply["download"] = json!({ "name": file, "data": STANDARD.encode(bytes) });
    }
    Ok(Json(reply))
}

/// Queue the action for the background and answer at once.
#[allow(clippy::too_many_arguments)]
fn queue(
    state: StationState,
    admin: Admin,
    resource: &Resource,
    action: &CustomAction,
    ids: Vec<Id>,
    input: Map<String, Value>,
    headers: &HeaderMap,
    refused: Vec<Id>,
) -> Result<Json<Value>, Error> {
    let messages = admin.lang.messages.clone();
    let label = messages.action_label(resource, &action.key, &action.label);
    let mut message = messages.t("jobs.queued", &[("label", &label)]);
    if !refused.is_empty() {
        let count = refused.len().to_string();
        message = format!(
            "{message} {}",
            messages.t("list.skipped", &[("count", &count)])
        );
    }
    let plan = jobs::Plan {
        ids,
        input,
        headers: without_credentials(headers),
        locale: admin.lang.code.to_string(),
        label,
    };
    let job = jobs::start(state, admin, resource.clone(), action.clone(), plan);
    Ok(Json(json!({
        "message": message,
        "skipped": refused,
        "queued": true,
        "job": job,
    })))
}

/// Whether the interface may be sent to `to`: a path on this server, or a web
/// address. Never `javascript:` and the like.
fn followable(to: &str) -> bool {
    // Browsers drop tabs and newlines, and read `\` as `/`.
    if to.chars().any(|c| c.is_control() || c == '\\') {
        return false;
    }
    let path = to.starts_with('/') && !to.starts_with("//");
    path || to.starts_with("https://") || to.starts_with("http://")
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
    // A run in the background may cover many more.
    let most = if action.background {
        MOST_RECORDS_IN_BACKGROUND
    } else {
        MAX_RECORDS
    };
    if ids.is_empty() || ids.len() > most || !ids.iter().all(|id| resource.takes(*id)) {
        return Err(Error::BadSelection);
    }
    let reach = admin.rows(state, resource).await;
    let found = resource
        .repo
        .pick(&state.ctx.db, Some(ids.clone()), most as u64, &reach)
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

#[cfg(test)]
mod tests {
    use super::followable;

    #[test]
    fn only_paths_and_web_addresses_are_followed() {
        for to in ["/admin/orders/12", "/reports?id=1", "https://example.com/a"] {
            assert!(followable(to), "{to}");
        }
        for to in [
            "javascript:alert(1)",
            "data:text/html,hi",
            "//example.com",
            "/\\example.com",
            "/\t/example.com",
            "orders/12",
            "",
        ] {
            assert!(!followable(to), "{to}");
        }
    }
}
