//! Running a resource's custom actions.

use crate::adapters::http::request_context::RequestState;
use activeadmin_core::id::listed;
use activeadmin_core::Id;
use std::collections::HashMap;

use axum::{
    extract::{DefaultBodyLimit, Path, Query},
    http::{header, HeaderMap},
    routing, Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{action_steps::Owner, auth::Admin, error::Error, files, jobs, meta, AppState};
use activeadmin_core::{
    resource::{
        relations, safe_name, validate_input, ActionContext, ActionFile, ActionResult,
        MOST_RECORDS_IN_BACKGROUND,
    },
    Action, ActionParent, ActiveAdmin, CustomAction, Field, FileAction, Kind, Resource, Rows,
};
use uuid::Uuid;

/// Room for every file an action may be given, as text in its body.
fn size_limit(active_admin: &ActiveAdmin) -> usize {
    let limit = active_admin
        .resources
        .iter()
        .flat_map(|resource| &resource.actions)
        .map(|action| {
            action
                .fields
                .iter()
                .filter(|field| field.holds_files())
                .map(|field| field.size_limit().div_ceil(3).saturating_mul(4))
                .fold(0u64, u64::saturating_add)
        })
        .max()
        .unwrap_or(0)
        .saturating_add(2 * 1024 * 1024);
    usize::try_from(limit).unwrap_or(usize::MAX)
}

pub(super) fn routes(active_admin: &ActiveAdmin) -> Router<AppState> {
    Router::new()
        .route(
            "/resources/{name}/actions/{key}",
            routing::post(run).layer(DefaultBodyLimit::max(size_limit(active_admin))),
        )
        .route(
            "/resources/{name}/actions/{key}/options/{field}",
            routing::get(options),
        )
}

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
    #[serde(default)]
    files: HashMap<String, Uploaded>,
    continuation: Option<Uuid>,
    parent: Option<ActionParent>,
}

#[derive(Deserialize)]
struct Uploaded {
    name: String,
    data: String,
}

