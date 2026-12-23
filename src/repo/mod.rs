//! CRUD over any SeaORM entity, speaking JSON, so the HTTP layer doesn't need
//! to know the concrete types.

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, SelectStatement, SimpleExpr, SubQueryStatement},
    ColumnType, Condition, DatabaseBackend, DatabaseConnection, DatabaseTransaction, DbErr,
    TransactionTrait,
};
use serde_json::{Map, Value};

use crate::{id::IdKind, resource::HiddenValue, Action, Id, Rows, Summary};

#[derive(Clone)]
pub(crate) struct Query {
    pub page: u64,
    pub per_page: u64,
    /// Text to look for, and the columns to look in.
    pub search: Option<(String, Vec<String>)>,
    /// Columns to order by, and whether each descends.
    pub sort: Vec<(String, bool)>,
    /// Orders resolved to expressions, including correlated subqueries.
    pub order_values: HashMap<String, SimpleExpr>,
    /// Only rows where every one of these columns passes.
    pub filters: Vec<(String, Filter)>,
    /// A further condition every row must meet.
    pub scope: Option<Condition>,
    /// Also a match for the text searched, though no column of the table holds
    /// it, such as one of another record.
    pub search_also: Vec<Condition>,
    /// What the user may reach at all.
    pub rows: Rows,
    /// The column behind each key that shows another, for sorting and filtering.
    pub columns: std::collections::HashMap<String, String>,
}

pub(crate) fn subquery_value(query: SelectStatement) -> SimpleExpr {
    Expr::SubQuery(None, Box::new(SubQueryStatement::SelectStatement(query)))
}

impl Query {
    /// The column `key` stands for.
    fn column<'a>(&'a self, key: &'a str) -> &'a str {
        self.columns.get(key).map_or(key, String::as_str)
    }
}

/// How an update went.
pub(crate) enum Written {
    Saved(Value),
    /// No such row, as far as the user can tell.
    NotFound,
    /// It would have left the rows the user may reach, so nothing was saved.
    Outside,
    /// The row isn't the version the change was made to.
    Stale,
}

/// What a filtered column has to satisfy.
#[derive(Clone)]
pub(crate) enum Filter {
    Equals(sea_orm::Value),
    /// Equal to any of these.
    In(Vec<sea_orm::Value>),
    /// This text somewhere in it, whatever the case.
    Contains(String),
    /// At least this, written the way the column's JSON is.
    From(Value),
    /// At most this.
    To(Value),
    /// Candidates for a calendar range. The caller checks exact overlap after projection.
    Calendar {
        end: Option<String>,
        from: chrono::NaiveDate,
        to: chrono::NaiveDate,
    },
    /// Whether there is a value in it at all.
    Present(bool),
    /// The app's own condition; the filter's name isn't a column.
    Matches(Condition),
}

