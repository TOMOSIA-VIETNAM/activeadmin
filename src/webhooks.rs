//! Telling other systems about changes: what is declared, what is sent and
//! what is written down about sending it. Requests are signed as
//! [Standard Webhooks](https://www.standardwebhooks.com) says, so receivers
//! can check them with its libraries.
//!
//! Delivery itself needs a queue and an HTTP client, so it lives with the Loco
//! adapter, behind [`Sender`].

use std::{
    collections::HashSet,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Arc,
    time::{Duration, SystemTime},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{DateTime, SecondsFormat, Utc};
use hmac::{Hmac, KeyInit, Mac};
use sea_orm::{DatabaseConnection, DbErr};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use url::Url;

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{
    repo::{Filter, Holds, Query, Repo, TableSpec},
    resource::{Field, Kind},
    Id, Resource, Rows,
};

/// The table delivery attempts are written to.
pub(crate) const TABLE: TableSpec = TableSpec {
    what: "admin webhook deliveries",
    columns: &[
        ("delivery_id", Holds::Text),
        ("url", Holds::Text),
        ("event", Holds::Text),
        ("resource", Holds::Text),
        ("record_id", Holds::Text),
        ("attempt", Holds::Anything),
        ("status", Holds::Anything),
        ("delivered", Holds::Anything),
        ("response", Holds::Text),
        ("created_at", Holds::Anything),
    ],
};

/// The most retries a delivery may be given.
const MOST_RETRIES: u32 = 20;
/// The shortest key a secret may hold, as Standard Webhooks asks.
const SHORTEST_KEY: usize = 24;

/// What happened to a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A record was made.
    Created,
    /// A record was changed, or taken back out of the trash.
    Updated,
    /// A record was moved to the trash or deleted for good.
    Deleted,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Event::Created => "created",
            Event::Updated => "updated",
            Event::Deleted => "deleted",
        }
    }

    /// The event a history action stands for.
    fn of(action: &str) -> Self {
        match action {
            "create" => Event::Created,
            "delete" | "force_delete" => Event::Deleted,
            _ => Event::Updated,
        }
    }
}

/// A URL to tell about changes, given to
/// [`ActiveAdmin::webhook`](crate::ActiveAdmin::webhook).
///
/// ```ignore
/// Webhook::new("https://example.com/hooks/admin")
///     .on([Event::Created, Event::Updated])
///     .secret(std::env::var("WEBHOOK_SECRET")?)
/// ```
#[must_use]
pub struct Webhook {
    pub(crate) url: String,
    events: Vec<Event>,
    pub(crate) secret: String,
    payload: Option<Arc<Payload>>,
}

type Payload = dyn Fn(Event, Value) -> Option<Value> + Send + Sync;

impl Webhook {
    /// An `http` or `https` URL. It needs [`on`](Webhook::on) and
    /// [`secret`](Webhook::secret) too.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            events: Vec::new(),
            secret: String::new(),
            payload: None,
        }
    }

    /// The events it is told about.
    pub fn on(mut self, events: impl IntoIterator<Item = Event>) -> Self {
        self.events = events.into_iter().collect();
        self
    }

    /// Change what is sent, or send nothing by returning `None`. `body` is
    /// what would be sent: its `data` holds only the declared fields that
    /// everybody who may see the record sees. What you add is up to you. It
    /// runs while the user waits for the save, so keep it quick.
    ///
    /// ```ignore
    /// .payload(|_, body| (body["resource"] == "products").then_some(body))
    /// ```
    pub fn payload(
        mut self,
        change: impl Fn(Event, Value) -> Option<Value> + Send + Sync + 'static,
    ) -> Self {
        self.payload = Some(Arc::new(change));
        self
    }

    /// What its requests are signed with: `whsec_` and then at least 24 random
    /// bytes in base64, as `openssl rand -base64 32` prints. The prefix may be
    /// left out.
    pub fn secret(mut self, secret: impl Into<String>) -> Self {
        self.secret = secret.into();
        self
    }

    /// What names it in a queued job, which mustn't hold the URL: it may
    /// carry a token.
    pub(crate) fn key(&self) -> String {
        let url = Url::parse(&self.url).map_or_else(|_| self.url.clone(), Into::into);
        Sha256::digest(url)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The URL as it may be written down: which server, not where on it, since
    /// a path or a query may be the secret.
    pub(crate) fn shown_url(&self) -> String {
        let Ok(url) = Url::parse(&self.url) else {
            return String::new();
        };
        let mut shown = url.origin().ascii_serialization();
        if url.path() != "/" {
            shown.push_str("/…");
        }
        shown
    }

    /// Why it won't do, if it won't. Never says the secret or the URL.
    fn wrong(&self) -> Option<&'static str> {
        let usable = Url::parse(&self.url).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some_and(|host| !host.is_empty())
                && url.username().is_empty()
                && url.password().is_none()
        });
        if !usable {
            return Some("needs an `http` or `https` URL without a user name or password");
        }
        if self.events.is_empty() {
            return Some("needs `on` with at least one event");
        }
        let repeated = self
            .events
            .iter()
            .enumerate()
            .any(|(at, event)| self.events[..at].contains(event));
        if repeated {
            return Some("names an event twice");
        }
        key(&self.secret)
            .is_none()
            .then_some("needs a `secret` of at least 24 random bytes in base64")
    }
}

