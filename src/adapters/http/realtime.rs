//! The stream an open panel hears of changes on: server-sent events, asked for
//! with `POST` so that what is watched can be said, and read with `fetch` so
//! that the request is signed in like any other.
//!
//! Nothing is told without asking again who is listening and what they may
//! see.

use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    time::Duration,
};

use axum::{
    extract::{DefaultBodyLimit, FromRequestParts, State},
    http::{header, request::Parts, HeaderName},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing, Json, Router,
};
use futures_util::stream;
use sea_orm::DbErr;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::time::{sleep, timeout_at, Instant};

use super::{auth::Admin, error::Error, request_context::RequestState, AppState};
use activeadmin_core::{
    realtime::{End, Pending, Subscription},
    resource::relations,
    Action, Id, Resource, Rows,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route(
        "/realtime",
        routing::post(stream).layer(DefaultBodyLimit::max(256 * 1024)),
    )
}

/// How long changes are gathered before they are looked at together.
const COALESCE: Duration = Duration::from_millis(500);
/// Keeps proxies from closing a quiet stream.
const HEARTBEAT: Duration = Duration::from_secs(15);
/// A stream is ended after this long, and the panel opens another.
const LIFE: Duration = Duration::from_secs(15 * 60);
/// What a stream may watch.
const MOST_RESOURCES: usize = 20;
const MOST_RECORDS: usize = 500;
/// The most records a stream remembers its user was able to see.
const MOST_KNOWN: usize = 2000;
/// Records looked up with one query.
const BATCH: usize = 200;
/// The furthest back a stream may ask to hear from.
const MOST_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// The request as it arrived, to ask again later who is signed in.
pub(super) struct Pristine(Parts);

impl FromRequestParts<AppState> for Pristine {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, Self::Rejection> {
        Ok(Self(parts.clone()))
    }
}

#[derive(Deserialize)]
struct Watch {
    resource: String,
    /// The records on screen.
    #[serde(default)]
    ids: Vec<Value>,
}

/// A watched resource.
struct Watched {
    name: String,
    /// The resources on the same table, whose changes are this one's too.
    table: HashSet<String>,
    /// The records its user was able to see when last told of them: a change
    /// that takes one out of their reach is still told.
    known: HashSet<Id>,
}

struct Feed {
    /// The routes' state, before anything of this request is bound to it.
    state: AppState,
    parts: Parts,
    subscription: Subscription,
    watched: Vec<Watched>,
    recheck: Duration,
    checked: Instant,
    ends: Instant,
    greeted: bool,
    done: bool,
}

/// Those of `ids` that the user may see.
async fn visible(
    admin: &Admin,
    state: &AppState,
    resource: &Resource,
    rows: &Rows,
    ids: &[Id],
) -> Result<HashSet<Id>, DbErr> {
    let mut seen = HashSet::new();
    match rows {
        Rows::None => {}
        // Deleted ones too: there is nothing of this resource to keep from them.
        Rows::All if !resource.has_record_rule() => seen.extend(ids),
        _ => {
            for batch in ids.chunks(BATCH) {
                let found = resource
                    .repo
                    .pick(
                        &state.ctx.db,
                        Some(batch.to_vec()),
                        batch.len() as u64,
                        rows,
                    )
                    .await?;
                for row in found {
                    let may = resource.allows_record(&state.ctx, &admin.pid, Action::Read, &row);
                    if let (true, Some(id)) = (may.await, resource.row_id(&row)) {
                        seen.insert(id);
                    }
                }
            }
        }
    }
    Ok(seen)
}

/// The signed-in user of `parts`, if they are still let in.
async fn admit(state: &AppState, parts: &Parts) -> Option<(Admin, AppState)> {
    let mut parts = parts.clone();
    let admin = Admin::from_request_parts(&mut parts, state).await.ok()?;
    let RequestState(state) = RequestState::from_request_parts(&mut parts, state)
        .await
        .ok()?;
    Some((admin, state))
}

fn event(name: &str, data: &Value) -> Event {
    Event::default().event(name).data(data.to_string())
}

impl Feed {
    async fn next(&mut self) -> Option<Event> {
        if self.done {
            return None;
        }
        if !self.greeted {
            self.greeted = true;
            return Some(event("ready", &json!({})));
        }
        loop {
            let wake = (self.checked + self.recheck).min(self.ends);
            if timeout_at(wake, self.subscription.wait()).await.is_ok() {
                sleep(COALESCE).await;
            }
            let pending = self.subscription.take();
            match pending.end {
                Some(End::Closed) => return None,
                Some(End::Replaced) => {
                    self.done = true;
                    return Some(event("replaced", &json!({})));
                }
                None => {}
            }
            if Instant::now() >= self.ends {
                self.done = true;
                return Some(event("renew", &json!({})));
            }
            let quiet = pending.changes.is_empty() && !pending.overflowed;
            if quiet && self.checked.elapsed() < self.recheck {
                continue;
            }
            let (admin, state) = admit(&self.state, &self.parts).await?;
            self.checked = Instant::now();
            if let Some(told) = self.tell(&admin, &state, pending).await {
                return Some(told);
            }
        }
    }

