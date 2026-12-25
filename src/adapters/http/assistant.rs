use std::{collections::HashMap, time::Duration};

use axum::{
    extract::{rejection::JsonRejection, DefaultBodyLimit},
    http::StatusCode,
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, records, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    Action, AssistantContext, AssistantMessage, AssistantRequest, AssistantRole, Resource, View,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route(
        "/assistant",
        routing::post(reply).layer(DefaultBodyLimit::max(256 * 1024)),
    )
}

const USER_LIMIT: usize = 2_000;
const REPLY_LIMIT: usize = 8_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Prompt {
    messages: Vec<AssistantMessage>,
    attachment: Option<Attachment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attachment {
    resource: String,
    id: Option<String>,
}

pub(super) async fn reply(
    admin: Admin,
    RequestState(state): RequestState,
    prompt: Result<Json<Prompt>, JsonRejection>,
) -> Result<Json<Value>, Error> {
    let assistant = state
        .active_admin
        .assistant
        .as_ref()
        .ok_or(Error::NotFound)?;
    let Json(prompt) =
        prompt.map_err(|error| Error::Request(error.status(), "assistant.invalid_body"))?;
    if !valid_messages(&prompt.messages) {
        return Err(Error::Request(
            StatusCode::UNPROCESSABLE_ENTITY,
            "assistant.invalid_messages",
        ));
    }
    let context = match prompt.attachment {
        Some(attachment) => {
            let fields = assistant
                .fields(&attachment.resource)
                .ok_or(Error::NotFound)?;
            Some(attach(&admin, &state, attachment, fields).await?)
        }
        None => None,
    };
    let input = AssistantRequest {
        user_pid: admin.pid,
        tenant: state.tenant.clone(),
        locale: admin.lang.code,
        messages: prompt.messages,
        context,
    };
    let answer = tokio::time::timeout(Duration::from_secs(30), (assistant.reply)(input))
        .await
        .map_err(|_| Error::Request(StatusCode::GATEWAY_TIMEOUT, "assistant.unavailable"))?
        .filter(|answer| !answer.trim().is_empty())
        .ok_or(Error::Request(
            StatusCode::BAD_GATEWAY,
            "assistant.unavailable",
        ))?;
    let answer: String = answer.trim().chars().take(REPLY_LIMIT).collect();
    Ok(Json(json!({"answer": answer})))
}

fn valid_messages(messages: &[AssistantMessage]) -> bool {
    messages.len() <= 9
        && !messages.len().is_multiple_of(2)
        && messages.iter().enumerate().all(|(index, message)| {
            let (role, limit) = if index.is_multiple_of(2) {
                (AssistantRole::User, USER_LIMIT)
            } else {
                (AssistantRole::Assistant, REPLY_LIMIT)
            };
            message.role == role
                && !message.text.trim().is_empty()
                && message.text.chars().count() <= limit
        })
}

async fn attach(
    admin: &Admin,
    state: &AppState,
    attachment: Attachment,
    fields: &[String],
) -> Result<AssistantContext, Error> {
    let name = attachment.resource;
    let resource = admin.resource(state, &name, Action::Read).await?;
    let label = admin.lang.messages.resource_label(&resource);
    if let Some(id) = attachment.id {
        let (_, row) = admin.live_record(state, &resource, &id).await?;
        return Ok(AssistantContext::Record {
            resource: name,
            label,
            row: snapshot(&resource, row, View::Show, fields),
        });
    }
    if resource.singleton {
        return Err(Error::NotFound);
    }
    let rows = admin.rows(state, &resource).await;
    let mut query = records::list_query(&admin.lang, &resource, &HashMap::new(), rows)?;
    query.per_page = query.per_page.min(5);
    records::prepare_query(admin, state, &resource, &mut query).await?;
    let records::Fetched {
        rows, total, more, ..
    } = records::fetch_page(admin, state, &resource, &query, None).await?;
    Ok(AssistantContext::List {
        resource: name,
        label,
        rows: rows
            .into_iter()
            .map(|row| snapshot(&resource, row, View::Index, fields))
            .collect(),
        total,
        more,
    })
}

fn snapshot(resource: &Resource, row: Value, view: View, fields: &[String]) -> Value {
    let mut row = records::project(resource, row, view);
    row.as_object_mut()
        .expect("projection is an object")
        .retain(|key, value| {
            if key != "id" && !fields.contains(key) {
                return false;
            }
            if let Value::String(text) = value {
                let limit = text
                    .char_indices()
                    .nth(512)
                    .map_or(text.len(), |(byte, _)| byte);
                text.truncate(limit);
            }
            !value.is_array() && !value.is_object()
        });
    row
}