/// How often a failed delivery is tried again, and how long after.
#[derive(Clone, Copy)]
pub(crate) struct Retries {
    pub times: u32,
    /// The wait before the first retry; each later one is twice as long.
    pub backoff: Duration,
}

impl Default for Retries {
    fn default() -> Self {
        Self {
            times: 8,
            backoff: Duration::from_secs(30),
        }
    }
}

/// Why these webhooks can't work, if they can't.
pub(crate) fn wrong(webhooks: &[Webhook], retries: Retries) -> Option<String> {
    let mut seen = HashSet::new();
    for (at, webhook) in webhooks.iter().enumerate() {
        let at = at + 1;
        if let Some(wrong) = webhook.wrong() {
            return Some(format!("webhook {at} {wrong}"));
        }
        if !seen.insert(webhook.key()) {
            return Some(format!("webhook {at} has the same URL as an earlier one"));
        }
    }
    if retries.times > MOST_RETRIES {
        return Some(format!("`webhook_retries` takes at most {MOST_RETRIES}"));
    }
    (retries.backoff > Duration::from_secs(60 * 60))
        .then(|| "`webhook_retries` waits at most an hour".to_string())
}

/// One event for one webhook: what a queued job holds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Delivery {
    /// The `webhook-id`, the same on every attempt.
    pub id: String,
    /// [`Webhook::key`].
    pub webhook: String,
    /// Such as `products.created`.
    pub event: String,
    pub resource: String,
    pub record: String,
    pub tenant: Option<String>,
    /// Exactly what is sent and signed.
    pub body: String,
    /// A log row written before every attempt at this one: where to count
    /// its attempts from.
    pub since: Option<i64>,
}

/// Sends deliveries without keeping the caller waiting.
pub(crate) trait Sender: Send + Sync {
    fn send(&self, delivery: Delivery);
}

/// Whether any webhook asked to hear of what `action` does.
pub(crate) fn listening(webhooks: &[Webhook], action: &str) -> bool {
    let event = Event::of(action);
    webhooks
        .iter()
        .any(|webhook| webhook.events.contains(&event))
}

/// A change that has been committed.
pub(crate) struct Change<'a> {
    /// With every field, whoever made the change.
    pub resource: &'a Resource,
    pub id: Id,
    /// As the history words it: `create`, `update`, `delete`, `force_delete`
    /// or `restore`.
    pub action: &'a str,
    /// The record as stored; for a deletion, as it was.
    pub record: &'a Value,
    pub tenant: Option<&'a str>,
}

/// Hand the change to every webhook that asked to hear of it.
pub(crate) fn announce(sender: &dyn Sender, webhooks: &[Webhook], change: Change<'_>) {
    if !listening(webhooks, change.action) {
        return;
    }
    let event = Event::of(change.action);
    let name = format!("{}.{}", change.resource.name, event.name());
    let at = DateTime::<Utc>::from(SystemTime::now()).to_rfc3339_opts(SecondsFormat::Secs, true);
    let mut body = json!({
        "type": name,
        "timestamp": at,
        "resource": change.resource.name,
        "id": change.id,
        "action": change.action,
        "data": data(change.resource, change.record),
    });
    if let Some(tenant) = change.tenant {
        body["tenant"] = tenant.into();
    }
    for webhook in webhooks.iter().filter(|w| w.events.contains(&event)) {
        let body = match &webhook.payload {
            // The change is saved: the app's code must not fail the request.
            Some(payload) => {
                match catch_unwind(AssertUnwindSafe(|| payload(event, body.clone()))) {
                    Ok(Some(body)) => body,
                    Ok(None) => continue,
                    Err(_) => {
                        tracing::error!(target: "loco_rs::station", event = %name, "a webhook's `payload` panicked");
                        continue;
                    }
                }
            }
            None => body.clone(),
        };
        sender.send(Delivery {
            id: uuid::Uuid::new_v4().to_string(),
            webhook: webhook.key(),
            event: name.clone(),
            resource: change.resource.name.clone(),
            record: change.id.to_string(),
            tenant: change.tenant.map(str::to_string),
            body: body.to_string(),
            since: None,
        });
    }
}

