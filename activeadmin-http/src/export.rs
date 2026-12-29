//! Downloading a list as a file.

use activeadmin_core::id::listed;
use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    http::header,
    response::{IntoResponse, Response},
    routing, Json, Router,
};

use serde_json::{json, Value};

use super::{
    auth::Admin,
    error::Error,
    jobs::{self, Job},
    records, totals, AppState,
};
use crate::request_context::RequestState;
use activeadmin_core::{resource::relations, Action, ExportFormat, Id, Resource, View};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/resources/{name}/export", routing::get(download))
}

/// Most rows one export holds.
const MAX_ROWS: u64 = 10_000;
/// Rows whose relations are looked up at once.
const CHUNK: usize = 500;

/// Most rows an export run in the background holds.
const MOST_IN_BACKGROUND: u64 = 200_000;

/// The most rows an export may be asked to hold by their ids.
const MOST_PICKED: usize = 500;

/// The rows of one resource, as one file. The list's own search, filters,
/// scope and sorting apply across all its pages, and:
///
/// - `format`: one of the resource's `export_formats`, the first if left out.
/// - `columns`: the keys of the fields to hold, separated by commas, and `id`.
///   Without it, all available columns of the selected scope or resource.
/// - `ids`: only these rows, among those the rest of the request lets through.
pub(super) async fn download(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Response, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    if !resource.exportable || resource.singleton {
        return Err(Error::NotFound);
    }
    let invalid = |field: &str| {
        let message = admin.lang.messages.t("errors.invalid", &[("field", field)]);
        Error::Invalid(serde_json::Map::from_iter([(
            field.to_string(),
            message.into(),
        )]))
    };
    let format = match params.get("format").filter(|f| !f.is_empty()) {
        None => resource.export_formats[0],
        Some(key) => ExportFormat::from_key(key)
            .filter(|format| resource.export_formats.contains(format))
            .ok_or_else(|| invalid("format"))?,
    };
    let requested = params
        .get("columns")
        .filter(|c| !c.is_empty())
        .map(|columns| columns.split(',').collect::<Vec<_>>());
    let available = params
        .get("scope")
        .and_then(|scope| resource.columns_of_scope(scope))
        .unwrap_or_else(|| {
            std::iter::once("id")
                // A declared `id` field is already there.
                .chain(
                    resource
                        .exported()
                        .map(|f| f.key.as_str())
                        .filter(|key| *key != "id"),
                )
                .collect()
        });
    if available.is_empty() {
        let message = admin.lang.messages.t("list.no_scope_columns", &[]);
        return Err(Error::Invalid(serde_json::Map::from_iter([(
            "columns".into(),
            message.into(),
        )])));
    }
    if requested
        .as_ref()
        .is_some_and(|keys| keys.iter().any(|key| !available.contains(key)))
    {
        return Err(invalid("columns"));
    }
    let columns = available
        .into_iter()
        .filter(|key| requested.as_ref().is_none_or(|keys| keys.contains(key)))
        .map(str::to_string)
        .collect::<Vec<_>>();
    let ids = match params.get("ids").filter(|ids| !ids.is_empty()) {
        None => None,
        Some(picked) => {
            let ids: Option<Vec<_>> = listed(picked).map(|id| resource.id(&id)).collect();
            Some(
                ids.filter(|ids| !ids.is_empty() && ids.len() <= MOST_PICKED)
                    .ok_or(Error::BadSelection)?,
            )
        }
    };
    let query = || query_of(&admin, &state, resource, &params, ids.as_deref());
    let (rows, total) = resource.repo.list(&state.ctx.db, &query().await?).await?;
    if total > MAX_ROWS && resource.export_background {
        drop(rows);
        if total > MOST_IN_BACKGROUND {
            return Err(Error::TooManyRows(MOST_IN_BACKGROUND));
        }
        let plan = Plan {
            format,
            columns,
            params,
            ids,
        };
        let job = queue(state.clone(), admin.clone(), resource.clone(), plan)?;
        return Ok(queued(&job).into_response());
    }
    // Better to refuse than to hand over part of the data unnoticed.
    if total > MAX_ROWS {
        return Err(Error::TooManyRows(MAX_ROWS));
    }
    let rows = presented(&admin, &state, resource, rows).await?;
    let body = build(&admin, &state, resource, format, &columns, &rows)?;
    let headers = [
        (header::CONTENT_TYPE, format.content_type().to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"{}.{}\"",
                resource.name,
                format.extension()
            ),
        ),
    ];
    Ok((headers, body).into_response())
}

