//! Uploading to the app's storage and downloading from it.

use activeadmin_core::id::Segment;
use std::{fmt::Write as _, path::Path as StoragePath};

use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    routing, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    resource::{
        picture::{self, Picture},
        repeater::{every_field, split_address},
        safe_name, thumbnail, MAX_BYTES,
    },
    Action, ActiveAdmin, Field, FileAction, Resource,
};

/// Room for the biggest file any field takes; each upload is then held to its
/// own field's limit.
fn biggest(active_admin: &ActiveAdmin) -> usize {
    let biggest = active_admin
        .resources
        .iter()
        .flat_map(|r| every_field(&r.fields))
        .map(|(_, field)| field)
        .filter(|field| !field.direct_upload)
        .filter_map(|f| f.max_size)
        .fold(MAX_BYTES, u64::max);
    usize::try_from(biggest).unwrap_or(usize::MAX)
}

pub(super) fn routes(active_admin: &ActiveAdmin) -> Router<AppState> {
    Router::new()
        .route(
            "/resources/{name}/uploads/{field}",
            routing::post(upload).layer(DefaultBodyLimit::max(biggest(active_admin))),
        )
        .route(
            "/resources/{name}/{id}/files/{field}",
            routing::get(download),
        )
}

#[derive(Deserialize)]
pub(super) struct Named {
    filename: String,
}

fn is_file_field(resource: &Resource, address: &str) -> bool {
    resource.field_at(address).is_some_and(Field::holds_files)
}

fn takes_pictures(resource: &Resource, address: &str) -> bool {
    resource.field_at(address).is_some_and(|f| f.pictures)
}

/// Store the request body, and return the path to save in the record, or for a
/// picture its address.
pub(super) async fn upload(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, field)): Path<(String, String)>,
    Query(Named { filename }): Query<Named>,
    content: Bytes,
) -> Result<(StatusCode, Json<Value>), Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    // Whoever may write records here may upload for them.
    if !admin.may(&state, resource, Action::Create).await
        && !admin.may(&state, resource, Action::Update).await
    {
        return Err(Error::NotAllowed);
    }
    // Nothing to upload to a field this user can't change.
    let declared = resource.field_at(&field);
    let list = resource.field_at(split_address(&field).0);
    if list.is_some_and(|f| f.readonly)
        || declared.is_some_and(|f| f.readonly || f.direct_upload || f.denies(FileAction::Upload))
    {
        return Err(Error::NotAllowed);
    }
    if let Some(declared) = declared {
        check(&admin, resource, &field, declared, &filename, &content)?;
    }
    let id = uuid::Uuid::new_v4();
    let (stored_at, path) = if takes_pictures(resource, &field) {
        let extension = picture::extension_of(&content).ok_or(Error::NotAPicture)?;
        let tail = format!("{}/{field}/{id}/image.{extension}", resource.repo.table());
        let picture = Picture::parse(&tail).ok_or(Error::NotFound)?;
        (
            picture.path(),
            picture.url(state.active_admin.base(), state.tenant.as_deref()),
        )
    } else if is_file_field(resource, &field) {
        let path = format!(
            "{}{id}/{}",
            resource.upload_folder(&field),
            safe_name(&filename)
        );
        (path.clone(), path)
    } else {
        return Err(Error::NotFound);
    };
    state
        .ctx
        .storage
        .upload(StoragePath::new(&stored_at), &content)
        .await
        .map_err(|e| Error::Storage(e.to_string()))?;
    Ok((StatusCode::CREATED, Json(json!({ "path": path }))))
}

/// Refuse a file the field at `address` doesn't take, naming the field.
pub(super) fn check(
    admin: &Admin,
    resource: &Resource,
    address: &str,
    field: &Field,
    filename: &str,
    content: &[u8],
) -> Result<(), Error> {
    let messages = &admin.lang.messages;
    let label = messages.address_label(resource, address, field);
    if content.len() as u64 > field.size_limit() {
        return Err(too_big(admin, resource, address, field));
    }
    let message = if !field.accepts_file(&safe_name(filename), content) {
        let kinds = field.accept.as_deref().unwrap_or_default().join(", ");
        messages.t("errors.file_type", &[("field", &label), ("types", &kinds)])
    } else if !field.fits_ratio(content) {
        return Err(misshapen(admin, resource, address, field));
    } else {
        return Ok(());
    };
    Err(Error::Invalid(
        [(address.to_string(), message.into())]
            .into_iter()
            .collect(),
    ))
}