/// Whether only some users, or nobody, may see what this field holds. One on
/// neither the list nor the record's page is only for whoever fills the form.
fn private(resource: &Resource, field: &Field) -> bool {
    field.see.is_some()
        || (!field.on_index && !field.on_show)
        || field.file_rule.is_some()
        || field
            .section
            .is_some_and(|at| resource.sections[at].see.is_some())
        || matches!(field.kind, Kind::Password | Kind::Hidden)
}

/// What the record holds of the declared fields that everybody who may see the
/// record sees. Anything not declared stays behind.
fn data(resource: &Resource, record: &Value) -> Map<String, Value> {
    let withheld: HashSet<&str> = resource
        .fields
        .iter()
        .filter(|field| field.column.is_none() && private(resource, field))
        .map(|field| field.key.as_str())
        .collect();
    let mut data = Map::new();
    data.insert("id".to_string(), record["id"].clone());
    for field in &resource.fields {
        let stored = !field.virtual_input
            && field.through.is_none()
            && field.compute.is_none()
            && !matches!(
                field.kind,
                Kind::Computed
                    | Kind::Aggregate
                    | Kind::Array
                    | Kind::Preview
                    | Kind::Heading
                    | Kind::RecordLink
            );
        if !stored
            || private(resource, field)
            || withheld.contains(field.column_name())
            || field
                .show_when
                .as_ref()
                .is_some_and(|when| !when.holds(record))
            || field
                .section
                .and_then(|at| resource.sections[at].when.as_ref())
                .is_some_and(|when| !when.holds(record))
        {
            continue;
        }
        let mut value = if field.kind == Kind::Location {
            field.location_at(record)
        } else if let Some(reference) = &field.reference {
            reference.value_at(field, record)
        } else if let Some(value) = record.get(field.column_name()) {
            value.clone()
        } else {
            continue;
        };
        if field.is_list() {
            field.keep_declared(&mut value);
            drop_ruled_files(field, &mut value);
        }
        data.insert(field.key.clone(), value);
    }
    data
}

/// Take the files with rules about who may do what with them out of the items
/// of `list`, however deep.
fn drop_ruled_files(list: &Field, items: &mut Value) {
    for item in items.as_array_mut().into_iter().flatten() {
        let (holder, item) = if list.kind == Kind::Blocks {
            let Some(block) = list.block_of(item) else {
                continue;
            };
            let Some(data) = item.get_mut("data") else {
                continue;
            };
            (block, data)
        } else {
            (list, item)
        };
        let Some(item) = item.as_object_mut() else {
            continue;
        };
        for part in &holder.look.list.fields {
            if part.file_rule.is_some() {
                item.remove(&part.key);
            } else if part.is_list() {
                if let Some(inner) = item.get_mut(&part.key) {
                    drop_ruled_files(part, inner);
                }
            }
        }
    }
}

/// The bytes a secret stands for, if it is one.
fn key(secret: &str) -> Option<Vec<u8>> {
    let encoded = secret.strip_prefix("whsec_").unwrap_or(secret);
    STANDARD
        .decode(encoded)
        .ok()
        .filter(|key| key.len() >= SHORTEST_KEY)
}

/// The `webhook-signature` of a delivery sent at `timestamp`.
pub(crate) fn signature(secret: &str, id: &str, timestamp: u64, body: &str) -> String {
    // `mount` has refused a secret that isn't one.
    let key = key(secret).unwrap_or_default();
    let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("HMAC takes a key of any length");
    mac.update(format!("{id}.{timestamp}.{body}").as_bytes());
    format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
}

/// How one attempt went.
pub(crate) struct Attempt<'a> {
    pub delivery: &'a Delivery,
    pub url: String,
    /// Counted from 1.
    pub number: u32,
    /// None if nothing answered.
    pub status: Option<u16>,
    pub delivered: bool,
    /// What the receiver said, or why it couldn't be asked.
    pub response: String,
}

