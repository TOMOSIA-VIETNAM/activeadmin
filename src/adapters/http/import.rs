//! Preview and confirm a bounded CSV import through the normal record writer.

use std::borrow::Cow;

use axum::{
    extract::Path,
    http::{header::CACHE_CONTROL, StatusCode},
    response::IntoResponse,
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{action_steps::Owner, auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{resource::csv_import::Sheet, Action, Resource};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}/import/preview", routing::post(preview))
        .route("/resources/{name}/import", routing::post(commit))
}

const SAMPLE: usize = 5;

#[derive(Deserialize)]
pub(super) struct Preview {
    csv: String,
    mapping: Option<Vec<Option<String>>>,
}

#[derive(Deserialize)]
pub(super) struct Commit {
    csv: String,
    mapping: Vec<Option<String>>,
    token: Uuid,
}

pub(super) async fn preview(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(request): Json<Preview>,
) -> Result<impl IntoResponse, Error> {
    let resource = target(&admin, &state, &name).await?;
    let fields: Vec<_> = resource.csv_import_fields().collect();
    let sheet = Sheet::parse(&request.csv).map_err(|message| invalid(&admin, "csv", message))?;
    let mapping = sheet
        .map(&fields, request.mapping.as_deref())
        .map_err(|message| invalid(&admin, "mapping", message))?;
    let keys: Vec<_> = mapping
        .iter()
        .map(|field| field.map(|field| field.key.as_str()))
        .collect();
    let mut errors = Vec::new();
    let token = if mapping.iter().any(Option::is_some) {
        let actor = admin.actor(&state);
        for row in &sheet.rows {
            if let Err(failure) = actor.preview_create(&resource, &row.input(&mapping)).await {
                errors.push(problem(&admin, row.line, failure));
            }
        }
        if errors.is_empty() {
            Some(
                state
                    .import_steps
                    .keep(
                        owner(&admin, &name),
                        Vec::new(),
                        fingerprint(&request.csv, &keys),
                        None,
                    )
                    .ok_or(Error::Request(
                        StatusCode::TOO_MANY_REQUESTS,
                        "csv_import.busy",
                    ))?,
            )
        } else {
            None
        }
    } else {
        None
    };
    let sample: Vec<_> = sheet
        .rows
        .iter()
        .take(SAMPLE)
        .map(|row| {
            let cells: Vec<_> = row
                .cells
                .iter()
                .map(|value| {
                    let mut chars = value.chars();
                    let mut clipped: String = chars.by_ref().take(120).collect();
                    if chars.next().is_some() {
                        clipped.push('…');
                    }
                    clipped
                })
                .collect();
            json!({ "line": row.line, "cells": cells })
        })
        .collect();
    let fields: Vec<_> = fields
        .iter()
        .map(|field| {
            json!({
                "key": field.key, "label": admin.lang.messages.field_label(&resource, field),
            })
        })
        .collect();
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(json!({
            "headers": sheet.headers, "fields": fields, "mapping": keys, "token": token,
            "rows": sheet.rows.len(), "sample": sample, "errors": errors,
        })),
    ))
}

pub(super) async fn commit(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Json(request): Json<Commit>,
) -> Result<Json<Value>, Error> {
    let resource = target(&admin, &state, &name).await?;
    let fields: Vec<_> = resource.csv_import_fields().collect();
    let sheet = Sheet::parse(&request.csv).map_err(|message| invalid(&admin, "csv", message))?;
    let mapping = sheet
        .map(&fields, Some(&request.mapping))
        .map_err(|message| invalid(&admin, "mapping", message))?;
    let keys: Vec<_> = mapping
        .iter()
        .map(|field| field.map(|field| field.key.as_str()))
        .collect();
    let expected = state
        .import_steps
        .take(request.token, &owner(&admin, &name));
    if expected != Some(fingerprint(&request.csv, &keys)) {
        return Err(Error::Request(StatusCode::CONFLICT, "csv_import.expired"));
    }
    let actor = admin.actor(&state);
    let mut created = 0;
    let mut errors = Vec::new();
    for row in sheet.rows {
        match actor.create(&name, &row.input(&mapping)).await {
            Ok(_) => created += 1,
            Err(failure) => errors.push(problem(&admin, row.line, failure)),
        }
    }
    Ok(Json(json!({ "created": created, "errors": errors })))
}

async fn target<'a>(
    admin: &'a Admin,
    state: &'a AppState,
    name: &str,
) -> Result<Cow<'a, Resource>, Error> {
    admin.resource(state, name, Action::Read).await?;
    let theirs = admin.resource(state, name, Action::Create).await?;
    if theirs.csv_import_fields().next().is_none() {
        return Err(Error::NotFound);
    }
    Ok(theirs)
}

fn owner<'a>(admin: &'a Admin, resource: &'a str) -> Owner<'a> {
    Owner {
        pid: &admin.pid,
        resource,
        action: "csv_import",
    }
}

fn fingerprint(csv: &str, mapping: &[Option<&str>]) -> Value {
    // Only the preview fingerprint needs to live in the continuation store.
    let digest = Sha256::digest(json!([csv, mapping]).to_string().as_bytes());
    digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
        .into()
}

fn invalid(admin: &Admin, field: &str, key: &str) -> Error {
    Error::Invalid(Map::from_iter([(
        field.to_string(),
        admin.lang.messages.t(key, &[]).into(),
    )]))
}

fn problem(admin: &Admin, line: u64, failure: activeadmin_core::write::Failure) -> Value {
    let error = Error::from(failure);
    if let Error::Database(ref reason) = error {
        tracing::error!(%reason, line, "CSV import row failed");
    }
    let response = error.body(&admin.lang);
    json!({ "line": line, "message": response["message"], "fields": response["errors"] })
}
