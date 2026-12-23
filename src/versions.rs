//! What each record held after each save, kept in a table of the app's, to
//! compare and to go back to.

use sea_orm::DatabaseConnection;
use serde_json::{Map, Value};

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{
    repo::{Filter, Holds, Query, Repo, TableSpec},
    Id, Rows,
};

/// Kept in a snapshot: the editing session that autosaved it. It is never
/// handed to readers.
const SESSION: &str = "_autosave";

/// The table this feature keeps its records in.
pub(crate) const TABLE: TableSpec = TableSpec {
    what: "admin versions",
    columns: &[
        ("resource", Holds::Text),
        ("record_id", Holds::Text),
        ("user_pid", Holds::Text),
        ("snapshot", Holds::Json),
        ("created_at", Holds::Anything),
    ],
};

/// Most a resource may keep of one record.
pub(crate) const MOST: usize = 500;

fn asking(resource: &str, record: Id, limit: u64) -> Query {
    Query {
        page: 1,
        per_page: limit,
        search: None,
        sort: vec![("id".to_string(), true)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters: vec![
            ("resource".into(), Filter::Equals(resource.into())),
            (
                "record_id".into(),
                Filter::Equals(record.to_string().into()),
            ),
        ],
        scope: None,
        rows: Rows::All,
    }
}

/// The record's versions, newest first, as stored. With `limit` none, all.
pub(crate) async fn of(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    record: Id,
    limit: u64,
) -> Result<Vec<Value>, sea_orm::DbErr> {
    let mut versions = repo
        .rows(db, &asking(resource, record, limit), 0, limit)
        .await?;
    versions.retain(|version| of_record(version, record));
    Ok(versions)
}

/// Whether a version is of this very record, whatever the column's collation.
fn of_record(version: &Value, record: Id) -> bool {
    version["record_id"] == record.to_string()
}

/// One version of the record, if it's the record's.
pub(crate) async fn find(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    record: Id,
    version: i64,
) -> Result<Option<Value>, sea_orm::DbErr> {
    let mut query = asking(resource, record, 1);
    query
        .filters
        .push(("id".into(), Filter::Equals(version.into())));
    let found = repo.rows(db, &query, 0, 1).await?;
    Ok(found.into_iter().find(|version| of_record(version, record)))
}

/// A version's snapshot, as an object.
pub(crate) fn snapshot(version: &Value) -> Map<String, Value> {
    let mut snapshot = stored(version);
    snapshot.remove(SESSION);
    snapshot
}

fn stored(version: &Value) -> Map<String, Value> {
    match &version["snapshot"] {
        Value::Object(snapshot) => snapshot.clone(),
        // Some databases hand JSON back as text.
        Value::String(text) => serde_json::from_str(text).unwrap_or_default(),
        _ => Map::new(),
    }
}

/// Whose save it is, of which record, and how many versions to keep.
pub(crate) struct Saving<'a> {
    pub resource: &'a str,
    pub record: Id,
    pub pid: &'a str,
    pub most: usize,
    /// The editing session, if the form saved by itself.
    pub session: Option<&'a str>,
}

/// Keep `snapshot` as the newest version, unless it's what the newest holds,
/// and forget the oldest beyond `most`. With no version yet and a `before`,
/// that is kept first, so the record as it was is there to go back to. What the
/// same user's autosave session saves replaces its newest version.
pub(crate) async fn keep(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    saving: Saving<'_>,
    before: Option<Map<String, Value>>,
    snapshot: Map<String, Value>,
) -> Result<(), sea_orm::DbErr> {
    use sea_orm::TransactionTrait;
    let Saving {
        resource,
        record,
        pid,
        most,
        session,
    } = saving;
    let kept = of(repo, db, resource, record, most as u64 + 1).await?;
    let add = |pid: &str, mut snapshot: Map<String, Value>| {
        // Not on the version of the record as it was, which has no user.
        if let Some(session) = session.filter(|_| !pid.is_empty()) {
            snapshot.insert(SESSION.into(), session.into());
        }
        let mut row = Map::new();
        row.insert("resource".into(), resource.into());
        row.insert("record_id".into(), record.to_string().into());
        row.insert("user_pid".into(), pid.into());
        row.insert("snapshot".into(), Value::Object(snapshot));
        row
    };
    match kept.first() {
        Some(newest) if self::snapshot(newest) == snapshot => return Ok(()),
        None => {
            if let Some(before) = before.filter(|before| *before != snapshot) {
                repo.create(db, add("", before), &Rows::All).await?;
            }
        }
        Some(newest) => {
            let theirs = stored(newest).remove(SESSION);
            let ours = newest["user_pid"] == pid
                && session.is_some_and(|session| theirs == Some(session.into()));
            if let Some(id) = repo.read_id("id", newest).filter(|_| ours) {
                repo.update(db, id, add(pid, snapshot), &Rows::All, &[])
                    .await?;
                return Ok(());
            }
        }
    }
    repo.create(db, add(pid, snapshot), &Rows::All).await?;
    // The oldest go, now that there's one more.
    let all = of(repo, db, resource, record, most as u64 + 2).await?;
    for old in all.iter().skip(most) {
        if let Some(id) = repo.read_id("id", old) {
            let transaction = db.begin().await?;
            repo.delete(&transaction, id, &Rows::All).await?;
            transaction.commit().await?;
        }
    }
    Ok(())
}

impl ActiveAdmin {
    /// `versions` needs the table of versions, and a count that makes sense.
    pub(crate) fn check_versions(&self) -> Result<()> {
        for resource in &self.resources {
            let Some(most) = resource.versions else {
                continue;
            };
            if self.versions.is_none() {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `versions` needs `ActiveAdmin::versions`",
                    resource.name
                )));
            }
            if !(1..=crate::versions::MOST).contains(&most) {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `versions` keeps from 1 to {} per record",
                    resource.name,
                    crate::versions::MOST
                )));
            }
        }
        match &self.versions {
            Some(versions) => Self::check_table(&crate::versions::TABLE, &**versions),
            None => Ok(()),
        }
    }
}