pub(crate) async fn record(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    attempt: Attempt<'_>,
) -> Result<(), DbErr> {
    let mut row = Map::new();
    row.insert("delivery_id".into(), attempt.delivery.id.clone().into());
    row.insert("url".into(), attempt.url.into());
    row.insert("event".into(), attempt.delivery.event.clone().into());
    row.insert("resource".into(), attempt.delivery.resource.clone().into());
    row.insert("record_id".into(), attempt.delivery.record.clone().into());
    row.insert("attempt".into(), attempt.number.into());
    row.insert("status".into(), attempt.status.into());
    row.insert("delivered".into(), attempt.delivered.into());
    row.insert("response".into(), attempt.response.into());
    repo.create(db, row, &Rows::All).await?;
    Ok(())
}

fn asking(filters: Vec<(String, Filter)>, limit: u64) -> Query {
    Query {
        page: 1,
        per_page: limit,
        search: None,
        sort: vec![("id".into(), true)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters,
        scope: None,
        // The caller checks each entry against what the viewer may see.
        rows: Rows::All,
    }
}

/// The id of the newest row of the log, if it has one.
pub(crate) async fn newest(repo: &dyn Repo, db: &DatabaseConnection) -> Result<Option<i64>, DbErr> {
    let rows = page(repo, db, None, 1).await?;
    Ok(rows.first().and_then(|row| row["id"].as_i64()))
}

/// How many attempts of a delivery are written down.
pub(crate) async fn attempts(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    delivery: &Delivery,
) -> Result<u64, DbErr> {
    let mut filters = vec![(
        "delivery_id".into(),
        Filter::Equals(delivery.id.clone().into()),
    )];
    // By the primary key first, so that an old log isn't read through.
    if let Some(since) = delivery.since {
        filters.push(("id".into(), Filter::From(since.into())));
    }
    repo.count(db, &asking(filters, 1)).await
}

/// Up to `limit` attempts, newest first, older than the one with id `before`.
pub(crate) async fn page(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    before: Option<i64>,
    limit: u64,
) -> Result<Vec<Value>, DbErr> {
    let filters = before
        .map(|before| ("id".into(), Filter::To(before.saturating_sub(1).into())))
        .into_iter()
        .collect();
    repo.rows(db, &asking(filters, limit), 0, limit).await
}

impl ActiveAdmin {
    pub(crate) fn check_webhooks(&self) -> Result<()> {
        if let Some(wrong) = crate::webhooks::wrong(&self.webhooks, self.webhook_retries) {
            return Err(Error::Message(format!("activeadmin: {wrong}")));
        }
        let Some(deliveries) = &self.webhook_deliveries else {
            for (set, what) in [
                (!self.webhooks.is_empty(), "webhook"),
                (self.declares_webhook_log(), "webhook_log"),
            ] {
                if set {
                    return Err(Error::Message(format!(
                        "admin `{what}` needs `ActiveAdmin::webhook_deliveries`"
                    )));
                }
            }
            return Ok(());
        };
        Self::check_table(&crate::webhooks::TABLE, &**deliveries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_down_the_server_and_not_the_path() {
        for (url, shown) in [
            (
                "https://hooks.example.com/services/T0/B0/s3cret?k=v",
                "https://hooks.example.com/…",
            ),
            ("http://127.0.0.1:8080/?token=x", "http://127.0.0.1:8080"),
            ("https://example.com", "https://example.com"),
        ] {
            assert_eq!(Webhook::new(url).shown_url(), shown);
        }
    }

    #[test]
    fn leaves_ruled_files_out_of_items_at_any_depth() {
        let ruled = || Field::file("contract").authorize_files(|_, _, _| async { true });
        let field = Field::blocks("content").block(
            "papers",
            [
                ruled(),
                Field::repeater("more", [ruled(), Field::text("note")]),
            ],
        );
        let mut value = json!([{
            "type": "papers",
            "data": { "contract": "a.pdf", "more": [{ "contract": "b.pdf", "note": "n" }] },
        }]);
        drop_ruled_files(&field, &mut value);
        assert_eq!(
            value,
            json!([{ "type": "papers", "data": { "more": [{ "note": "n" }] } }])
        );
    }

    /// The example of the Standard Webhooks libraries.
    #[test]
    fn signs_as_standard_webhooks_does() {
        let signed = signature(
            "whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD",
            "msg_27UH4WbU6Z5A5EzD8u03UvzRbpk",
            1_649_367_553,
            r#"{"email":"test@example.com","username":"test_user"}"#,
        );
        assert_eq!(signed, "v1,tZ1I4/hDygAJgO5TYxiSd6Sd0kDW6hPenDe+bTa3Kkw=");
    }
}
