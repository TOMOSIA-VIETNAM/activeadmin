//! The data behind the app's own pages.

use std::{borrow::Cow, collections::HashMap};

use axum::{
    extract::{Path, Query},
    http::header::CACHE_CONTROL,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, StationState};
use crate::adapters::http::request_context::RequestState;
use crate::{
    page::Prefill, resource::validate_labelled, Action, Id, Page, PageFormRequest, PageRequest,
    Resource,
};

pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Path(key): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let page = readable_page(&admin, &state, &key).await?;
    let request = PageRequest {
        ctx: state.ctx.clone(),
        user_pid: admin.pid.clone(),
        locale: admin.lang.code.to_string(),
        params,
    };
    let data = page.data(request).await.map_err(|error| {
        // The details may name tables or hosts: log, don't show.
        tracing::error!(target: "loco_rs::station", page = %key, %error, "admin panel page failed");
        Error::PageFailed
    })?;
    Ok(Json(json!({ "data": data })))
}

async fn readable_page<'a>(
    admin: &Admin,
    state: &'a StationState,
    key: &str,
) -> Result<&'a Page, Error> {
    let pages = &state.station.pages;
    let page = pages
        .iter()
        .find(|page| page.key == key)
        .ok_or(Error::NotFound)?;
    if !page.visible_in(pages, &state.ctx, &admin.pid).await {
        return Err(Error::NotAllowed);
    }
    Ok(page)
}

#[derive(Deserialize)]
pub(super) struct FormSource {
    record: Option<String>,
}

pub(super) async fn form(
    admin: Admin,
    RequestState(state): RequestState,
    Path(key): Path<String>,
    Query(source): Query<FormSource>,
) -> Result<impl IntoResponse, Error> {
    let page = readable_page(&admin, &state, &key).await?;
    let form = page.form.as_ref().ok_or(Error::NotFound)?;
    let mut fields = form.fields_for(&state.ctx, &admin.pid).await;
    if let Some((_, resource, row)) =
        prefill_record(&admin, &state, form.source.as_ref(), source).await?
    {
        let mut shown = resource.present(row);
        resource.conceal_row(&mut shown);
        if let Some(prefill) = &form.source {
            for (from, to) in &prefill.fields {
                let visible = resource
                    .fields
                    .iter()
                    .any(|field| field.key == *from && field.on_show)
                    && !["_hidden", "_blank"].iter().any(|name| {
                        shown[*name]
                            .as_array()
                            .is_some_and(|keys| keys.iter().any(|key| key == from))
                    });
                if visible {
                    if let Some((field, value)) = fields
                        .iter_mut()
                        .find(|field| field.key == *to)
                        .zip(shown.get(from))
                    {
                        // A source can have options different from the form's.
                        if field
                            .check_value(Some(value), !field.required, None)
                            .is_ok()
                        {
                            field.default = Some(value.clone());
                        }
                    }
                }
            }
        }
    }
    let fields: Vec<_> = fields
        .into_iter()
        .map(|field| admin.lang.messages.page_form_field(&key, field))
        .collect();
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(json!({ "fields": fields })),
    ))
}

pub(super) async fn submit(
    admin: Admin,
    RequestState(state): RequestState,
    Path(key): Path<String>,
    Query(source): Query<FormSource>,
    Json(input): Json<Map<String, Value>>,
) -> Result<Json<Value>, Error> {
    let page = readable_page(&admin, &state, &key).await?;
    let form = page.form.as_ref().ok_or(Error::NotFound)?;
    let record_id = prefill_record(&admin, &state, form.source.as_ref(), source)
        .await?
        .map(|(id, _, _)| id);
    let mut fields = form.fields_for(&state.ctx, &admin.pid).await;
    fields.retain(|field| !field.readonly);
    if fields.is_empty() {
        return Err(Error::NotAllowed);
    }
    let messages = &admin.lang.messages;
    let input = validate_labelled(&fields, &input, messages, |field| {
        messages.page_form_label(&key, field)
    })
    .map_err(Error::Invalid)?;
    let request = PageFormRequest {
        ctx: state.ctx.clone(),
        user_pid: admin.pid,
        locale: admin.lang.code.to_string(),
        input,
        record_id,
    };
    form.submit(request).await.map_err(|error| {
        tracing::error!(target: "loco_rs::station", page = %key, %error, "admin page form failed");
        Error::PageFormFailed
    })?;
    Ok(Json(
        json!({ "message": messages.t("page_form.submitted", &[]) }),
    ))
}

async fn prefill_record<'a>(
    admin: &'a Admin,
    state: &'a StationState,
    prefill: Option<&Prefill>,
    source: FormSource,
) -> Result<Option<(Id, Cow<'a, Resource>, Value)>, Error> {
    let Some(raw_id) = source.record else {
        return Ok(None);
    };
    let prefill = prefill.ok_or(Error::NotFound)?;
    let resource = admin
        .resource(state, &prefill.resource, Action::Read)
        .await?;
    let id = resource.id(&raw_id).ok_or(Error::NotFound)?;
    let rows = admin.rows(state, &resource).await;
    let row = resource
        .repo
        .find(&state.ctx.db, id, &rows)
        .await?
        .filter(|row| !resource.trashed(row))
        .ok_or(Error::NotFound)?;
    Ok(Some((id, resource, row)))
}
