//! Who changed what, kept in a table of the app's.

use std::{collections::HashMap, future::Future, pin::Pin};

use crate::Context;
use sea_orm::{DatabaseConnection, DbErr};
use serde_json::{json, Map, Value};

use crate::history;
use crate::id::IdKind;
use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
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

/// The default panel owns the existing unqualified history. Other mount
/// paths qualify their subjects so the same table can serve several panels.
pub(crate) fn subject(base: &str, table: String) -> String {
    if base == crate::active_admin::DEFAULT_PATH {
        table
    } else {
        use std::fmt::Write as _;
        // Routes distinguish case even when the history table's collation
        // does not. Encode the path bytes in a single case.
        let mut qualified = String::with_capacity(2 * base.len() + table.len() + 2);
        qualified.push(':');
        for byte in base.bytes() {
            write!(qualified, "{byte:02x}").expect("writing to a String");
        }
        qualified.push(':');
        qualified.push_str(&table);
        qualified
    }
}

/// Most entries shown for one record.
const SHOWN: u64 = 50;

/// Kept among an entry's changes: the editing session that autosaved them. It
/// is never handed to readers.
const SESSION: &str = "_autosave";

pub(crate) type UserName = Box<
    dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync,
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

/// Write `event` down. With an autosave `session`, an edit is folded into the
/// latest entry of the record if the same user's same session wrote it.
pub(crate) async fn record(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    mut event: Event<'_>,
    session: Option<&str>,
) -> Result<(), DbErr> {
    if let (Some(session), Some(changes)) = (session, event.changes.as_mut()) {
        let latest = stored(repo, db, event.table.clone(), event.id, 1).await?;
        let folded = latest.first().and_then(|entry| {
            let ours = entry["action"] == event.action && entry["user_pid"] == event.user_pid;
            let before = changes_of(entry).filter(|_| ours)?;
            let id = repo.read_id("id", entry)?;
            (before.get(SESSION)? == session).then_some(())?;
            Some((id, fold(before, changes)?))
        });
        if let Some((id, folded)) = folded {
            let row = Map::from_iter([("changes".to_string(), Value::Object(folded))]);
            repo.update(db, id, row, &Rows::All, &[]).await?;
            return Ok(());
        }
        changes.insert(SESSION.into(), session.into());
    }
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

/// The changes of a stored entry. Some databases hand JSON back as text.
fn changes_of(entry: &Value) -> Option<Map<String, Value>> {
    match &entry["changes"] {
        Value::Object(changes) => Some(changes.clone()),
        Value::String(text) => serde_json::from_str(text).ok(),
        _ => None,
    }
}

/// `later` on top of `entry`: each field from what it first held to what it
/// holds now, leaving out those back where they started. `None` if a field
/// doesn't start where `entry` left it, since something else changed it then.
fn fold(mut entry: Map<String, Value>, later: &Map<String, Value>) -> Option<Map<String, Value>> {
    for (key, change) in later {
        let Some(earlier) = entry.get(key) else {
            entry.insert(key.clone(), change.clone());
            continue;
        };
        // Secret values aren't kept, so there's nothing to compare.
        if earlier.is_null() || change.is_null() {
            entry.insert(key.clone(), Value::Null);
        } else if earlier[1] != change[0] {
            return None;
        } else if earlier[0] == change[1] {
            entry.remove(key);
        } else {
            let folded = json!([earlier[0], change[1]]);
            entry.insert(key.clone(), folded);
        }
    }
    Some(entry)
}

/// Entries as they're read: without the session they were autosaved in.
fn read(mut entries: Vec<Value>) -> Vec<Value> {
    for entry in &mut entries {
        if let Some(mut changes) = changes_of(entry) {
            if changes.remove(SESSION).is_some() {
                entry["changes"] = changes.into();
            }
        }
    }
    entries
}

/// The latest entries about a record, newest first.
pub(crate) async fn of(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    table: String,
    id: Id,
) -> Result<Vec<Value>, DbErr> {
    Ok(read(stored(repo, db, table, id, SHOWN).await?))
}

async fn stored(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    table: String,
    record: Id,
    limit: u64,
) -> Result<Vec<Value>, DbErr> {
    let id: sea_orm::Value = if repo.is_text("subject_id") {
        record.to_string().into()
    } else {
        record.into()
    };
    let query = Query {
        page: 1,
        per_page: limit,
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
    let mut entries = repo.rows(db, &query, 0, limit).await?;
    entries.retain(|entry| about(entry, record));
    Ok(entries)
}

/// Whether an entry is about this very record. A column whose collation
/// ignores case also finds `a` when asked for `A`.
fn about(entry: &Value, record: Id) -> bool {
    record
        .as_str()
        .is_none_or(|text| entry["subject_id"] == text)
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
    Ok(read(repo.rows(db, &query, offset, limit).await?))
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
    Ok(read(repo.rows(db, &query, 0, limit).await?))
}

/// One event about this record, if there is such.
pub(crate) async fn find(
    repo: &dyn Repo,
    db: &DatabaseConnection,
    table: String,
    record: Id,
    event: i64,
) -> Result<Option<Value>, DbErr> {
    let subject: sea_orm::Value = if repo.is_text("subject_id") {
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
            ("subject_id".into(), Filter::Equals(subject)),
        ],
        scope: None,
        rows: Rows::All,
    };
    let found = read(repo.rows(db, &query, 0, 1).await?);
    Ok(found.into_iter().find(|entry| about(entry, record)))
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
    panel_path: Option<String>,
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
            panel_path: None,
            id: id.into(),
            action: action.to_string(),
            user_pid: String::new(),
            changes: Map::new(),
        }
    }

    /// Record this change for a panel mounted outside the default `/admin`.
    pub fn panel_path(mut self, path: &str) -> Self {
        self.panel_path = Some(path.into());
        self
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
    /// [`ActiveAdmin::history`](crate::ActiveAdmin::history).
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
        let path = self
            .panel_path
            .as_deref()
            .unwrap_or(crate::active_admin::DEFAULT_PATH);
        let base = path.strip_suffix('/').unwrap_or(path);
        if path.is_empty() || !crate::active_admin::valid_base(base) {
            return Err(DbErr::Custom(format!(
                "invalid history panel path {path:?}"
            )));
        }
        let repo = crate::repo::SeaRepo::<E, A>::new();
        let event = Event {
            table: subject(base, self.table),
            id: self.id,
            action: &self.action,
            user_pid: &self.user_pid,
            changes: (!self.changes.is_empty()).then_some(self.changes),
        };
        record(&repo, db, event, None).await
    }
}

