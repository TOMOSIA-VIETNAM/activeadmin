//! Lists saved under a name: their search, filters, sorting and tab, and the
//! columns shown. Kept in a table of the app's, for one user or for everyone
//! who may read the resource.

use sea_orm::DatabaseConnection;
use serde_json::{json, Map, Value};

use crate::kernel::error::Result;
use crate::ActiveAdmin;
use crate::{
    repo::{Filter, Holds, Query, Repo, TableSpec},
    Id, Rows,
};

/// The table this feature keeps its records in.
pub(crate) const TABLE: TableSpec = TableSpec {
    what: "admin saved views",
    columns: &[
        ("resource", Holds::Text),
        ("name", Holds::Text),
        ("owner_pid", Holds::Text),
        ("shared", Holds::Anything),
        ("query", Holds::Text),
        ("columns", Holds::Json),
    ],
};

/// Longest name, and longest address, a view may have.
pub(crate) const MAX_NAME: usize = 80;
pub(crate) const MAX_QUERY: usize = 4000;

fn asking(filters: Vec<(String, Filter)>) -> Query {
    Query {
        page: 1,
        per_page: 500,
        search: None,
        sort: vec![("name".to_string(), false), ("id".to_string(), false)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters,
        scope: None,
        rows: Rows::All,
    }
}

/// The views of `resource` that `pid` may open: their own, then those shared.
pub(crate) async fn of(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    pid: &str,
) -> Result<Vec<Value>, sea_orm::DbErr> {
    let named = || ("resource".to_string(), Filter::Equals(resource.into()));
    let own = asking(vec![
        named(),
        ("owner_pid".into(), Filter::Equals(pid.into())),
    ]);
    let shared = asking(vec![
        named(),
        ("shared".into(), Filter::Equals(true.into())),
    ]);
    let mut views = repo.rows(db, &own, 0, 500).await?;
    for view in repo.rows(db, &shared, 0, 500).await? {
        if view["owner_pid"] != pid {
            views.push(view);
        }
    }
    Ok(views)
}

/// A stored view as the interface takes it.
pub(crate) fn shown(view: &Value, pid: &str) -> Value {
    json!({
        "id": view["id"],
        "name": view["name"],
        "shared": view["shared"],
        "mine": view["owner_pid"] == pid,
        "query": view["query"],
        "columns": view["columns"],
    })
}

/// A new row of the table, from what the user sent. `Err` is the message for
/// the field that is wrong.
pub(crate) fn row(
    resource: &str,
    pid: &str,
    name: &str,
    shared: bool,
    query: &str,
    columns: &Value,
) -> Map<String, Value> {
    let mut row = Map::new();
    row.insert("resource".into(), resource.into());
    row.insert("name".into(), name.into());
    row.insert("owner_pid".into(), pid.into());
    row.insert("shared".into(), shared.into());
    row.insert("query".into(), query.into());
    row.insert("columns".into(), columns.clone());
    row
}

/// The view `id`, if it's of `resource` and the user may open it.
pub(crate) async fn find(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    id: Id,
) -> Result<Option<Value>, sea_orm::DbErr> {
    Ok(repo
        .find(db, id, &Rows::All)
        .await?
        .filter(|view| view["resource"] == resource))
}

impl ActiveAdmin {
    pub(crate) fn check_saved_views(&self) -> Result<()> {
        match &self.saved_views {
            Some(views) => Self::check_table(&crate::views::TABLE, &**views),
            None => Ok(()),
        }
    }
}
