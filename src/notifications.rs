//! Application notices stored in a table of the host's choosing.

use std::{future::Future, marker::PhantomData, pin::Pin, str::FromStr, sync::Arc};

use chrono::{Duration, Utc};
use sea_orm::{
    sea_query::{Alias, Expr},
    ActiveModelBehavior, ActiveModelTrait, Condition, DatabaseConnection, DbErr, EntityTrait,
    ExprTrait, IntoActiveModel, Iterable, PrimaryKeyToColumn, QueryFilter, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Map, Value};

use crate::{
    repo::{Holds, Query, Repo, SeaRepo, TableSpec},
    Context, Id, Rows, Station,
};

const TABLE: TableSpec = TableSpec {
    what: "admin notifications",
    columns: &[
        ("recipient_pid", Holds::Text),
        ("title", Holds::Text),
        ("body", Holds::Text),
        ("level", Holds::Text),
        ("resource", Holds::Text),
        ("record_id", Holds::Text),
        ("created_at", Holds::Zoned),
        ("expires_at", Holds::Zoned),
        ("read_at", Holds::Zoned),
    ],
};

/// The importance of a notification, shown as text in the inbox.
#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationLevel {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// App-authored text, optionally linked to a panel record.
pub struct Notification {
    title: String,
    body: Option<String>,
    level: NotificationLevel,
    target: Option<(String, Id)>,
    expires_at: Option<chrono::DateTime<Utc>>,
}

impl Notification {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: None,
            level: NotificationLevel::Info,
            target: None,
            expires_at: None,
        }
    }

    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    #[must_use]
    pub fn level(mut self, level: NotificationLevel) -> Self {
        self.level = level;
        self
    }

    /// Link to a record and require access to it before showing this notice.
    #[must_use]
    pub fn record(mut self, resource: &str, id: Id) -> Self {
        self.target = Some((resource.into(), id));
        self
    }

    /// Override the default expiration of 30 days from delivery.
    #[must_use]
    pub fn expires_at(mut self, at: chrono::DateTime<Utc>) -> Self {
        self.expires_at = Some(at);
        self
    }
}

type Prune = fn(DatabaseConnection) -> Pin<Box<dyn Future<Output = Result<u64, DbErr>> + Send>>;

/// A shared notification inbox. Register a clone with the station and keep
/// the handle to deliver messages from actions, hooks, or jobs.
#[derive(Clone)]
pub struct Notifications {
    pub(crate) repo: Arc<dyn Repo>,
    prune: Prune,
    invalid: Option<String>,
}

impl Notifications {
    /// Use the app's SeaORM entity and active model for the inbox.
    pub fn new<E, A>() -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        let repo: Arc<dyn Repo> = Arc::new(SeaRepo::<E, A>(PhantomData));
        let mut keys = E::PrimaryKey::iter();
        let primary_id = keys
            .next()
            .is_some_and(|key| sea_orm::Iden::to_string(&key.into_column()) == "id")
            && keys.next().is_none();
        let invalid = check_table(&*repo, primary_id).err();
        Self {
            repo,
            invalid,
            prune: |db| {
                Box::pin(async move {
                    let deleted = E::delete_many()
                        .filter(Expr::col(Alias::new("expires_at")).lte(Utc::now().fixed_offset()))
                        .exec(&db)
                        .await?;
                    Ok(deleted.rows_affected)
                })
            },
        }
    }

    /// Deliver to one user in the supplied data context. For a tenant inbox,
    /// supply that tenant's context, as an action or save hook receives.
    pub async fn send(
        &self,
        ctx: &Context,
        recipient_pid: &str,
        notice: Notification,
    ) -> Result<Id, DbErr> {
        self.check().map_err(DbErr::Custom)?;
        if recipient_pid.trim().is_empty() || notice.title.trim().is_empty() {
            return Err(DbErr::Custom(
                "a notification needs a recipient and title".into(),
            ));
        }
        let now = Utc::now();
        let expires = notice
            .expires_at
            .unwrap_or_else(|| now + Duration::days(30));
        let (resource, record) = match notice.target {
            Some((resource, record)) if !resource.trim().is_empty() => {
                (Some(resource), Some(record.to_string()))
            }
            Some(_) => {
                return Err(DbErr::Custom(
                    "a linked notification needs a resource".into(),
                ))
            }
            None => (None, None),
        };
        let mut values = Map::from_iter([
            ("recipient_pid".into(), recipient_pid.into()),
            ("title".into(), notice.title.into()),
            ("body".into(), json!(notice.body)),
            ("level".into(), json!(notice.level)),
            ("resource".into(), json!(resource)),
            ("record_id".into(), json!(record)),
            ("created_at".into(), now.to_rfc3339().into()),
            ("expires_at".into(), expires.to_rfc3339().into()),
            ("read_at".into(), Value::Null),
        ]);
        if self.repo.is_uuid("id") {
            values.insert("id".into(), uuid::Uuid::new_v4().to_string().into());
        }
        let row = self.repo.create(&ctx.db, values, &Rows::All).await?;
        row.and_then(|row| self.repo.read_id("id", &row))
            .ok_or_else(|| DbErr::Custom("could not store notification".into()))
    }

    /// Remove expired notifications in this data context. Run from an app job.
    pub async fn purge_expired(&self, ctx: &Context) -> Result<u64, DbErr> {
        self.check().map_err(DbErr::Custom)?;
        (self.prune)(ctx.db.clone()).await
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        self.invalid.clone().map_or(Ok(()), Err)
    }
}

fn check_table(repo: &dyn Repo, primary_id: bool) -> Result<(), String> {
    TABLE.check(repo)?;
    let supported_id = repo.is_uuid("id")
        || repo
            .integer_range("id")
            .is_some_and(|(_, max)| max <= i128::from(i64::MAX));
    if !primary_id || !supported_id {
        return Err(
            "admin notifications: primary key must be an integer or UUID named `id`".into(),
        );
    }
    for column in ["body", "resource", "record_id", "read_at"] {
        if repo.nullable(column) != Some(true) {
            return Err(format!("admin notifications: `{column}` must allow null"));
        }
    }
    Ok(())
}

impl Station {
    /// Enable the inbox and its bell on authenticated panel pages.
    #[must_use]
    pub fn notifications(mut self, notifications: Notifications) -> Self {
        self.notifications = Some(notifications);
        self
    }
}

pub(crate) fn active(pid: &str, unread: bool) -> Rows {
    let mut condition = Condition::all()
        .add(Expr::col(Alias::new("recipient_pid")).eq(pid))
        .add(Expr::col(Alias::new("expires_at")).gt(Utc::now().fixed_offset()));
    if unread {
        condition = condition.add(Expr::col(Alias::new("read_at")).is_null());
    }
    condition.into()
}

pub(crate) fn query(rows: Rows, batch: u64) -> Query {
    Query {
        page: 1,
        per_page: batch,
        sort: vec![("created_at".into(), true), ("id".into(), true)],
        rows,
        search: None,
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters: Vec::new(),
        scope: None,
    }
}
