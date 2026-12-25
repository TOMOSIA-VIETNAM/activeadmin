//! Calendar events from the same filtered, authorized list as the resource index.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    http::header::CACHE_CONTROL,
    response::IntoResponse,
    routing, Json, Router,
};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::Serialize;
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, records, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{repo::Filter, Action, Kind, Resource, Tone, View};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/resources/{name}/calendar", routing::get(show))
}

const MAX_EVENTS: usize = 500;
const BATCH: u64 = 250;

#[derive(Serialize)]
struct Event {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    resource: Option<String>,
    title: String,
    start: String,
    end: Option<String>,
    all_day: bool,
    tone: Option<Tone>,
}

struct Range {
    from: NaiveDate,
    to: NaiveDate,
}

impl Range {
    fn parse(from: &str, to: &str) -> Option<Self> {
        let day = |text: &str| {
            let date = text.parse::<NaiveDate>().ok()?;
            (date.to_string() == text && text.len() == 10).then_some(date)
        };
        let (from, to) = (day(from)?, day(to)?);
        (1..=62)
            .contains(&(to - from).num_days())
            .then_some(Self { from, to })
    }
}

pub(super) async fn show(
    admin: Admin,
    RequestState(state): RequestState,
    Path(name): Path<String>,
    Query(mut params): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, Error> {
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let (start, end) = resource.calendar_fields().ok_or(Error::NotFound)?;
    if params.get("trashed").is_some_and(|value| value == "1") {
        return Err(Error::NotFound);
    }
    let range = params
        .remove("start")
        .zip(params.remove("end"))
        .and_then(|(start, end)| Range::parse(&start, &end))
        .ok_or_else(|| {
            Error::Invalid(serde_json::Map::from_iter([(
                "start".into(),
                admin
                    .lang
                    .messages
                    .t("calendar_view.invalid_range", &[])
                    .into(),
            )]))
        })?;
    let reach = admin.rows(&state, &resource).await;
    let mut query = records::list_query(&admin.lang, &resource, &params, reach)?;
    query.sort = vec![(start.key.clone(), false)];
    query.filters.push((
        start.key.clone(),
        Filter::Calendar {
            end: end.map(|field| field.key.clone()),
            from: range.from,
            to: range.to,
        },
    ));
    records::prepare_query(&admin, &state, &resource, &mut query).await?;

    let mut events = Vec::new();
    let mut offset = 0;
    let more = 'batches: loop {
        let rows = resource
            .repo
            .rows(&state.ctx.db, &query, offset, BATCH)
            .await?;
        let len = rows.len() as u64;
        for row in rows {
            let presented = records::present(&resource, row, View::Index);
            let visible = resource.list_values(&presented);
            if let Some(event) = event(
                &resource,
                &visible,
                &start.key,
                end.map(|field| field.key.as_str()),
                start.kind == Kind::Date,
                &range,
            ) {
                if events.len() == MAX_EVENTS {
                    break 'batches true;
                }
                events.push(event);
            }
        }
        if len < BATCH {
            break false;
        }
        offset += len;
    };
    let routes = records::destinations(
        &admin,
        &state,
        &resource,
        events
            .iter()
            .filter_map(|event| resource.id(&event.id))
            .collect(),
    )
    .await?;
    if !routes.is_empty() {
        for event in &mut events {
            event.resource = resource
                .id(&event.id)
                .and_then(|id| routes.get(&id))
                .map(|name| (*name).to_owned());
        }
    }
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(json!({ "events": events, "more": more })),
    ))
}

fn event(
    resource: &Resource,
    visible: &Value,
    start: &str,
    end: Option<&str>,
    all_day: bool,
    range: &Range,
) -> Option<Event> {
    // Missing means hidden by a row condition. A visible null end is allowed.
    let start = instant(visible[start].as_str()?, all_day)?;
    let end = match end {
        Some(key) => visible
            .get(key)?
            .as_str()
            .and_then(|text| instant(text, all_day)),
        None => None,
    }
    .filter(|end| *end > start);
    let from = midnight(range.from);
    if start >= midnight(range.to) || (start < from && end.is_none_or(|end| end <= from)) {
        return None;
    }
    let id = visible["id"]
        .as_str()
        .map(str::to_string)
        .or_else(|| resource.row_id(visible).map(|id| id.to_string()))?;
    let title = resource
        .title
        .as_ref()
        .and_then(|key| visible.get(key))
        .and_then(|value| match value {
            Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .unwrap_or_else(|| format!("#{id}"));
    let format = |time: DateTime<Utc>| {
        if all_day {
            time.date_naive().to_string()
        } else {
            time.to_rfc3339()
        }
    };
    Some(Event {
        id,
        resource: None,
        title,
        start: format(start),
        end: end.map(format),
        all_day,
        tone: resource.row_tone.as_ref().and_then(|tone| tone(visible)),
    })
}

fn instant(text: &str, all_day: bool) -> Option<DateTime<Utc>> {
    if all_day {
        return text.parse().ok().map(midnight);
    }
    DateTime::parse_from_rfc3339(text)
        .map(|time| time.to_utc())
        .or_else(|_| text.parse::<NaiveDateTime>().map(|time| time.and_utc()))
        .ok()
}

fn midnight(date: NaiveDate) -> DateTime<Utc> {
    date.and_time(chrono::NaiveTime::MIN).and_utc()
}
