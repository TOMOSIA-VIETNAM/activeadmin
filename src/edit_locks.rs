//! Who is editing a record, kept in a table of the app's: a lock a user takes
//! on opening the form, keeps while it stays open, and loses when it's closed
//! or goes quiet for longer than the resource's time.

use std::{collections::HashMap, time::Duration};

use crate::Context;
use sea_orm::{
    entity::prelude::{ChronoUtc, DateTimeUtc},
    DatabaseConnection, SqlErr,
};
use serde_json::{Map, Value};

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{
    history::UserName,
    repo::{Filter, Holds, Query, Repo, TableSpec, Written},
    Id, Rows,
};

/// The table this feature keeps its records in.
pub(crate) const TABLE: TableSpec = TableSpec {
    what: "admin locks",
    columns: &[
        ("resource", Holds::Text),
        ("record_id", Holds::Text),
        ("owner_pid", Holds::Text),
        ("expires_at", Holds::Zoned),
    ],
};

/// Shortest and longest time a lock may be kept without a sign of life.
pub(crate) const SHORTEST: Duration = Duration::from_secs(10);
pub(crate) const LONGEST: Duration = Duration::from_secs(24 * 60 * 60);

/// How a try at taking the lock went.
pub(crate) enum Taken {
    /// It's theirs now, or it already was.
    Yours,
    /// Someone else has it, who they are by `pid`.
    Held(String),
}

