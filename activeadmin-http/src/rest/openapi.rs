//! Describe the operations and fields this caller may reach.

use activeadmin_core::id::IdKind;
use axum::Json;
use serde_json::{json, Map, Value};

use super::{writable, Client, PREFIX};
use crate::{error::Error, records::readable, request_context::RequestState};
use activeadmin_core::{i18n::Messages, Action, Pagination, Resource, View};

pub(super) async fn document(
    client: Client,
    RequestState(state): RequestState,
) -> Result<Json<Value>, Error> {
    let messages = &client.admin.lang.messages;
    let mut paths = Map::new();
    for declared in &state.active_admin.resources {
        let name = &declared.name;
        if !client.allows(&state, name, Action::Read) {
            continue;
        }
        let Ok(resource) = client.admin.resource(&state, name, Action::Read).await else {
            continue;
        };

        let show = record(&resource, View::Show, &client);
        let mut list = json!({
            "type": "object",
            "required": ["rows", "page", "per_page", "total", "total_pages", "more"],
            "additionalProperties": false,
            "properties": {
                "rows": { "type": "array", "items": record(&resource, View::Index, &client) },
                "page": { "type": "integer", "minimum": 1 },
                "per_page": { "type": "integer", "minimum": 1 },
                "total": { "type": ["integer", "null"], "minimum": 0 },
                "total_pages": { "type": ["integer", "null"], "minimum": 1 },
                "more": { "type": "boolean" },
            },
        });

        let by_cursor = resource.pagination == Pagination::Cursor;
        let position = if by_cursor {
            let cursor = json!({ "type": ["string", "null"] });
            list["properties"]["cursors"] = json!({
                "type": "object",
                "required": ["next", "previous"],
                "additionalProperties": false,
                "properties": { "next": cursor.clone(), "previous": cursor },
            });
            json!({ "name": "cursor", "in": "query", "schema": { "type": "string" } })
        } else {
            json!({ "name": "page", "in": "query", "schema": { "type": "integer", "minimum": 1, "default": 1 } })
        };

        let tags = [client.admin.lang.messages.resource_label(&resource)];
        let mut collection = json!({
            "get": {
                "tags": tags,
                "parameters": [
                    position,
                    { "name": "per_page", "in": "query", "schema": { "type": "integer", "enum": resource.page_sizes(), "default": resource.page_size() } },
                ],
                "responses": responses(messages, "200", "rest_api.openapi.page", Some(&list)),
            },
        });
        if resource.singleton {
            collection = json!({});
        }
        let mut item = json!({
            "parameters": [{ "name": "id", "in": "path", "required": true, "schema": id(&resource) }],
            "get": { "tags": tags, "responses": responses(messages, "200", "rest_api.openapi.record", Some(&show)) },
        });
        for (action, operation) in [
            (Action::Create, "post"),
            (Action::Update, "patch"),
            (Action::Delete, "delete"),
        ] {
            if !client.allows(&state, name, action)
                || !client.admin.may(&state, declared, action).await
            {
                continue;
            }
            let (status, label, body) = match action {
                Action::Create => ("201", "rest_api.openapi.created", Some(&show)),
                Action::Update => ("200", "rest_api.openapi.updated", Some(&show)),
                Action::Delete => ("204", "rest_api.openapi.deleted", None),
                Action::Read => unreachable!("read operations are declared above"),
            };
            let mut value =
                json!({ "tags": tags, "responses": responses(messages, status, label, body) });
            if action != Action::Delete {
                value["requestBody"] = json!({
                    "required": true,
                    "content": { "application/json": { "schema": input(&resource, action, &client) } }
                });
            }
            let path_item = if action == Action::Create {
                &mut collection
            } else {
                &mut item
            };
            path_item[operation] = value;
        }
        if collection.as_object().is_some_and(|own| !own.is_empty()) {
            paths.insert(format!("/resources/{name}"), collection);
        }
        paths.insert(format!("/resources/{name}/{{id}}"), item);
    }

    let base = state.active_admin.base();
    let server = match &state.tenant {
        Some(tenant) => format!("{base}{PREFIX}/tenants/{tenant}"),
        None => format!("{base}{PREFIX}"),
    };
    Ok(Json(json!({
        "openapi": "3.1.1",
        "info": { "title": state.active_admin.title, "version": "1" },
        "servers": [{ "url": server }],
        "security": [{ "bearerAuth": [] }],
        "paths": paths,
        "components": {
            "securitySchemes": { "bearerAuth": { "type": "http", "scheme": "bearer" } },
            "schemas": {
                "Error": {
                    "type": "object",
                    "required": ["message"],
                    "properties": {
                        "message": { "type": "string" },
                        "errors": { "type": "object", "additionalProperties": { "type": "string" } },
                        "mfa": { "type": "string", "enum": ["setup", "verify"] },
                    },
                },
            },
        },
    })))
}

fn id(resource: &Resource) -> Value {
    match resource.id_kind() {
        IdKind::Text => json!({ "type": "string", "minLength": 1, "maxLength": 254 }),
        _ => json!({ "oneOf": [{ "type": "integer" }, { "type": "string", "format": "uuid" }] }),
    }
}

fn record(resource: &Resource, view: View, client: &Client) -> Value {
    let mut properties = Map::from_iter([("id".to_string(), id(resource))]);
    for field in resource.fields.iter().filter(|field| readable(field, view)) {
        let title = client.admin.lang.messages.field_label(resource, field);
        properties.insert(field.key.clone(), json!({ "title": title }));
    }
    if resource.lock.is_some() {
        properties.insert(
            "_version".into(),
            json!({ "description": client.admin.lang.messages.t("rest_api.openapi.current_version", &[]) }),
        );
    }
    json!({
        "type": "object", "required": ["id"],
        "additionalProperties": false, "properties": properties,
    })
}

fn input(resource: &Resource, action: Action, client: &Client) -> Value {
    let mut properties: Map<String, Value> = resource
        .fields
        .iter()
        .filter(|field| writable(field, action))
        .map(|field| {
            let title = client.admin.lang.messages.field_label(resource, field);
            (field.key.clone(), json!({ "title": title }))
        })
        .collect();
    let mut schema = json!({ "type": "object", "additionalProperties": false });
    if action == Action::Update && resource.lock.is_some() {
        properties.insert(
            "_version".into(),
            json!({ "description": client.admin.lang.messages.t("rest_api.openapi.last_version", &[]) }),
        );
        schema["required"] = json!(["_version"]);
    }
    schema["properties"] = properties.into();
    schema
}

fn responses(messages: &Messages, status: &str, label: &str, schema: Option<&Value>) -> Value {
    let mut success = json!({ "description": messages.t(label, &[]) });
    if let Some(schema) = schema {
        success["content"] = json!({ "application/json": { "schema": schema } });
    }
    let mut result = json!({
        "default": {
            "description": messages.t("rest_api.openapi.rejected", &[]),
            "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } }
        }
    });
    result[status] = success;
    result
}