pub(super) async fn run(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, key)): Path<(String, String)>,
    headers: HeaderMap,
    Json(mut body): Json<Value>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    if let Some(ids) = body.get_mut("ids").and_then(Value::as_array_mut) {
        resource.reveal_ids(ids);
    }
    if let Some(parent) = body.get_mut("parent") {
        if let (Some(owner), Some(id)) = (
            parent
                .get("resource")
                .and_then(Value::as_str)
                .map(str::to_string),
            parent.get_mut("id"),
        ) {
            if let Some(target) = relations::find(&state.active_admin.resources, &owner) {
                target.reveal_ids(std::slice::from_mut(id));
            }
        }
    }
    let Chosen {
        mut ids,
        mut input,
        confirmation,
        files: uploaded,
        continuation,
        mut parent,
    } = serde_json::from_value(body).map_err(|_| Error::BadSelection)?;
    let action = permitted(&admin, &state, resource, &key).await?;
    resource.reveal_fields(&state.active_admin.resources, &action.fields, &mut input);
    let owner = Owner {
        pid: &admin.pid,
        resource: &name,
        action: &key,
    };
    if let Some(token) = continuation {
        if !action.follow_up {
            return Err(Error::ActionStep);
        }
        (ids, parent) = state
            .action_steps
            .records(token, &owner)
            .ok_or(Error::ActionStep)?;
    } else if action.follow_up {
        return Err(Error::ActionStep);
    }
    // As this table and the owner's hold them, however they were sent.
    ids = ids
        .into_iter()
        .map(|id| resource.cast(id))
        .collect::<Option<_>>()
        .ok_or(Error::BadSelection)?;
    if let Some(parent) = &mut parent {
        if let Some(owner) = relations::find(&state.active_admin.resources, &parent.resource) {
            parent.id = owner.cast(parent.id).ok_or(Error::NotFound)?;
        }
    }
    check_parent(&admin, &state, resource, action, parent.as_ref()).await?;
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
        refuse(&admin, &state, resource, action, &mut ids, parent.as_ref()).await?
    } else if ids.is_empty() {
        Vec::new()
    } else {
        return Err(Error::BadSelection);
    };
    let files = validated_files(&admin, resource, action, &mut input, uploaded)?;
    for field in action.fields.iter().filter(|field| field.readonly) {
        input.remove(&field.key);
    }
    let fields = action
        .fields
        .iter()
        .filter(|field| {
            (!field.readonly || field.default.is_some())
                && !(field.kind == Kind::File && field.denies(FileAction::Upload))
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut input =
        validate_input(resource, &fields, &input, &admin.lang.messages).map_err(Error::Invalid)?;
    validate_targets(&admin, &state, resource, &fields, &mut input).await?;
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
            parent,
        );
    }
    let context = ActionContext {
        ctx: state.ctx.clone(),
        user_pid: admin.pid.clone(),
        locale: admin.lang.code.to_string(),
        headers: without_credentials(&headers),
        ids: ids.clone(),
        input,
        files,
        parent: parent.clone(),
        state: if let Some(token) = continuation {
            state
                .action_steps
                .take(token, &owner)
                .ok_or(Error::ActionStep)?
        } else {
            Value::Null
        },
    };
    let ActionResult {
        mut message,
        mut feedback,
        redirect,
        download,
        next,
    } = action.run(context).await.map_err(Error::ActionFailed)?;
    if !refused.is_empty() {
        let count = refused.len().to_string();
        let skipped = admin.lang.messages.t("list.skipped", &[("count", &count)]);
        message = format!("{message} {skipped}").trim_start().to_string();
        if !feedback.is_empty() {
            feedback.push(activeadmin_core::resource::ActionFeedback {
                tone: activeadmin_core::resource::FeedbackTone::Warning,
                message: skipped.trim().to_owned(),
            });
        }
    }
    let done = format!("action:{key}");
    for &id in &ids {
        let actor = admin.actor(&state);
        actor.note(resource, id, &done, None).await;
        actor.publish(resource, id);
    }
    let mut reply = json!({ "message": message, "skipped": shown(resource, &refused) });
    if !feedback.is_empty() {
        reply["feedback"] = json!(feedback);
    }
    // It has run and is noted; only what it sent back is at fault.
    let unusable = |what: &str| {
        tracing::error!("admin action `{key}` of `{name}` {what}");
        Error::ActionFailed(admin.lang.messages.t("errors.action_result", &[]))
    };
    if let Some((next, carry)) = next {
        if redirect.is_some() || download.is_some() || !action.next_actions.contains(&next) {
            return Err(unusable(
                "returned an incompatible or undeclared next action",
            ));
        }
        let following = permitted(&admin, &state, resource, &next).await?;
        check_parent(&admin, &state, resource, following, parent.as_ref()).await?;
        let count = ids.len();
        let owner = Owner {
            pid: &admin.pid,
            resource: &name,
            action: &next,
        };
        let token = state
            .action_steps
            .keep(owner, ids, carry, parent)
            .ok_or_else(|| unusable("could not keep continuation state"))?;
        reply["next"] = json!({
            "token": token, "action": meta::action_data(&admin.lang.messages, resource, following), "count": count
        });
    }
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

async fn check_parent(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    action: &CustomAction,
    parent: Option<&ActionParent>,
) -> Result<(), Error> {
    if !action.meets_parent(parent)
        || (parent.is_some() && action.view == Some(activeadmin_core::View::Show))
    {
        return Err(Error::NotFound);
    }
    if let Some(parent) = parent {
        super::records::related_owner(
            admin,
            state,
            &parent.resource,
            &relations::find(&state.active_admin.resources, &parent.resource)
                .map(|resource| resource.address(parent.id))
                .unwrap_or_else(|| parent.id.to_string()),
            &resource.name,
            &parent.key,
        )
        .await?;
    }
    Ok(())
}

async fn permitted<'a>(
    admin: &Admin,
    state: &AppState,
    resource: &'a Resource,
    key: &str,
) -> Result<&'a CustomAction, Error> {
    let action = resource
        .actions
        .iter()
        .find(|action| action.key == key)
        .ok_or(Error::NotFound)?;
    if !admin.may(state, resource, action.requires).await
        || !action.allows(&state.ctx, &admin.pid).await
    {
        return Err(Error::NotAllowed);
    }
    Ok(action)
}