fn asking(filters: Vec<(String, Filter)>, limit: u64) -> Query {
    Query {
        page: 1,
        per_page: limit,
        search: None,
        sort: vec![("id".to_string(), false)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters,
        scope: None,
        rows: Rows::All,
    }
}

fn alive(lock: &Value, now: DateTimeUtc) -> bool {
    lock["expires_at"]
        .as_str()
        .and_then(|at| at.parse::<DateTimeUtc>().ok())
        .is_some_and(|at| at > now)
}

/// Every lock row there is for the record, live or not.
async fn rows_of(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    record: Id,
) -> Result<Vec<Value>, sea_orm::DbErr> {
    let query = asking(
        vec![
            ("resource".into(), Filter::Equals(resource.into())),
            (
                "record_id".into(),
                Filter::Equals(record.to_string().into()),
            ),
        ],
        20,
    );
    let mut locks = repo.rows(db, &query, 0, 20).await?;
    // Whatever the column's collation, only this very record's.
    let asked = record.to_string();
    locks.retain(|lock| lock["record_id"] == asked);
    Ok(locks)
}

/// The `pid` of whoever holds the record, if anyone does.
pub(crate) async fn holder(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    record: Id,
) -> Result<Option<String>, sea_orm::DbErr> {
    let now = ChronoUtc::now();
    Ok(rows_of(repo, db, resource, record)
        .await?
        .iter()
        .find(|lock| alive(lock, now))
        .and_then(|lock| lock["owner_pid"].as_str().map(String::from)))
}

/// Take the lock on `record` for `pid`, or keep it. Someone else's live lock
/// is only taken with `force`.
pub(crate) async fn take(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    record: Id,
    pid: &str,
    time: Duration,
    force: bool,
) -> Result<Taken, sea_orm::DbErr> {
    let mut force = force;
    // Again when someone else wrote the lock between reading and writing it:
    // what they wrote then decides.
    for _ in 0..3 {
        let now = ChronoUtc::now();
        let rows = rows_of(repo, db, resource, record).await?;
        let held = rows
            .iter()
            .find(|lock| alive(lock, now) && lock["owner_pid"] != pid);
        if let Some(lock) = held.filter(|_| !force) {
            let owner = lock["owner_pid"].as_str().unwrap_or_default();
            return Ok(Taken::Held(owner.to_string()));
        }
        let until =
            now + chrono::Duration::from_std(time).unwrap_or_else(|_| chrono::Duration::days(1));
        let mut values = Map::new();
        values.insert("owner_pid".into(), pid.into());
        values.insert("expires_at".into(), until.to_rfc3339().into());
        // One row per record: reuse any there is, mine, taken over or lapsed.
        let reused = rows
            .first()
            .and_then(|lock| Some((repo.read_id("id", lock)?, lock)));
        match reused {
            Some((id, lock)) => {
                let as_read = ["owner_pid", "expires_at"]
                    .map(|column| (column.to_string(), lock[column].clone()));
                if matches!(
                    repo.update(db, id, values, &Rows::All, &as_read).await?,
                    Written::Saved(_)
                ) {
                    return Ok(Taken::Yours);
                }
            }
            None => {
                values.insert("resource".into(), resource.into());
                values.insert("record_id".into(), record.to_string().into());
                match repo.create(db, values, &Rows::All).await {
                    Ok(_) => return Ok(Taken::Yours),
                    // The table's unique index: someone else made the row first.
                    Err(error)
                        if matches!(
                            error.sql_err(),
                            Some(SqlErr::UniqueConstraintViolation(_))
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        force = false;
    }
    Err(sea_orm::DbErr::Custom(
        "the lock couldn't be updated".into(),
    ))
}

/// Let go of `pid`'s lock on `record`.
pub(crate) async fn release(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    record: Id,
    pid: &str,
) -> Result<(), sea_orm::DbErr> {
    for lock in rows_of(repo, db, resource, record).await? {
        if lock["owner_pid"] != pid {
            continue;
        }
        // Not deleted: it's reused by whoever takes the record next.
        let mut values = Map::new();
        values.insert("expires_at".into(), ChronoUtc::now().to_rfc3339().into());
        if let Some(id) = repo.read_id("id", &lock) {
            // Unless it has been taken over since it was read.
            let mine = [("owner_pid".to_string(), lock["owner_pid"].clone())];
            repo.update(db, id, values, &Rows::All, &mine).await?;
        }
    }
    Ok(())
}

/// For each of `records` that someone has a live lock on, who has it (`pid`).
pub(crate) async fn held_among(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    resource: &str,
    records: &[Id],
) -> Result<HashMap<String, String>, sea_orm::DbErr> {
    let mut held = HashMap::new();
    if records.is_empty() {
        return Ok(held);
    }
    let ids: Vec<sea_orm::Value> = records.iter().map(|id| id.to_string().into()).collect();
    let query = asking(
        vec![
            ("resource".into(), Filter::Equals(resource.into())),
            ("record_id".into(), Filter::In(ids)),
        ],
        records.len() as u64 * 2,
    );
    let now = ChronoUtc::now();
    for lock in repo.rows(db, &query, 0, records.len() as u64 * 2).await? {
        if let (true, Some(record), Some(owner)) = (
            alive(&lock, now),
            lock["record_id"].as_str(),
            lock["owner_pid"].as_str(),
        ) {
            held.insert(record.to_string(), owner.to_string());
        }
    }
    Ok(held)
}

/// What to call `pid`: the app's name for them, else the `pid` itself.
pub(crate) async fn name_of(ctx: &Context, user_name: Option<&UserName>, pid: &str) -> String {
    match user_name {
        Some(name) => name(ctx.clone(), pid.to_string())
            .await
            .unwrap_or_else(|| pid.to_string()),
        None => pid.to_string(),
    }
}

impl ActiveAdmin {
    /// `lockable` needs the table of locks, and a time that makes sense.
    pub(crate) fn check_edit_locks(&self) -> Result<()> {
        use crate::edit_locks::{LONGEST, SHORTEST};
        for resource in &self.resources {
            let Some(time) = resource.lockable else {
                continue;
            };
            if self.edit_locks.is_none() {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `lockable` needs `ActiveAdmin::locks`",
                    resource.name
                )));
            }
            if !(SHORTEST..=LONGEST).contains(&time) {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `lockable` takes from 10 seconds to a day",
                    resource.name
                )));
            }
        }
        match &self.edit_locks {
            Some(locks) => Self::check_table(&crate::edit_locks::TABLE, &**locks),
            None => Ok(()),
        }
    }
}