/// What to call each of these users, for those the app can name.
pub(crate) async fn names(
    ctx: &Context,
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

impl ActiveAdmin {
    /// The recent-actions card needs history, and a UUID or string id needs room
    /// in it.
    pub(crate) fn check_history(&self) -> Result<()> {
        if self.history.is_none() {
            for (set, what) in [
                (self.declares_audit_log(), "audit_log"),
                (self.keep_deleted_values, "keep_deleted_values"),
            ] {
                if set {
                    return Err(Error::Message(format!(
                        "admin `{what}` needs `ActiveAdmin::history`"
                    )));
                }
            }
        }
        let Some(history) = &self.history else {
            if self
                .cards
                .iter()
                .any(|card| matches!(card.source, crate::card::Source::RecentActions))
            {
                return Err(Error::Message(
                    "admin card `recent_actions` needs `ActiveAdmin::history`".into(),
                ));
            }
            return Ok(());
        };
        Self::check_table(&history::TABLE, &**history)?;
        let worded = self.resources.iter().find(|r| r.id_kind() != IdKind::Int);
        if let Some(resource) = worded.filter(|_| !history.is_text("subject_id")) {
            return Err(Error::Message(format!(
                "admin history: `subject_id` must be a string column to hold the UUIDs or \
                 string ids of `{}`",
                resource.name
            )));
        }
        Ok(())
    }
}
