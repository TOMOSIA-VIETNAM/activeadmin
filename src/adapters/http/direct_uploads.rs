//! The panel authorizes and verifies uploads without receiving the file body.

use std::{borrow::Cow, path::Path as StoragePath};

use axum::{
    extract::Path,
    http::{header::CACHE_CONTROL, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use super::{auth::Admin, error::Error, files, StationState};
use crate::adapters::http::request_context::RequestState;
use crate::{
    direct_uploads::{staged, Pending, Scope, PREFIX_BYTES, URL_LIFE},
    resource::{repeater::split_address, safe_name},
    Action, Environment, FileAction, Id, Resource,
};

#[derive(Deserialize)]
pub(super) struct Begin {
    filename: String,
    size: u64,
    record: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Complete {
    token: Uuid,
    record: Option<String>,
}

pub(super) async fn begin(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, key)): Path<(String, String)>,
    Json(input): Json<Begin>,
) -> Result<impl IntoResponse, Error> {
    let (resource, record) = resource(&admin, &state, &name, &key, input.record.as_deref()).await?;
    let field = resource.field_at(&key).ok_or(Error::NotFound)?;
    if input.size > field.size_limit() {
        return Err(files::too_big(&admin, &resource, &key, field));
    }
    let name = safe_name(&input.filename);
    let driver = state.ctx.storage.direct_uploads().ok_or(Error::NotFound)?;
    let token = Uuid::new_v4();
    let grants = &state.station.direct_uploads;
    grants
        .begin(
            token,
            Pending {
                scope: scope(&admin, &state, &resource, &key, record),
                name,
                size: input.size,
            },
        )
        .ok_or(Error::Request(
            StatusCode::TOO_MANY_REQUESTS,
            "direct_upload.busy",
        ))?;
    let signed = driver
        .presign_upload(StoragePath::new(&staged(token)), input.size, URL_LIFE)
        .await;
    let signed = match signed {
        Ok(signed) if allowed_url(&signed.url, &state.ctx.environment) => signed,
        _ => {
            grants.forget(token);
            return Err(Error::Request(
                StatusCode::BAD_GATEWAY,
                "direct_upload.failed",
            ));
        }
    };
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(json!({
            "token": token, "url": signed.url, "headers": signed.headers,
        })),
    ))
}

pub(super) async fn complete(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, key)): Path<(String, String)>,
    Json(input): Json<Complete>,
) -> Result<Json<Value>, Error> {
    let (resource, record) = resource(&admin, &state, &name, &key, input.record.as_deref()).await?;
    let field = resource.field_at(&key).ok_or(Error::NotFound)?;
    let grants = &state.station.direct_uploads;
    let pending = grants
        .take(input.token, &scope(&admin, &state, &resource, &key, record))
        .ok_or_else(|| invalid(&admin, &key, "direct_upload.expired"))?;
    let storage = &state.ctx.storage;
    let driver = storage.direct_uploads().ok_or(Error::NotFound)?;
    let temporary = staged(input.token);
    let temporary = StoragePath::new(&temporary);
    let final_key = format!(
        "{}direct-{}/{}",
        resource.upload_folder(&key),
        Uuid::new_v4(),
        pending.name
    );
    let final_path = StoragePath::new(&final_key);
    let failed = || invalid(&admin, &key, "direct_upload.failed");

    // Copy to a fresh key which the presigned URL has never been able to write.
    // Verify the final copy, even if the staging object changes during copy.
    let result = async {
        let initial = driver
            .inspect_upload(temporary, 0)
            .await
            .map_err(|_| failed())?;
        if initial.size != pending.size || initial.size > field.size_limit() {
            return Err(invalid(&admin, &key, "direct_upload.invalid_size"));
        }
        driver
            .copy_upload(temporary, final_path)
            .await
            .map_err(|_| failed())?;
        let prefix = match &field.accept {
            Some(kinds) if kinds.iter().any(|kind| !kind.starts_with('.')) => PREFIX_BYTES,
            _ => 0,
        };
        let stored = driver
            .inspect_upload(final_path, prefix)
            .await
            .map_err(|_| failed())?;
        if stored.size != pending.size {
            return Err(invalid(&admin, &key, "direct_upload.invalid_size"));
        }
        if !field.accepts_file(&pending.name, &stored.prefix) {
            return Err(invalid(&admin, &key, "direct_upload.invalid_type"));
        }
        // Read whole: where a picture says its size varies too much to guess.
        if field.aspect_ratio.is_some() && !field.stored_fits_ratio(&state.ctx, &final_key).await {
            return Err(files::misshapen(&admin, &resource, &key, field));
        }
        grants
            .verified(final_key.clone(), pending.scope)
            .ok_or(Error::Request(
                StatusCode::TOO_MANY_REQUESTS,
                "direct_upload.busy",
            ))?;
        Ok(Json(json!({ "path": final_key })))
    }
    .await;
    let _ = storage.delete(temporary).await;
    if result.is_err() {
        let _ = storage.delete(final_path).await;
    }
    result
}

async fn resource<'a>(
    admin: &'a Admin,
    state: &'a StationState,
    name: &str,
    key: &str,
    raw: Option<&str>,
) -> Result<(Cow<'a, Resource>, Option<Id>), Error> {
    admin.resource(state, name, Action::Read).await?;
    let action = if raw.is_some() {
        Action::Update
    } else {
        Action::Create
    };
    let resource = admin.resource(state, name, action).await?;
    let field = resource
        .field_at(key)
        .filter(|field| field.direct_upload)
        .ok_or(Error::NotFound)?;
    // A field of items is changed with its list, and locked with it.
    let column = split_address(key).0;
    let list = resource.field_at(column).ok_or(Error::NotFound)?;
    if !list.writable() || !field.writable() || field.denies(FileAction::Upload) {
        return Err(Error::NotAllowed);
    }
    let record = if let Some(raw) = raw {
        let id = resource.id(raw).ok_or(Error::NotFound)?;
        let rows = admin.rows(state, &resource).await;
        let row = resource
            .repo
            .find(&state.ctx.db, id, &rows)
            .await?
            .filter(|row| !resource.trashed(row))
            .ok_or(Error::NotFound)?;
        admin
            .actor(state)
            .check_record(&resource, action, &row)
            .await?;
        if resource
            .locked(&row)
            .iter()
            .any(|field| field.key == column)
            || list
                .show_when
                .as_ref()
                .is_some_and(|when| !when.holds(&row))
        {
            return Err(Error::NotAllowed);
        }
        Some(id)
    } else {
        None
    };
    Ok((resource, record))
}

fn scope(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    field: &str,
    record: Option<Id>,
) -> Scope {
    Scope {
        tenant: state.tenant.clone(),
        pid: admin.pid.clone(),
        resource: resource.name.clone(),
        field: field.to_owned(),
        record,
    }
}

fn invalid(admin: &Admin, field: &str, key: &str) -> Error {
    Error::Invalid(
        [(
            field.to_owned(),
            admin.lang.messages.t(key, &[("field", field)]).into(),
        )]
        .into_iter()
        .collect(),
    )
}

fn allowed_url(url: &str, environment: &Environment) -> bool {
    url.parse::<axum::http::Uri>().ok().is_some_and(|uri| {
        !url.contains('#')
            && uri
                .authority()
                .is_some_and(|authority| !authority.as_str().contains('@'))
            && (uri.scheme_str() == Some("https")
                || (uri.scheme_str() == Some("http")
                    && matches!(environment, Environment::Test | Environment::Development)
                    && matches!(uri.host(), Some("localhost" | "127.0.0.1" | "[::1]"))))
    })
}
