//! Who changed what, kept in a table of the app's.

use std::{collections::HashMap, future::Future, pin::Pin};

use loco_rs::app::AppContext;
use sea_orm::{DatabaseConnection, DbErr};
use serde_json::{json, Map, Value};

use crate::{
    repo::{Filter, Holds, Query, Repo, TableSpec},
    Id, Rows,
};

/// The table this feature keeps its records in.
pub(crate) const TABLE: TableSpec = TableSpec {
    what: "admin history",
    columns: &[
        ("subject_table", Holds::Anything),
        ("subject_id", Holds::Anything),
        ("action", Holds::Anything),
        ("user_pid", Holds::Anything),
        ("changes", Holds::Anything),
        ("created_at", Holds::Anything),
    ],
};

/// Most entries shown for one record.
const SHOWN: u64 = 50;

pub(crate) type UserName = Box<
    dyn Fn(AppContext, String) -> Pin<Box<dyn Future<Output = Option<String>> + Send>>
        + Send
        + Sync,
>;

/// One thing a user did to one record.
pub(crate) struct Event<'a> {
    pub table: String,
    pub id: Id,
    /// `create`, `update`, `delete`, `restore`, `force_delete` or
    /// `action:{key}`.
    pub action: &'a str,
    pub user_pid: &'a str,
    /// By field: `[before, after]`, or `null` when the values are secret.
    pub changes: Option<Map<String, Value>>,
}

pub(crate) async fn record(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    event: Event<'_>,
) -> Result<(), DbErr> {
    let mut row = Map::new();
    row.insert("subject_table".into(), event.table.into());
    let id = if repo.is_text("subject_id") {
        event.id.to_string().into()
    } else {
        event.id.into()
    };
    row.insert("subject_id".into(), id);
    row.insert("action".into(), event.action.into());
    row.insert("user_pid".into(), event.user_pid.into());
    row.insert("changes".into(), json!(event.changes));
    repo.create(db, row, &Rows::All).await?;
    Ok(())
}