fn validated_files(
    admin: &Admin,
    resource: &Resource,
    action: &CustomAction,
    input: &mut Map<String, Value>,
    files: HashMap<String, Uploaded>,
) -> Result<HashMap<String, ActionFile>, Error> {
    let mut kept = HashMap::new();
    for field in action
        .fields
        .iter()
        .filter(|field| field.kind == Kind::File)
    {
        if input.remove(&field.key).is_some_and(|sent| !sent.is_null()) {
            return Err(input_error(admin, &field.key, "errors.action_file"));
        }
        if field.required && (field.readonly || field.denies(FileAction::Upload)) {
            return Err(Error::NotAllowed);
        }
    }
    for (key, upload) in files {
        let field = action
            .fields
            .iter()
            .find(|field| field.key == key && field.kind == Kind::File)
            .ok_or_else(|| input_error(admin, &key, "errors.action_file"))?;
        if field.readonly || field.denies(FileAction::Upload) {
            return Err(Error::NotAllowed);
        }
        let encoded_limit = field.size_limit().div_ceil(3).saturating_mul(4);
        if upload.data.len() as u64 > encoded_limit {
            return Err(files::too_big(admin, resource, &field.key, field));
        }
        let bytes = STANDARD
            .decode(upload.data)
            .map_err(|_| input_error(admin, &key, "errors.action_file"))?;
        files::check(admin, resource, &field.key, field, &upload.name, &bytes)?;
        let name = safe_name(&upload.name);
        input.insert(key.clone(), name.clone().into());
        kept.insert(key, ActionFile { name, bytes });
    }
    Ok(kept)
}

fn input_error(admin: &Admin, key: &str, message: &str) -> Error {
    Error::Invalid(Map::from_iter([(
        key.to_owned(),
        admin.lang.messages.t(message, &[]).into(),
    )]))
}

async fn target_rows(
    admin: &Admin,
    state: &AppState,
    owner: &Resource,
    field: &Field,
    target: &Resource,
) -> Rows {
    let mut rows = target.listed(target.live(&admin.rows(state, target).await));
    if let Some(narrowed) = owner.offered(field, &state.ctx, &admin.pid, None).await {
        rows = rows.and(narrowed);
    }
    rows
}

async fn visible_target<'a>(
    admin: &'a Admin,
    state: &'a AppState,
    target: &activeadmin_core::resource::Target,
) -> Result<std::borrow::Cow<'a, Resource>, Error> {
    let visible = admin
        .resource(state, &target.resource, Action::Read)
        .await?;
    let declared =
        relations::find(&state.active_admin.resources, &target.resource).ok_or(Error::NotFound)?;
    if declared
        .fields
        .iter()
        .any(|field| field.key == target.display)
        && !visible
            .fields
            .iter()
            .any(|field| field.key == target.display)
    {
        return Err(Error::NotAllowed);
    }
    Ok(visible)
}