/// The list's query for `page` of `per_page` rows, as `params` and `ids` narrow it.
async fn query_of(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    params: &HashMap<String, String>,
    ids: Option<&[Id]>,
) -> Result<activeadmin_core::repo::Query, Error> {
    let reach = admin.rows(state, resource).await;
    let mut query = records::list_query(&admin.lang, resource, params, reach)?;
    if let Some(ids) = ids {
        let picked = if resource.repo.key_columns().is_empty() {
            activeadmin_core::repo::Filter::In(ids.iter().copied().map(Into::into).collect())
        } else {
            // A composite key has no `id` column to filter.
            activeadmin_core::repo::Filter::Matches(resource.repo.ids_condition(ids))
        };
        query.filters.push(("id".to_string(), picked));
    }
    (query.page, query.per_page) = (1, MAX_ROWS);
    query
        .order_values
        .extend(totals::orders(admin, state, resource, &query.sort).await?);
    admin
        .actor(state)
        .through_query(resource, &mut query)
        .await?;
    Ok(query)
}

/// `rows` as the export shows them.
async fn presented(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    mut rows: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    for chunk in rows.chunks_mut(CHUNK) {
        relations::load_links(&state.ctx.db, resource, chunk).await?;
        records::add_labels(admin, state, resource, chunk).await?;
        totals::add(admin, state, resource, chunk).await?;
        admin.actor(state).load_through(resource, chunk).await?;
    }
    Ok(rows
        .into_iter()
        .map(|row| records::present(resource, row, View::Export))
        .collect())
}

/// The file's bytes.
fn build(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    format: ExportFormat,
    columns: &[String],
    rows: &[Value],
) -> Result<Vec<u8>, Error> {
    let (messages, display) = (&admin.lang.messages, state.active_admin.display());
    Ok(match format {
        ExportFormat::Csv => resource
            .csv(rows, messages, &display, columns, true)
            .into_bytes(),
        ExportFormat::Json => resource.json(rows, columns).into_bytes(),
        ExportFormat::Xlsx => resource
            .xlsx(rows, messages, &display, columns)
            .map_err(|error| Error::ActionFailed(error.to_string()))?,
    })
}

/// What a queued export needs to be made again, page by page.
struct Plan {
    format: ExportFormat,
    columns: Vec<String>,
    params: HashMap<String, String>,
    ids: Option<Vec<Id>>,
}

/// The reply to a request that was queued rather than answered with a file.
fn queued(job: &Job) -> (axum::http::StatusCode, Json<Value>) {
    (
        axum::http::StatusCode::ACCEPTED,
        Json(json!({ "queued": true, "job": job })),
    )
}

/// Make the file in the background, and keep it for the user to fetch.
fn queue(state: AppState, admin: Admin, resource: Resource, plan: Plan) -> Result<Job, Error> {
    let label = admin.lang.messages.t(
        "export.job",
        &[("name", &admin.lang.messages.resource_label(&resource))],
    );
    let extension = plan.format.extension();
    let name = format!("{}.{extension}", resource.name);
    let make = {
        let (state, admin, resource) = (state.clone(), admin.clone(), resource.clone());
        move |progress: jobs::Progress| async move {
            let Plan {
                format,
                columns,
                params,
                ids,
            } = plan;
            // Text is written as it's read. A workbook is made of all the rows.
            let (mut rows, mut text) = (Vec::new(), String::new());
            if progress.cancelled() {
                return Ok(None);
            }
            // All the rows come from one query: read page by page, a record
            // added or deleted meanwhile would move the others between pages.
            let query = query_of(&admin, &state, &resource, &params, ids.as_deref())
                .await
                .map_err(|e| e.reason(&admin.lang))?;
            let mut left = resource
                .repo
                .rows(&state.ctx.db, &query, 0, MOST_IN_BACKGROUND)
                .await
                .map_err(|e| Error::from(e).reason(&admin.lang))?;
            progress.set_total(left.len());
            let mut first = true;
            while first || !left.is_empty() {
                if progress.cancelled() {
                    return Ok(None);
                }
                let rest = left.split_off(left.len().min(MAX_ROWS as usize));
                let found = std::mem::replace(&mut left, rest);
                let count = found.len();
                let found = presented(&admin, &state, &resource, found)
                    .await
                    .map_err(|e| e.reason(&admin.lang))?;
                let (messages, display) = (&admin.lang.messages, state.active_admin.display());
                match format {
                    ExportFormat::Xlsx => rows.extend(found),
                    ExportFormat::Csv => {
                        text += &resource.csv(&found, messages, &display, &columns, first);
                    }
                    ExportFormat::Json => {
                        let items = resource.json(&found, &columns);
                        if first {
                            text.push('[');
                        } else if count > 0 {
                            text.push(',');
                        }
                        text += &items[1..items.len() - 1];
                    }
                }
                progress.add_done(count);
                first = false;
            }
            let body = match format {
                ExportFormat::Csv => text.into_bytes(),
                ExportFormat::Json => (text + "]").into_bytes(),
                ExportFormat::Xlsx => build(&admin, &state, &resource, format, &columns, &rows)
                    .map_err(|e| e.reason(&admin.lang))?,
            };
            Ok(Some(body))
        }
    };
    jobs::start_file(state, admin, resource, "export", label, name, make)
}
