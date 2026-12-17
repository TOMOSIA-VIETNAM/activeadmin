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