async fn validate_targets(
    admin: &Admin,
    state: &AppState,
    owner: &Resource,
    fields: &[Field],
    input: &mut Map<String, Value>,
) -> Result<(), Error> {
    for field in fields {
        let (Some(target), Some(value)) = (&field.target, input.get_mut(&field.key)) else {
            continue;
        };
        let Some(declared) = relations::find(&state.active_admin.resources, &target.resource)
        else {
            continue;
        };
        // The action gets ids as the target's table holds them.
        let kind = declared.id_kind();
        if let Value::Array(items) = value {
            for item in items {
                if let Some(id) = kind.read(item) {
                    *item = id.into();
                }
            }
            continue;
        }
        if value.is_null() {
            continue;
        }
        let read = kind.read(value);
        if let Some(id) = read {
            *value = id.into();
        }
        let invalid = || input_error(admin, &field.key, "errors.action_choice");
        let other = visible_target(admin, state, target)
            .await
            .map_err(|error| match error {
                Error::NotAllowed | Error::NotFound => invalid(),
                other => other,
            })?;
        let rows = target_rows(admin, state, owner, field, &other).await;
        let Some(id) = read else {
            return Err(invalid());
        };
        if other.repo.find(&state.ctx.db, id, &rows).await?.is_none() {
            return Err(invalid());
        }
    }
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct ChoiceParams {
    #[serde(default)]
    q: String,
    ids: Option<String>,
    continuation: Option<Uuid>,
    parent_resource: Option<String>,
    parent_id: Option<String>,
    parent_key: Option<String>,
}

pub(super) async fn options(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, key, field)): Path<(String, String, String)>,
    Query(asked): Query<ChoiceParams>,
) -> Result<Json<Value>, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let action = permitted(&admin, &state, &resource, &key).await?;
    let parent = if action.follow_up {
        let owner = Owner {
            pid: &admin.pid,
            resource: &name,
            action: &key,
        };
        let token = asked.continuation.ok_or(Error::ActionStep)?;
        state
            .action_steps
            .records(token, &owner)
            .ok_or(Error::ActionStep)?
            .1
    } else {
        match (asked.parent_resource, asked.parent_id, asked.parent_key) {
            (Some(resource), Some(id), Some(key)) => Some(ActionParent {
                id: relations::find(&state.active_admin.resources, &resource)
                    .and_then(|owner| owner.id(&id))
                    .ok_or(Error::NotFound)?,
                resource,
                key,
            }),
            (None, None, None) => None,
            _ => return Err(Error::NotFound),
        }
    };
    check_parent(&admin, &state, &resource, action, parent.as_ref()).await?;
    let field = action
        .fields
        .iter()
        .find(|entry| entry.key == field && !entry.readonly)
        .ok_or(Error::NotFound)?;
    let target = field.target.as_ref().ok_or(Error::NotFound)?;
    let other = visible_target(&admin, &state, target).await?;
    let reach = target_rows(&admin, &state, &resource, field, &other).await;
    let wanted = match asked.ids {
        Some(ids) => relations::Wanted::These(
            listed(&ids)
                .filter_map(|id| other.id(&id))
                .take(relations::MAX_NAMED)
                .collect(),
        ),
        None => relations::Wanted::Matching(asked.q.trim().to_owned(), None),
    };
    // `visible_target` has refused a display column they may not see.
    let mut choices = relations::choices(
        &state.ctx.db,
        &state.active_admin.resources,
        target,
        true,
        &reach,
        wanted,
    )
    .await?;
    for choice in &mut choices {
        other.conceal_row(choice);
    }
    Ok(Json(choices.into()))
}

/// `ids` as the interface knows them.
fn shown(resource: &Resource, ids: &[Id]) -> Vec<Value> {
    ids.iter().map(|id| resource.shown(*id)).collect()
}

/// Queue the action for the background and answer at once.
#[allow(clippy::too_many_arguments)]
fn queue(
    state: AppState,
    admin: Admin,
    resource: &Resource,
    action: &CustomAction,
    ids: Vec<Id>,
    input: Map<String, Value>,
    headers: &HeaderMap,
    refused: Vec<Id>,
    parent: Option<ActionParent>,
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
        parent,
        input,
        headers: without_credentials(headers),
        locale: admin.lang.code.to_string(),
        label,
    };
    let job = jobs::start(state, admin, resource.clone(), action.clone(), plan)?;
    Ok(Json(json!({
        "message": message,
        "skipped": shown(resource, &refused),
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
    state: &AppState,
    resource: &Resource,
    action: &CustomAction,
    ids: &mut Vec<Id>,
    parent: Option<&ActionParent>,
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
    let foreign = parent.and_then(|parent| {
        resource
            .fields
            .iter()
            .find(|field| field.key == parent.key)
            .map(|field| (field.column_name(), parent.id))
    });
    if found.len() != ids.len()
        || foreign.is_some_and(|(column, id)| {
            found
                .iter()
                .any(|row| resource.repo.read_id(column, row) != Some(id))
        })
    {
        return Err(Error::NotFound);
    }
    let mut refused = Vec::new();
    for record in &found {
        let may = resource.allows_record(&state.ctx, &admin.pid, action.requires, record);
        if resource.trashed(record) || !action.applies_to(record) || !may.await {
            refused.extend(resource.row_id(record));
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
        .filter(|(name, _)| {
            *name != header::AUTHORIZATION
                && *name != header::COOKIE
                && name.as_str() != "x-mfa-token"
        })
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