/// The latest entries about a record, newest first.
pub(crate) async fn of(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    table: String,
    id: Id,
) -> Result<Vec<Value>, DbErr> {
    let id: sea_orm::Value = if repo.is_text("subject_id") {
        id.to_string().into()
    } else {
        id.into()
    };
    let query = Query {
        page: 1,
        per_page: SHOWN,
        search: None,
        sort: vec![("id".to_string(), true)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters: vec![
            ("subject_table".to_string(), Filter::Equals(table.into())),
            ("subject_id".to_string(), Filter::Equals(id)),
        ],
        scope: None,
        // The caller has checked the user may see the record.
        rows: Rows::All,
    };
    repo.rows(db, &query, 0, SHOWN).await
}

/// A batch of the viewer's recent events on resources they can read.
pub(crate) async fn by_user(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    pid: &str,
    tables: Vec<sea_orm::Value>,
    offset: u64,
    limit: u64,
) -> Result<Vec<Value>, DbErr> {
    let query = Query {
        page: 1,
        per_page: limit,
        search: None,
        sort: vec![("created_at".into(), true), ("id".into(), true)],
        order_values: Default::default(),
        search_also: Vec::new(),
        filters: vec![
            ("user_pid".into(), Filter::Equals(pid.into())),
            ("subject_table".into(), Filter::In(tables)),
        ],
        scope: None,
        rows: Rows::All,
        columns: Default::default(),
    };
    repo.rows(db, &query, offset, limit).await
}

/// Which events the audit log is asked for.
#[derive(Default)]
pub(crate) struct Asked {
    pub tables: Vec<sea_orm::Value>,
    pub user_pid: Option<String>,
    pub action: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    /// Only events older than the one with this id.
    pub before: Option<i64>,
}

/// Up to `limit` events that match, newest first.
pub(crate) async fn page(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    asked: &Asked,
    limit: u64,
) -> Result<Vec<Value>, DbErr> {
    let mut filters = vec![("subject_table".into(), Filter::In(asked.tables.clone()))];
    if let Some(pid) = &asked.user_pid {
        filters.push(("user_pid".into(), Filter::Equals(pid.clone().into())));
    }
    if let Some(action) = &asked.action {
        filters.push(("action".into(), Filter::Equals(action.clone().into())));
    }
    if let Some(from) = &asked.from {
        filters.push(("created_at".into(), Filter::From(from.clone().into())));
    }
    if let Some(to) = &asked.to {
        filters.push(("created_at".into(), Filter::To(to.clone().into())));
    }
    if let Some(before) = asked.before {
        filters.push(("id".into(), Filter::To((before - 1).into())));
    }
    let query = Query {
        page: 1,
        per_page: limit,
        search: None,
        sort: vec![("id".into(), true)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters,
        scope: None,
        // The caller checks each event against what the viewer may see.
        rows: Rows::All,
    };
    repo.rows(db, &query, 0, limit).await
}

/// One event about this record, if there is such.
pub(crate) async fn find(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    table: String,
    record: Id,
    event: i64,
) -> Result<Option<Value>, DbErr> {
    let record: sea_orm::Value = if repo.is_text("subject_id") {
        record.to_string().into()
    } else {
        record.into()
    };
    let query = Query {
        page: 1,
        per_page: 1,
        search: None,
        sort: Vec::new(),
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters: vec![
            ("id".into(), Filter::Equals(event.into())),
            ("subject_table".into(), Filter::Equals(table.into())),
            ("subject_id".into(), Filter::Equals(record)),
        ],
        scope: None,
        rows: Rows::All,
    };
    Ok(repo.rows(db, &query, 0, 1).await?.into_iter().next())
}

/// A change your app made outside the panel, to put in the history beside
/// what people did in it.
///
/// ```ignore
/// Change::new("products", product.id, "update")
///     .by("price-sync")
///     .field("price", 10, 12)
///     .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
///     .await?;
/// ```
#[must_use]
pub struct Change {
    table: String,
    id: Id,
    action: String,
    user_pid: String,
    changes: Map<String, Value>,
}

impl Change {
    /// What happened (`create`, `update` or `delete`) to the row `id` of the
    /// database table `table`.
    pub fn new(table: &str, id: impl Into<Id>, action: &str) -> Self {
        Self {
            table: table.to_string(),
            id: id.into(),
            action: action.to_string(),
            user_pid: String::new(),
            changes: Map::new(),
        }
    }

    /// Who did it: a user's `pid`, or a name for the job that did.
    pub fn by(mut self, user_pid: &str) -> Self {
        self.user_pid = user_pid.to_string();
        self
    }

    /// A column that changed, with what it held before and after.
    pub fn field(mut self, key: &str, before: impl Into<Value>, after: impl Into<Value>) -> Self {
        self.changes
            .insert(key.to_string(), json!([before.into(), after.into()]));
        self
    }

    /// A column that changed, without keeping its values.
    pub fn secret(mut self, key: &str) -> Self {
        self.changes.insert(key.to_string(), Value::Null);
        self
    }

    /// Write it to the history table, the one given to
    /// [`Station::history`](crate::Station::history).
    pub async fn record<E, A>(self, db: &DatabaseConnection) -> Result<(), DbErr>
    where
        E: sea_orm::EntityTrait,
        E::Column: std::str::FromStr,
        E::Model: serde::Serialize
            + serde::de::DeserializeOwned
            + sea_orm::IntoActiveModel<A>
            + Send
            + Sync,
        A: sea_orm::ActiveModelTrait<Entity = E>
            + sea_orm::ActiveModelBehavior
            + sea_orm::TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        if !matches!(self.action.as_str(), "create" | "update" | "delete") {
            return Err(DbErr::Custom(format!(
                "a recorded change is a `create`, `update` or `delete`, not `{}`",
                self.action
            )));
        }
        let repo = crate::repo::SeaRepo::<E, A>(std::marker::PhantomData);
        let event = Event {
            table: self.table,
            id: self.id,
            action: &self.action,
            user_pid: &self.user_pid,
            changes: (!self.changes.is_empty()).then_some(self.changes),
        };
        record(&repo, db, event).await
    }
}

/// What to call each of these users, for those the app can name.
pub(crate) async fn names(
    ctx: &AppContext,
    user_name: Option<&UserName>,
    rows: &[Value],
) -> HashMap<String, String> {
    let mut names = HashMap::new();
    let Some(user_name) = user_name else {
        return names;
    };
    for pid in rows.iter().filter_map(|r| r["user_pid"].as_str()) {
        if !names.contains_key(pid) {
            let name = user_name(ctx.clone(), pid.to_string()).await;
            names.insert(pid.to_string(), name.unwrap_or_else(|| pid.to_string()));
        }
    }
    names
}