#[async_trait]
pub(crate) trait Repo: Send + Sync {
    /// `None` when the entity has no such column, else whether it's nullable.
    fn nullable(&self, column: &str) -> Option<bool>;
    fn column_type(&self, column: &str) -> Option<ColumnType>;
    fn columns(&self) -> Vec<(String, ColumnType)>;
    fn table(&self) -> String;
    fn schema(&self) -> Option<String> {
        None
    }
    fn custom(&self) -> bool {
        false
    }
    /// The columns of a composite key; empty for a table keyed by `id`.
    fn key_columns(&self) -> &[String] {
        &[]
    }
    /// The same table with its records keyed by these columns, or `None` for a
    /// source that has no such thing. Rows then carry a made `id`.
    fn keyed(&self, _columns: Vec<String>) -> Option<Arc<dyn Repo>> {
        None
    }
    /// The columns of the entity's own primary key.
    fn primary_key(&self) -> Vec<String> {
        Vec::new()
    }
    /// Whether `id` is written the way the id of a record here would be.
    fn names_record(&self, _id: Id) -> bool {
        true
    }
    /// The rows with any of these ids.
    fn ids_condition(&self, ids: &[Id]) -> Condition {
        let id = Expr::col((Alias::new(self.table()), Alias::new("id")));
        Condition::all().add(id.is_in(ids.iter().map(|id| sea_orm::Value::from(*id))))
    }
    fn supports(&self, _action: Action) -> bool {
        true
    }
    fn check_source(&self) -> Result<(), String> {
        Ok(())
    }
    /// The smallest and largest value of an integer column, else `None`.
    fn integer_range(&self, column: &str) -> Option<(i128, i128)> {
        Some(match self.column_type(column)? {
            ColumnType::TinyInteger => (i8::MIN.into(), i8::MAX.into()),
            ColumnType::SmallInteger => (i16::MIN.into(), i16::MAX.into()),
            ColumnType::Integer => (i32::MIN.into(), i32::MAX.into()),
            ColumnType::BigInteger => (i64::MIN.into(), i64::MAX.into()),
            ColumnType::TinyUnsigned => (0, u8::MAX.into()),
            ColumnType::SmallUnsigned => (0, u16::MAX.into()),
            ColumnType::Unsigned => (0, u32::MAX.into()),
            ColumnType::BigUnsigned => (0, u64::MAX.into()),
            _ => return None,
        })
    }
    fn is_uuid(&self, column: &str) -> bool {
        matches!(self.column_type(column), Some(ColumnType::Uuid))
    }
    /// What kind of id `column` holds, if it can hold one.
    fn id_kind(&self, column: &str) -> Option<IdKind> {
        IdKind::of(&self.column_type(column)?)
    }
    /// `value` as the id `column` would hold.
    fn id_as(&self, column: &str, value: &Value) -> Option<Id> {
        self.id_kind(column)?.read(value)
    }
    /// The id in `column` of a row of this table.
    fn read_id(&self, column: &str, row: &Value) -> Option<Id> {
        self.id_kind(column)?.read(&row[column])
    }
    fn hidden_value(&self, column: &str) -> Option<HiddenValue> {
        if self.integer_range(column).is_some() {
            return Some(HiddenValue::Integer);
        }
        match self.column_type(column)? {
            ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text => {
                Some(HiddenValue::Text)
            }
            ColumnType::Boolean => Some(HiddenValue::Boolean),
            ColumnType::Uuid => Some(HiddenValue::Uuid),
            _ => None,
        }
    }
    fn is_text(&self, column: &str) -> bool {
        matches!(
            self.column_type(column),
            Some(ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text)
        )
    }
    fn is_time(&self, column: &str) -> bool {
        matches!(self.column_type(column), Some(ColumnType::Time))
    }
    fn is_json(&self, column: &str) -> bool {
        matches!(
            self.column_type(column),
            Some(ColumnType::Json | ColumnType::JsonBinary)
        )
    }
    fn is_float(&self, column: &str) -> bool {
        matches!(
            self.column_type(column),
            Some(ColumnType::Float | ColumnType::Double)
        )
    }
    fn is_numeric(&self, column: &str) -> bool {
        self.integer_range(column).is_some()
            || self.is_float(column)
            || matches!(self.column_type(column), Some(ColumnType::Decimal(_)))
    }
    fn groups_as_text(&self, column: &str) -> bool {
        self.is_text(column) || matches!(self.column_type(column), Some(ColumnType::Enum { .. }))
    }
    async fn summaries(
        &self,
        _db: &DatabaseConnection,
        _query: &Query,
        _fields: &[(&str, Summary)],
        _ids: Option<&[Id]>,
    ) -> Result<Vec<Value>, DbErr> {
        no_sql_backend()
    }
    /// The most frequent values, counted over all the rows of the list.
    async fn distribution(
        &self,
        _db: &DatabaseConnection,
        _query: &Query,
        _key: &str,
        _limit: u64,
    ) -> Result<Vec<(Option<String>, i64)>, DbErr> {
        no_sql_backend()
    }
    /// For each of `ids` that rows among `rows` point at through `key`, how
    /// many do, or what their `sum` column adds up to.
    async fn tally(
        &self,
        _db: &DatabaseConnection,
        _key: &str,
        _sum: Option<&str>,
        _ids: Vec<Id>,
        _rows: &Rows,
    ) -> Result<Vec<(Id, Value)>, DbErr> {
        no_sql_backend()
    }
    /// The same figure as a subquery for each row of `table`, to order it by.
    fn tally_of(
        &self,
        _backend: DatabaseBackend,
        _key: &str,
        _sum: Option<&str>,
        _table: &str,
        _rows: &Rows,
    ) -> Result<SelectStatement, DbErr> {
        no_sql_backend()
    }
    /// For a timestamp column, whether it keeps a time zone; else `None`.
    fn time_zoned(&self, column: &str) -> Option<bool> {
        match self.column_type(column)? {
            ColumnType::TimestampWithTimeZone => Some(true),
            ColumnType::DateTime | ColumnType::Timestamp => Some(false),
            _ => None,
        }
    }
    /// `column` of the row among `rows` that `key` of a row of `table` points
    /// at, as a subquery for each row of `table`: to order it by.
    fn column_of(
        &self,
        _column: &str,
        _key: &str,
        _table: &str,
        _rows: &Rows,
    ) -> Result<SelectStatement, DbErr> {
        no_sql_backend()
    }
    /// The ids of the rows among `rows` whose `column` passes `filter`, as a
    /// subquery: to find the rows of another table that point at them.
    fn ids_where(
        &self,
        _backend: DatabaseBackend,
        _column: &str,
        _filter: &Filter,
        _rows: &Rows,
    ) -> Result<SelectStatement, DbErr> {
        no_sql_backend()
    }
    /// How many rows `query` asks for, over all its pages.
    async fn count(&self, db: &DatabaseConnection, query: &Query) -> Result<u64, DbErr>;
    /// Up to `limit` of the rows `query` asks for, in its order, from
    /// `offset`. Unlike [`Repo::list`], nothing is counted.
    async fn rows(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        offset: u64,
        limit: u64,
    ) -> Result<Vec<Value>, DbErr>;
    /// Up to `limit` of the rows next to `from`, or the first ones, each with
    /// the values that place it in the order. They come in the direction
    /// walked: backwards, the nearest first.
    async fn seek(
        &self,
        _db: &DatabaseConnection,
        _query: &Query,
        _from: Option<&Keyset>,
        _limit: u64,
    ) -> Result<Vec<(Value, Vec<Option<String>>)>, DbErr> {
        no_sql_backend()
    }
    /// The page `query` asks for, and how many rows there are in all.
    async fn list(
        &self,
        db: &DatabaseConnection,
        query: &Query,
    ) -> Result<(Vec<Value>, u64), DbErr>;
    async fn find(
        &self,
        db: &DatabaseConnection,
        id: Id,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr>;
    /// Rows with these ids, or the newest `limit` rows when `ids` is `None`.
    async fn pick(
        &self,
        db: &DatabaseConnection,
        ids: Option<Vec<Id>>,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr>;
    /// The newest `limit` rows with `text` somewhere in `column`, or whose id
    /// is one of `typed`.
    async fn matching(
        &self,
        db: &DatabaseConnection,
        column: &str,
        text: &str,
        typed: &[Id],
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr>;
    /// Whether a row, other than `except`, holds all of these values.
    async fn exists(
        &self,
        _db: &DatabaseConnection,
        _values: Map<String, Value>,
        _except: Option<Id>,
    ) -> Result<bool, DbErr> {
        no_sql_backend()
    }
    /// How many rows have `column` equal to `value`.
    async fn count_where(
        &self,
        _db: &DatabaseConnection,
        _column: &str,
        _value: sea_orm::Value,
    ) -> Result<u64, DbErr> {
        no_sql_backend()
    }
    /// How many rows have `text` somewhere in `column`.
    async fn count_containing(
        &self,
        _db: &DatabaseConnection,
        _column: &str,
        _text: &str,
    ) -> Result<u64, DbErr> {
        no_sql_backend()
    }
    /// `None` if the new row would be outside `rows`, in which case it isn't
    /// saved.
    async fn create(
        &self,
        db: &DatabaseConnection,
        input: Map<String, Value>,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        let transaction = db.begin().await?;
        let saved = self.create_in(&transaction, input, rows).await?;
        if saved.is_some() {
            transaction.commit().await?;
        } else {
            transaction.rollback().await?;
        }
        Ok(saved)
    }
    /// Insert within a caller's transaction. A refused row requires rollback.
    async fn create_in(
        &self,
        _transaction: &DatabaseTransaction,
        _input: Map<String, Value>,
        _rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        no_sql_backend()
    }
    /// Save only if every column in `expected` still holds the given value.
    async fn update(
        &self,
        db: &DatabaseConnection,
        id: Id,
        input: Map<String, Value>,
        rows: &Rows,
        expected: &[(String, Value)],
    ) -> Result<Written, DbErr> {
        let transaction = db.begin().await?;
        let written = self
            .update_in(&transaction, id, input, rows, expected)
            .await?;
        if matches!(written, Written::Saved(_)) {
            transaction.commit().await?;
        } else {
            transaction.rollback().await?;
        }
        Ok(written)
    }
    /// [`Repo::update`] inside a transaction of the caller's, so that several
    /// rows can be saved together. Anything but [`Written::Saved`] leaves the
    /// transaction not to be committed: the row may already be changed in it.
    async fn update_in(
        &self,
        _transaction: &DatabaseTransaction,
        _id: Id,
        _input: Map<String, Value>,
        _rows: &Rows,
        _expected: &[(String, Value)],
    ) -> Result<Written, DbErr> {
        no_sql_backend()
    }
    /// What `column` of each of these rows points at, whoever may see them,
    /// holding the rows until the transaction ends if `lock`.
    async fn parents(
        &self,
        _db: &DatabaseTransaction,
        _column: &str,
        _ids: Vec<Id>,
        _lock: bool,
    ) -> Result<Vec<(Id, Option<Id>)>, DbErr> {
        no_sql_backend()
    }
    /// In a transaction, so what's removed along with the row comes back if
    /// the database refuses.
    async fn delete(
        &self,
        _db: &DatabaseTransaction,
        _id: Id,
        _rows: &Rows,
    ) -> Result<bool, DbErr> {
        no_sql_backend()
    }
    async fn delete_source(&self, _id: Id, _rows: &Rows) -> Result<bool, DbErr> {
        no_sql_backend()
    }
}

fn no_sql_backend<T>() -> Result<T, DbErr> {
    Err(DbErr::Custom(
        "operation is unavailable for this repository".into(),
    ))
}

/// What changed when replacing the target IDs of a many-to-many.
pub(crate) struct LinkChanges {
    pub(crate) added: Vec<Id>,
    pub(crate) removed: Vec<Id>,
}

/// The join table of a many-to-many: each row ties an `owner` id to an `other` id.
#[async_trait]
pub(crate) trait Links: Send + Sync {
    /// Whether the join table has both columns.
    fn has_columns(&self) -> bool;
    /// The join columns reserved for the two record IDs.
    fn keys(&self) -> (&str, &str);
    /// A subquery selecting the target IDs linked to this owner.
    fn linked_ids(&self, owner: Id) -> Result<SelectStatement, DbErr>;
    /// A subquery selecting owners linked to any of these targets.
    fn owners_linked_to(&self, targets: &[Id]) -> Result<SelectStatement, DbErr>;
    /// Join rows for one page of target IDs, keyed by the linked target.
    async fn attributes(
        &self,
        db: &DatabaseConnection,
        owner: Id,
        targets: &[Id],
    ) -> Result<HashMap<Id, Value>, DbErr>;
    /// Insert one link with its declared attributes.
    async fn attach(
        &self,
        db: &DatabaseTransaction,
        owner: Id,
        target: Id,
        input: Map<String, Value>,
    ) -> Result<(), DbErr>;
    /// Update only the supplied attributes on an existing link.
    async fn edit(
        &self,
        db: &DatabaseTransaction,
        owner: Id,
        target: Id,
        input: Map<String, Value>,
    ) -> Result<bool, DbErr>;
    /// Remove a link without deleting either record.
    async fn detach(&self, db: &DatabaseTransaction, owner: Id, target: Id) -> Result<bool, DbErr>;
    /// The `(owner, other)` pairs of these owners.
    async fn of(&self, db: &DatabaseConnection, owners: &[Id]) -> Result<Vec<(Id, Id)>, DbErr>;
    /// Make `owner` linked to exactly `others`.
    async fn set(&self, db: &DatabaseConnection, owner: Id, others: &[Id]) -> Result<(), DbErr> {
        let transaction = db.begin().await?;
        self.set_in(&transaction, owner, others).await?;
        transaction.commit().await
    }
    async fn set_in(
        &self,
        db: &DatabaseTransaction,
        owner: Id,
        others: &[Id],
    ) -> Result<LinkChanges, DbErr>;
    /// Remove every link `owner` holds.
    async fn clear(&self, db: &DatabaseTransaction, owner: Id) -> Result<(), DbErr>;
    /// How many rows link to `other`.
    async fn count_to(&self, db: &DatabaseConnection, other: Id) -> Result<u64, DbErr>;
}

mod dialect;
mod keyset;
mod sea;
mod source;
mod table;

pub(crate) use dialect::{exactly, UNREADABLE};
pub(crate) use keyset::{keyable, Keyset};
pub(crate) use sea::{SeaLinks, SeaRepo};
pub(crate) use source::{ArrayRepo, SourceRepo, SOURCE_UNAVAILABLE};
pub use source::{CustomRepo, SourceColumn, SourcePage, SourcePredicate, SourceQuery};
pub(crate) use table::{Holds, TableSpec};
