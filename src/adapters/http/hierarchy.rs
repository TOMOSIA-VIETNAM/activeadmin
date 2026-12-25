//! The years, months or days a list can be narrowed to.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    routing, Json, Router,
};
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, records, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    repo::{Filter, Query as Rows},
    resource::{days_in, Span},
    Action, Resource,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/resources/{name}/date_hierarchy", routing::get(show))
}

/// How many years the bar goes back at most.
const YEARS: i32 = 200;

/// `query` narrowed to `span`.
fn within(resource: &Resource, key: &str, query: &Rows, span: Span) -> Option<Rows> {
    let (from, to) = resource.hierarchy_bounds(span)?;
    let mut narrower = query.clone();
    narrower.filters.push((key.to_string(), Filter::From(from)));
    narrower.filters.push((key.to_string(), Filter::To(to)));
    Some(narrower)
}

/// The year of the oldest or newest record that has a date.
async fn edge(
    resource: &Resource,
    state: &AppState,
    key: &str,
    query: &Rows,
    newest: bool,
) -> Result<Option<i32>, Error> {
    // Records with no date aren't in any year.
    let all = Span::parse("1000").zip(Span::parse("9999"));
    let Some((first, last)) = all else {
        return Ok(None);
    };
    let mut ask = query.clone();
    let (from, _) = resource.hierarchy_bounds(first).ok_or(Error::NotFound)?;
    let (_, to) = resource.hierarchy_bounds(last).ok_or(Error::NotFound)?;
    ask.filters.push((key.to_string(), Filter::From(from)));
    ask.filters.push((key.to_string(), Filter::To(to)));
    ask.sort = vec![(key.to_string(), newest)];
    let rows = resource.repo.rows(&state.ctx.db, &ask, 0, 1).await?;
    Ok(rows
        .first()
        .and_then(|row| row[key].as_str())
        .and_then(|at| at.get(..4))
        .and_then(|year| year.parse().ok()))
}

/// What to offer next to `date` (a year, a month or a day, or nothing): the
/// years, the months of a year, the days of a month, those with records among
/// what the other filters leave, and how many each has.
pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Query(mut params): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Error> {
    let resource = &*admin.resource(&state, &name, Action::Read).await?;
    let key = resource.date_hierarchy.as_ref().ok_or(Error::NotFound)?;
    let date = params.remove("date").unwrap_or_default();
    let date = date.trim().to_string();
    let chosen = if date.is_empty() {
        None
    } else {
        Some(Span::parse(&date).ok_or_else(|| {
            let message = admin
                .lang
                .messages
                .t("errors.invalid", &[("field", "date")]);
            Error::Invalid(serde_json::Map::from_iter([(
                "date".to_string(),
                message.into(),
            )]))
        })?)
    };
    let reach = admin.rows(&state, resource).await;
    let mut query = records::list_query(&admin.lang, resource, &params, reach)?;
    admin
        .actor(&state)
        .through_query(resource, &mut query)
        .await?;
    let db = &state.ctx.db;
    let count = |span: Span| {
        let narrower = within(resource, key, &query, span);
        async move {
            match narrower {
                Some(narrower) => resource.repo.count(db, &narrower).await,
                None => Ok(0),
            }
        }
    };

    let mut items = Vec::new();
    let level = match chosen {
        None => {
            let oldest = edge(resource, &state, key, &query, false).await?;
            let newest = edge(resource, &state, key, &query, true).await?;
            if let (Some(oldest), Some(newest)) = (oldest, newest) {
                for year in oldest.max(newest - YEARS + 1)..=newest {
                    let found = count(Span {
                        year,
                        month: None,
                        day: None,
                    })
                    .await?;
                    if found > 0 {
                        items.push(json!({ "value": format!("{year:04}"), "count": found }));
                    }
                }
            }
            "year"
        }
        Some(Span {
            year, month: None, ..
        }) => {
            for month in 1..=12 {
                let found = count(Span {
                    year,
                    month: Some(month),
                    day: None,
                })
                .await?;
                if found > 0 {
                    items.push(json!({ "value": format!("{year:04}-{month:02}"), "count": found }));
                }
            }
            "month"
        }
        Some(Span {
            year,
            month: Some(month),
            day: None,
        }) => {
            for day in 1..=days_in(year, month) {
                let found = count(Span {
                    year,
                    month: Some(month),
                    day: Some(day),
                })
                .await?;
                if found > 0 {
                    items.push(json!({
                        "value": format!("{year:04}-{month:02}-{day:02}"),
                        "count": found
                    }));
                }
            }
            "day"
        }
        Some(_) => "none",
    };
    Ok(Json(
        json!({ "field": key, "date": date, "level": level, "items": items }),
    ))
}
