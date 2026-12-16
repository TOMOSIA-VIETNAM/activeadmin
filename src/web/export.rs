//! Downloading a list as a file.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::header,
    response::IntoResponse,
};

use super::{auth::Admin, error::Error, records, totals, StationState};
use crate::{resource::relations, Action, ExportFormat, View};

/// Most rows one export holds.
const MAX_ROWS: u64 = 10_000;
/// Rows whose relations are looked up at once.
const CHUNK: usize = 500;

/// The most rows an export may be asked to hold by their ids.
const MOST_PICKED: usize = 500;

/// The rows of one resource, as one file. The list's own search, filters,
/// scope and sorting apply across all its pages, and:
///
/// - `format`: one of the resource's `export_formats`, the first if left out.
/// - `columns`: the keys of the fields to hold, separated by commas, and `id`.
///   Without it, all of them.
/// - `ids`: only these rows, among those the rest of the request lets through.
pub(super) async fn download(
    admin: Admin,
    State(state): State<StationState>,
    Path(name): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    if !resource.exportable {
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
    let columns: Option<Vec<String>> = params
        .get("columns")
        .filter(|c| !c.is_empty())
        .map(|c| c.split(',').map(str::to_string).collect());
    if let Some(columns) = &columns {
        let known = |key: &str| key == "id" || resource.exported().any(|f| f.key == key);
        if !columns.iter().all(|key| known(key)) {
            return Err(invalid("columns"));
        }
    }
    let reach = admin.rows(&state, resource).await;
    let mut query = records::list_query(&admin.lang, resource, &params, reach)?;
    if let Some(picked) = params.get("ids").filter(|ids| !ids.is_empty()) {
        let ids: Option<Vec<_>> = picked.split(',').map(|id| resource.id(id)).collect();
        let ids = ids
            .filter(|ids| !ids.is_empty() && ids.len() <= MOST_PICKED)
            .ok_or(Error::BadSelection)?;
        let values = ids.into_iter().map(Into::into).collect();
        query
            .filters
            .push(("id".to_string(), crate::repo::Filter::In(values)));
    }
    (query.page, query.per_page) = (1, MAX_ROWS);
    query.totals = totals::orders(&admin, &state, resource, &query.sort).await?;
    let (mut rows, total) = resource.repo.list(&state.ctx.db, query).await?;
    // Better to refuse than to hand over part of the data unnoticed.
    if total > MAX_ROWS {
        return Err(Error::TooManyRows(MAX_ROWS));
    }
    for chunk in rows.chunks_mut(CHUNK) {
        relations::load_links(&state.ctx.db, resource, chunk).await?;
        records::add_labels(&admin, &state, resource, chunk).await?;
        totals::add(&admin, &state, resource, chunk).await?;
    }
    let rows: Vec<_> = rows
        .into_iter()
        .map(|row| records::present(resource, row, View::Export))
        .collect();
    let (messages, display) = (&admin.lang.messages, state.station.display());
    let columns = columns.as_deref();
    let body: Vec<u8> = match format {
        ExportFormat::Csv => resource
            .csv(&rows, messages, &display, columns)
            .into_bytes(),
        ExportFormat::Json => resource.json(&rows, columns).into_bytes(),
        ExportFormat::Xlsx => resource
            .xlsx(&rows, messages, &display, columns)
            .map_err(|error| Error::ActionFailed(error.to_string()))?,
    };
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
    Ok((headers, body))
}