pub(super) fn too_big(admin: &Admin, resource: &Resource, address: &str, field: &Field) -> Error {
    let messages = &admin.lang.messages;
    let label = messages.address_label(resource, address, field);
    let size = format!(
        "{} MB",
        (field.size_limit() as f64 / 1_048_576.0 * 10.0).round() / 10.0
    );
    let message = messages.t("errors.file_too_big", &[("field", &label), ("size", &size)]);
    Error::Invalid(
        [(address.to_string(), message.into())]
            .into_iter()
            .collect(),
    )
}

pub(super) fn misshapen(admin: &Admin, resource: &Resource, address: &str, field: &Field) -> Error {
    let messages = &admin.lang.messages;
    let label = messages.address_label(resource, address, field);
    let ratio = field.aspect_ratio.as_deref().unwrap_or_default();
    let message = messages.t(
        "errors.aspect_ratio",
        &[("field", &label), ("ratio", ratio)],
    );
    Error::Invalid(
        [(address.to_string(), message.into())]
            .into_iter()
            .collect(),
    )
}

/// A picture shown in formatted text. Asks for no sign-in: see
/// [`Field::pictures`](activeadmin_core::Field::pictures).
pub(super) async fn picture(
    State(state): State<AppState>,
    Path(tail): Path<String>,
) -> Result<impl IntoResponse, Error> {
    let (tail, tenant) = Picture::split(&tail).ok_or(Error::NotFound)?;
    let picture = Picture::parse(tail).ok_or(Error::NotFound)?;
    let storage = match (&state.active_admin.tenancy, tenant) {
        (Some(tenancy), Some(key)) => &tenancy.get(key).ok_or(Error::NotFound)?.app.storage,
        (None, None) => &state.ctx.storage,
        _ => return Err(Error::NotFound),
    };
    // Only for a column that still takes pictures.
    let offered = state
        .active_admin
        .resources
        .iter()
        .any(|r| r.repo.table() == picture.table && takes_pictures(r, picture.field));
    if !offered {
        return Err(Error::NotFound);
    }
    let content: Vec<u8> = storage
        .download(StoragePath::new(&picture.path()))
        .await
        .map_err(|_| Error::NotFound)?;
    let headers = [
        (header::CONTENT_TYPE, picture.content_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        // Opened by itself, it can do nothing.
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; sandbox",
        ),
        // Each upload gets a new address, so what's at one never changes.
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];
    Ok((headers, content))
}

#[derive(Deserialize)]
pub(super) struct Wanted {
    /// Which of the field's files, when it holds several.
    path: Option<String>,
    /// A small version, if the file is a picture that has one.
    thumb: Option<u8>,
}

/// A file a record holds in `field`.
pub(super) async fn download(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id, field)): Path<(String, Segment, String)>,
    Query(Wanted { path, thumb }): Query<Wanted>,
) -> Result<impl IntoResponse, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let declared = resource
        .field_at(&field)
        .filter(|f| f.holds_files())
        .ok_or(Error::NotFound)?;
    // Before the record is looked at, so the answer says nothing about it.
    if declared.denies(FileAction::Download) {
        return Err(Error::NotAllowed);
    }
    let row = admin.find(&state, resource, id).await?;
    if resource.media_file.is_some() && resource.trashed(&row) {
        return Err(Error::NotFound);
    }
    // Only what the record holds, whatever was asked for.
    let (column, rest) = split_address(&field);
    let list = resource.field_at(column).ok_or(Error::NotFound)?;
    let held = list.files_under(&row[column], rest);
    let path = match &path {
        Some(wanted) => held.into_iter().find(|p| p == wanted),
        None => held.first().copied(),
    };
    let path = path.ok_or(Error::NotFound)?;
    let small = match thumb {
        Some(_) if resource.is_upload(&field, path) => thumbnail::of(&state.ctx, path).await,
        _ => None,
    };
    // Without a thumbnail, the file itself does.
    let content = match small {
        Some(thumbnail) => Body::from(thumbnail),
        None => Body::from_stream(
            state
                .ctx
                .storage
                .download_stream(StoragePath::new(path))
                .await
                .map_err(|e| Error::Storage(e.to_string()))?,
        ),
    };
    let filename = path.rsplit('/').next().unwrap_or("file");
    // Always a download, never something the browser renders: an uploaded
    // page must not run as part of the panel.
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (header::CACHE_CONTROL, "private, no-store".to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename*=UTF-8''{}", percent_encode(filename)),
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
    ];
    Ok((headers, content))
}

fn percent_encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}