    /// What to say about `pending`, if anything.
    async fn tell(&mut self, admin: &Admin, state: &AppState, pending: Pending) -> Option<Event> {
        if pending.overflowed {
            return Some(event("refresh", &json!({})));
        }
        let mut changes = Vec::new();
        for watched in &mut self.watched {
            let ids: Vec<Id> = pending
                .changes
                .iter()
                .filter(|(resource, _)| watched.table.contains(resource))
                .map(|(_, id)| *id)
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            if ids.is_empty() {
                continue;
            }
            let Some(resource) = relations::find(&state.active_admin.resources, &watched.name)
            else {
                continue;
            };
            if !admin.may(state, resource, Action::Read).await {
                continue;
            }
            let rows = admin.rows(state, resource).await;
            // A relay hands them over without their kind.
            let ids: Vec<Id> = ids.into_iter().filter_map(|id| resource.cast(id)).collect();
            let seen = match visible(admin, state, resource, &rows, &ids).await {
                Ok(seen) => seen,
                // Rather than let the change go unsaid.
                Err(error) => {
                    tracing::error!(target: "loco_rs::station", %error, "couldn't check changed records");
                    return Some(event("refresh", &json!({})));
                }
            };
            let mut told: Vec<Id> = Vec::new();
            for id in ids {
                let knew = watched.known.remove(&id);
                if seen.contains(&id) {
                    if watched.known.len() < MOST_KNOWN {
                        watched.known.insert(id);
                    }
                    told.push(id);
                } else if knew {
                    told.push(id);
                }
            }
            if !told.is_empty() {
                told.sort_unstable();
                let told: Vec<Value> = told.into_iter().map(|id| resource.shown(id)).collect();
                changes.push(json!({ "resource": watched.name, "ids": told }));
            }
        }
        (!changes.is_empty()).then(|| event("change", &json!({ "changes": changes })))
    }
}

fn invalid(admin: &Admin) -> Error {
    let message = admin
        .lang
        .messages
        .t("errors.invalid", &[("field", "watch")]);
    Error::Invalid(
        [("watch".to_string(), message.into())]
            .into_iter()
            .collect(),
    )
}

pub(super) async fn stream(
    Pristine(parts): Pristine,
    State(base): State<AppState>,
    admin: Admin,
    RequestState(state): RequestState,
    Json(body): Json<Value>,
) -> Result<Response, Error> {
    let realtime = state
        .active_admin
        .realtime
        .as_ref()
        .ok_or(Error::NotFound)?;
    let watch: Vec<Watch> =
        serde_json::from_value(body["watch"].clone()).map_err(|_| invalid(&admin))?;
    if watch.len() > MOST_RESOURCES || watch.iter().any(|one| one.ids.len() > MOST_RECORDS) {
        return Err(invalid(&admin));
    }
    // One entry for each resource, however many times it was named.
    let mut asked: HashMap<String, Vec<Value>> = HashMap::new();
    for one in watch {
        asked.entry(one.resource).or_default().extend(one.ids);
    }
    // How long ago the page asked for what it shows.
    let since = match &body["age"] {
        Value::Null => None,
        age => {
            Some(Duration::from_millis(age.as_u64().ok_or_else(|| invalid(&admin))?).min(MOST_AGE))
        }
    };
    let resources = &state.active_admin.resources;
    let mut open = Vec::new();
    for (name, ids) in asked {
        // One they may not read is left out, as one that isn't there would be.
        let Some(resource) = relations::find(resources, &name) else {
            continue;
        };
        if !admin.may(&state, resource, Action::Read).await {
            continue;
        }
        let table: HashSet<String> = resources
            .iter()
            // A source of the app's own is only itself.
            .filter(|other| {
                other.name == resource.name
                    || (!other.repo.custom()
                        && !resource.repo.custom()
                        && other.repo.table() == resource.repo.table()
                        && other.repo.schema() == resource.repo.schema())
            })
            .map(|other| other.name.clone())
            .collect();
        // Read as in an address, so a bare number isn't taken where ids are hidden.
        let ids: HashSet<Id> = ids
            .iter()
            .filter_map(|id| match id {
                Value::String(text) => resource.id(text),
                other => resource.id(&other.to_string()),
            })
            .collect();
        open.push((resource, table, ids.into_iter().collect::<Vec<_>>()));
    }
    // Listening before looking, so that nothing falls between the two.
    let subscription = realtime.subscribe(
        state.tenant.as_deref(),
        admin.impersonator.as_deref().unwrap_or(&admin.pid),
        open.iter()
            .flat_map(|(_, table, _)| table.clone())
            .collect(),
        since,
    );
    let mut watched = Vec::with_capacity(open.len());
    for (resource, table, ids) in open {
        let rows = admin.rows(&state, resource).await;
        watched.push(Watched {
            name: resource.name.clone(),
            known: visible(&admin, &state, resource, &rows, &ids).await?,
            table,
        });
    }
    let now = Instant::now();
    let feed = Feed {
        state: base,
        parts,
        subscription,
        watched,
        recheck: realtime.recheck,
        checked: now,
        ends: now + LIFE,
        greeted: false,
        done: false,
    };
    let events = stream::unfold(feed, |mut feed| async move {
        let event = feed.next().await?;
        Some((Ok::<_, Infallible>(event), feed))
    });
    let headers = [
        (header::CACHE_CONTROL, "no-cache, no-transform"),
        // nginx holds a response back otherwise.
        (HeaderName::from_static("x-accel-buffering"), "no"),
    ];
    let events = Sse::new(events).keep_alive(KeepAlive::new().interval(HEARTBEAT));
    Ok((headers, events).into_response())
}
