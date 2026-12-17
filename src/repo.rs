//! CRUD over any SeaORM entity, speaking JSON, so the HTTP layer doesn't need
//! to know the concrete types.

use std::{collections::HashMap, marker::PhantomData, str::FromStr};

use async_trait::async_trait;
use sea_orm::{
    sea_query::{
        Alias, Expr, ExprTrait, Func, LikeExpr, SelectStatement, SimpleExpr, SubQueryStatement,
    },
    ActiveModelBehavior, ActiveModelTrait, ActiveValue, ColumnTrait, ColumnType, Condition,
    ConnectionTrait, DatabaseBackend, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait,
    IntoActiveModel, Iterable, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
    QueryTrait, Select, TransactionTrait, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

use crate::{resource::HiddenValue, Id, Rows, Summary};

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
    /// The smallest and largest value of an integer column, else `None`.
    fn integer_range(&self, column: &str) -> Option<(i128, i128)>;
    /// Whether `column` holds UUIDs.
    fn is_uuid(&self, column: &str) -> bool;
    fn hidden_value(&self, column: &str) -> Option<HiddenValue>;
    fn is_text(&self, column: &str) -> bool;
    /// Whether `column` holds a time of day.
    fn is_time(&self, column: &str) -> bool;
    /// Whether `column` holds JSON.
    fn is_json(&self, column: &str) -> bool;
    /// Whether `column` holds floating point numbers.
    fn is_float(&self, column: &str) -> bool;
    /// Whether the database column holds a number suitable for aggregate queries.
    fn is_numeric(&self, column: &str) -> bool;
    fn groups_as_text(&self, column: &str) -> bool;
    async fn summaries(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        fields: &[(&str, Summary)],
        ids: Option<&[Id]>,
    ) -> Result<Vec<Value>, DbErr>;
    /// The most frequent values, counted over all the rows of the list.
    async fn distribution(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        key: &str,
        limit: u64,
    ) -> Result<Vec<(Option<String>, i64)>, DbErr>;
    /// For each of `ids` that rows among `rows` point at through `key`, how
    /// many do, or what their `sum` column adds up to.
    async fn tally(
        &self,
        db: &DatabaseConnection,
        key: &str,
        sum: Option<&str>,
        ids: Vec<Id>,
        rows: &Rows,
    ) -> Result<Vec<(Id, Value)>, DbErr>;
    /// The same figure as a subquery for each row of `table`, to order it by.
    fn tally_of(
        &self,
        backend: DatabaseBackend,
        key: &str,
        sum: Option<&str>,
        table: &str,
        rows: &Rows,
    ) -> Result<SelectStatement, DbErr>;
    /// For a timestamp column, whether it keeps a time zone; else `None`.
    fn time_zoned(&self, column: &str) -> Option<bool>;
    /// `column` of the row among `rows` that `key` of a row of `table` points
    /// at, as a subquery for each row of `table`: to order it by.
    fn column_of(
        &self,
        column: &str,
        key: &str,
        table: &str,
        rows: &Rows,
    ) -> Result<SelectStatement, DbErr>;
    /// The ids of the rows among `rows` whose `column` passes `filter`, as a
    /// subquery: to find the rows of another table that point at them.
    fn ids_where(
        &self,
        backend: DatabaseBackend,
        column: &str,
        filter: &Filter,
        rows: &Rows,
    ) -> Result<SelectStatement, DbErr>;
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
    /// it is.
    async fn matching(
        &self,
        db: &DatabaseConnection,
        column: &str,
        text: &str,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr>;
    /// Whether a row, other than `except`, holds all of these values.
    async fn exists(
        &self,
        db: &DatabaseConnection,
        values: Map<String, Value>,
        except: Option<Id>,
    ) -> Result<bool, DbErr>;
    /// How many rows have `column` equal to `value`.
    async fn count_where(
        &self,
        db: &DatabaseConnection,
        column: &str,
        value: sea_orm::Value,
    ) -> Result<u64, DbErr>;
    /// How many rows have `text` somewhere in `column`.
    async fn count_containing(
        &self,
        db: &DatabaseConnection,
        column: &str,
        text: &str,
    ) -> Result<u64, DbErr>;
    /// `None` if the new row would be outside `rows`, in which case it isn't
    /// saved.
    async fn create(
        &self,
        db: &DatabaseConnection,
        input: Map<String, Value>,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr>;
    /// With `expected`, a column and what it must still hold, nothing is
    /// saved if it holds something else.
    async fn update(
        &self,
        db: &DatabaseConnection,
        id: Id,
        input: Map<String, Value>,
        rows: &Rows,
        expected: Option<(&str, &Value)>,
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
        transaction: &DatabaseTransaction,
        id: Id,
        input: Map<String, Value>,
        rows: &Rows,
        expected: Option<(&str, &Value)>,
    ) -> Result<Written, DbErr>;
    /// In a transaction, so what's removed along with the row comes back if
    /// the database refuses.
    async fn delete(&self, db: &DatabaseTransaction, id: Id, rows: &Rows) -> Result<bool, DbErr>;
}

pub(crate) struct SeaRepo<E, A>(pub PhantomData<fn() -> (E, A)>);

fn to_json<M: Serialize>(model: &M) -> Result<Value, DbErr> {
    serde_json::to_value(model).map_err(|e| DbErr::Json(e.to_string()))
}

fn column<E: EntityTrait>(name: &str) -> Result<E::Column, DbErr>
where
    E::Column: FromStr,
{
    E::Column::from_str(name).map_err(|_| DbErr::Custom(format!("unknown column `{name}`")))
}

/// Only the rows of `select` that are among `rows`.
fn within<E: EntityTrait>(select: Select<E>, rows: &Rows) -> Select<E> {
    match rows {
        Rows::All => select,
        Rows::None => select.filter(Expr::val(1).eq(0)),
        Rows::Where(condition) => select.filter(condition.clone()),
    }
}

/// The row with this id, if it's among `rows`.
async fn one<E, C>(db: &C, id: Id, rows: &Rows) -> Result<Option<E::Model>, DbErr>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Send + Sync,
    C: ConnectionTrait,
{
    let select = E::find().filter(column::<E>("id")?.eq(id));
    within(select, rows).one(db).await
}

fn is_uuid_column<E: EntityTrait>(name: &str) -> bool
where
    E::Column: FromStr,
{
    E::Column::from_str(name).is_ok_and(|c| matches!(c.def().get_column_type(), ColumnType::Uuid))
}

/// The type a database casts to for a whole number.
fn integer(backend: DatabaseBackend) -> &'static str {
    match backend {
        DatabaseBackend::Postgres => "bigint",
        DatabaseBackend::MySql => "signed",
        _ => "integer",
    }
}

fn float_type(backend: DatabaseBackend) -> &'static str {
    match backend {
        DatabaseBackend::Postgres => "double precision",
        DatabaseBackend::MySql => "double",
        _ => "real",
    }
}

/// How many rows, or `sum` added up, as one type whatever the column's.
fn total<E: EntityTrait>(
    backend: DatabaseBackend,
    sum: Option<&str>,
    float: bool,
) -> Result<Expr, DbErr>
where
    E::Column: FromStr,
{
    let figure: Expr = match sum {
        None => Func::count(Expr::col(column::<E>("id")?.as_column_ref())).into(),
        Some(name) => {
            let sum = Func::sum(Expr::col(column::<E>(name)?.as_column_ref()));
            Func::coalesce([sum.into(), Expr::val(0)]).into()
        }
    };
    let kind = if float {
        float_type(backend)
    } else {
        integer(backend)
    };
    Ok(figure.cast_as(Alias::new(kind)))
}

/// The column that tells which rows are newest. Random UUIDs don't.
fn age<E: EntityTrait>() -> Result<E::Column, DbErr>
where
    E::Column: FromStr,
{
    match E::Column::from_str("created_at") {
        Ok(created) if is_uuid_column::<E>("id") => Ok(created),
        _ => column::<E>("id"),
    }
}

/// `column` has `text` somewhere in it, whatever the case. SQLite only
/// ignores case for unaccented letters.
fn holds<C: ColumnTrait>(backend: DatabaseBackend, column: C, text: &str) -> Expr {
    // `%` and `_` mean themselves, not "anything".
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let mut pattern = format!("%{escaped}%");
    let mut value = Expr::col(column.as_column_ref());
    // A number or the like is searched as it's written.
    if !matches!(
        column.def().get_column_type(),
        ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text
    ) {
        value = value.cast_as(Alias::new("text"));
    }
    // Postgres's `LIKE` minds the case. SQLite's doesn't, and its `lower` would
    // leave accented letters behind, so only Postgres is lowered.
    if backend == DatabaseBackend::Postgres {
        value = Func::lower(value).into();
        pattern = pattern.to_lowercase();
    }
    value.like(LikeExpr::new(pattern).escape('\\'))
}

/// Convert submitted JSON into column values, for the submitted columns only.
fn values<E, A>(
    mut input: Map<String, Value>,
    before: Option<Value>,
) -> Result<Vec<(E::Column, sea_orm::Value)>, DbErr>
where
    E: EntityTrait,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A>,
    A: ActiveModelTrait<Entity = E> + TryIntoModel<E::Model>,
{
    let submitted: Vec<E::Column> = E::Column::iter()
        .filter(|c| input.contains_key(c.json_key()))
        .collect();
    // A partial update uses the current model's JSON for untouched columns.
    // The active model's fallback values do not always deserialize as model enums.
    if let Some(Value::Object(mut stored)) = before {
        stored.append(&mut input);
        input = stored;
    }
    // `from_json` fills absent columns with defaults, but its default for a
    // date or time doesn't parse back. Give those a valid placeholder, which
    // is discarded below.
    for column in E::Column::iter() {
        let placeholder = match column.def().get_column_type() {
            ColumnType::TimestampWithTimeZone => "1970-01-01T00:00:00Z",
            ColumnType::DateTime | ColumnType::Timestamp => "1970-01-01T00:00:00",
            ColumnType::Date => "1970-01-01",
            ColumnType::Time => "00:00:00",
            ColumnType::Uuid => "00000000-0000-0000-0000-000000000000",
            _ => continue,
        };
        input
            .entry(column.json_key().to_string())
            .or_insert_with(|| placeholder.into());
    }
    let parsed = A::from_json(Value::Object(input))?;
    Ok(submitted
        .into_iter()
        .filter_map(|column| match parsed.get(column) {
            ActiveValue::Set(value) | ActiveValue::Unchanged(value) => Some((column, value)),
            ActiveValue::NotSet => None,
        })
        .collect())
}

/// `column >= bound`, or `<=` when `upper`.
fn compare<E, A>(
    backend: DatabaseBackend,
    column: E::Column,
    bound: &Value,
    upper: bool,
) -> Result<Expr, DbErr>
where
    E: EntityTrait,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A>,
    A: ActiveModelTrait<Entity = E> + TryIntoModel<E::Model>,
{
    let mut input = Map::new();
    input.insert(column.json_key().to_string(), bound.clone());
    let (_, value) = values::<E, A>(input, None)?
        .pop()
        .ok_or_else(|| DbErr::Custom("filter on an unknown column".into()))?;
    let time = matches!(
        column.def().get_column_type(),
        ColumnType::TimestampWithTimeZone | ColumnType::DateTime | ColumnType::Timestamp
    );
    let (left, right) = if time && backend == DatabaseBackend::Sqlite {
        // SQLite keeps times as text, in more than one format: compare them as
        // times.
        let datetime = |e: Expr| Expr::from(Func::cust("datetime").arg(e));
        (
            datetime(Expr::col(column.as_column_ref())),
            datetime(Expr::val(value)),
        )
    } else {
        (
            Expr::col(column.as_column_ref()),
            column.save_as(Expr::val(value)),
        )
    };
    Ok(if upper {
        left.lte(right)
    } else {
        left.gte(right)
    })
}

/// `select` with the rows whose column `name` doesn't pass `filter` left out.
fn narrowed<E, A>(
    select: Select<E>,
    backend: DatabaseBackend,
    name: &str,
    filter: &Filter,
) -> Result<Select<E>, DbErr>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    Ok(match filter {
        Filter::Matches(condition) => select.filter(condition.clone()),
        Filter::Equals(value) => select.filter(column::<E>(name)?.eq(value.clone())),
        Filter::Present(true) => select.filter(column::<E>(name)?.is_not_null()),
        Filter::Present(false) => select.filter(column::<E>(name)?.is_null()),
        Filter::In(values) => select.filter(column::<E>(name)?.is_in(values.clone())),
        Filter::Contains(text) => select.filter(holds(backend, column::<E>(name)?, text)),
        Filter::From(bound) => {
            let column = column::<E>(name)?;
            select.filter(compare::<E, A>(backend, column, bound, false)?)
        }
        Filter::To(bound) => {
            let column = column::<E>(name)?;
            select.filter(compare::<E, A>(backend, column, bound, true)?)
        }
    })
}

/// The rows `query` asks for, in no particular order.
fn filtered<E, A>(backend: DatabaseBackend, query: &Query) -> Result<Select<E>, DbErr>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    let mut select = within(E::find(), &query.rows);
    for (name, filter) in &query.filters {
        select = narrowed::<E, A>(select, backend, query.column(name), filter)?;
    }
    if let Some(scope) = &query.scope {
        select = select.filter(scope.clone());
    }
    if let Some((text, columns)) = &query.search {
        let mut any = Condition::any();
        for name in columns {
            any = any.add(holds(backend, column::<E>(name)?, text));
        }
        for also in &query.search_also {
            any = any.add(also.clone());
        }
        select = select.filter(any);
    }
    Ok(select)
}

#[async_trait]
impl<E, A> Repo for SeaRepo<E, A>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    fn nullable(&self, name: &str) -> Option<bool> {
        E::Column::from_str(name).ok().map(|c| c.def().is_null())
    }

    fn columns(&self) -> Vec<(String, ColumnType)> {
        E::Column::iter()
            .map(|column| {
                (
                    sea_orm::Iden::to_string(&column),
                    column.def().get_column_type().clone(),
                )
            })
            .collect()
    }

    fn column_type(&self, name: &str) -> Option<ColumnType> {
        Some(
            E::Column::from_str(name)
                .ok()?
                .def()
                .get_column_type()
                .clone(),
        )
    }

    fn table(&self) -> String {
        E::default().table_name().to_string()
    }

    fn integer_range(&self, name: &str) -> Option<(i128, i128)> {
        let column = E::Column::from_str(name).ok()?;
        let range = match column.def().get_column_type() {
            ColumnType::TinyInteger => (i8::MIN.into(), i8::MAX.into()),
            ColumnType::SmallInteger => (i16::MIN.into(), i16::MAX.into()),
            ColumnType::Integer => (i32::MIN.into(), i32::MAX.into()),
            ColumnType::BigInteger => (i64::MIN.into(), i64::MAX.into()),
            ColumnType::TinyUnsigned => (0, u8::MAX.into()),
            ColumnType::SmallUnsigned => (0, u16::MAX.into()),
            ColumnType::Unsigned => (0, u32::MAX.into()),
            ColumnType::BigUnsigned => (0, u64::MAX.into()),
            _ => return None,
        };
        Some(range)
    }

    fn is_uuid(&self, name: &str) -> bool {
        is_uuid_column::<E>(name)
    }

    fn hidden_value(&self, name: &str) -> Option<HiddenValue> {
        if self.integer_range(name).is_some() {
            return Some(HiddenValue::Integer);
        }
        match E::Column::from_str(name).ok()?.def().get_column_type() {
            ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text => {
                Some(HiddenValue::Text)
            }
            ColumnType::Boolean => Some(HiddenValue::Boolean),
            ColumnType::Uuid => Some(HiddenValue::Uuid),
            _ => None,
        }
    }

    fn is_text(&self, name: &str) -> bool {
        E::Column::from_str(name).is_ok_and(|c| {
            matches!(
                c.def().get_column_type(),
                ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text
            )
        })
    }

    fn is_time(&self, name: &str) -> bool {
        E::Column::from_str(name)
            .is_ok_and(|c| matches!(c.def().get_column_type(), ColumnType::Time))
    }

    fn is_json(&self, name: &str) -> bool {
        E::Column::from_str(name).is_ok_and(|c| {
            matches!(
                c.def().get_column_type(),
                ColumnType::Json | ColumnType::JsonBinary
            )
        })
    }

    fn time_zoned(&self, name: &str) -> Option<bool> {
        match E::Column::from_str(name).ok()?.def().get_column_type() {
            ColumnType::TimestampWithTimeZone => Some(true),
            ColumnType::DateTime | ColumnType::Timestamp => Some(false),
            _ => None,
        }
    }

    fn is_float(&self, name: &str) -> bool {
        E::Column::from_str(name).is_ok_and(|c| {
            matches!(
                c.def().get_column_type(),
                ColumnType::Float | ColumnType::Double
            )
        })
    }

    fn is_numeric(&self, name: &str) -> bool {
        self.integer_range(name).is_some()
            || self.is_float(name)
            || E::Column::from_str(name).is_ok_and(|column| {
                matches!(column.def().get_column_type(), ColumnType::Decimal(_))
            })
    }

    fn groups_as_text(&self, name: &str) -> bool {
        self.is_text(name)
            || E::Column::from_str(name).is_ok_and(|column| {
                matches!(column.def().get_column_type(), ColumnType::Enum { .. })
            })
    }

    async fn distribution(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        key: &str,
        limit: u64,
    ) -> Result<Vec<(Option<String>, i64)>, DbErr> {
        let backend = db.get_database_backend();
        let column = column::<E>(query.column(key))?;
        let raw = Expr::col(column.as_column_ref());
        let text_type = if backend == DatabaseBackend::MySql {
            "char"
        } else {
            "text"
        };
        let count = Expr::from(Func::count(Expr::cust("*")));
        let select = filtered::<E, A>(backend, query)?
            .select_only()
            .column_as(raw.cast_as(Alias::new(text_type)), "value")
            .column_as(
                count.clone().cast_as(Alias::new(integer(backend))),
                "frequency",
            )
            .group_by(column)
            .order_by(count, Order::Desc)
            .order_by(Expr::col(column.as_column_ref()), Order::Asc)
            .limit(limit);
        db.query_all(&select.into_query())
            .await?
            .into_iter()
            .map(|row| Ok((row.try_get("", "value")?, row.try_get("", "frequency")?)))
            .collect()
    }

    async fn summaries(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        fields: &[(&str, Summary)],
        ids: Option<&[Id]>,
    ) -> Result<Vec<Value>, DbErr> {
        let backend = db.get_database_backend();
        let mut select = filtered::<E, A>(backend, query)?.select_only();
        if let Some(ids) = ids {
            select = select.filter(column::<E>("id")?.is_in(ids.iter().copied()));
        }
        let number = Alias::new(float_type(backend));
        for (index, &(key, measure)) in fields.iter().enumerate() {
            let value = Expr::col(column::<E>(key)?.as_column_ref());
            let alias = format!("summary_{index}");
            let figure = match measure {
                Summary::Count => {
                    Expr::from(Func::count(value)).cast_as(Alias::new(integer(backend)))
                }
                Summary::Sum => Expr::from(Func::sum(value.cast_as(number.clone()))),
                Summary::Avg => Expr::from(Func::avg(value.cast_as(number.clone()))),
                Summary::Min => Expr::from(Func::min(value)).cast_as(number.clone()),
                Summary::Max => Expr::from(Func::max(value)).cast_as(number.clone()),
            };
            select = select.column_as(figure, alias);
        }
        let row = db
            .query_one(&select.into_query())
            .await?
            .ok_or(DbErr::RecordNotFound("list summaries".into()))?;
        fields
            .iter()
            .enumerate()
            .map(|(index, &(_, measure))| {
                let key = format!("summary_{index}");
                match measure {
                    Summary::Count => row.try_get::<i64>("", &key).map(Value::from),
                    _ => row
                        .try_get::<Option<f64>>("", &key)
                        .map(|value| value.map_or(Value::Null, Value::from)),
                }
            })
            .collect()
    }

    async fn tally(
        &self,
        db: &DatabaseConnection,
        key: &str,
        sum: Option<&str>,
        ids: Vec<Id>,
        rows: &Rows,
    ) -> Result<Vec<(Id, Value)>, DbErr> {
        let backend = db.get_database_backend();
        let float = sum.is_some_and(|column| self.is_float(column));
        let total = total::<E>(backend, sum, float)?;
        let pointing = column::<E>(key)?;
        let uuid = is_uuid_column::<E>(key);
        // Read as the widest type, whatever width the column has.
        let id = if uuid {
            Expr::col(pointing.as_column_ref())
        } else {
            Expr::col(pointing.as_column_ref()).cast_as(Alias::new(integer(backend)))
        };
        let found = within(E::find(), rows)
            .select_only()
            .column_as(id, "id")
            .column_as(total, "total")
            .filter(pointing.is_in(ids))
            .group_by(pointing)
            .into_query();
        let mut figures = Vec::new();
        for row in db.query_all(&found).await? {
            let id = if uuid {
                Id::Uuid(row.try_get("", "id")?)
            } else {
                Id::Int(row.try_get("", "id")?)
            };
            let total = if float {
                Value::from(row.try_get::<f64>("", "total")?)
            } else {
                Value::from(row.try_get::<i64>("", "total")?)
            };
            figures.push((id, total));
        }
        Ok(figures)
    }

    fn tally_of(
        &self,
        backend: DatabaseBackend,
        key: &str,
        sum: Option<&str>,
        table: &str,
        rows: &Rows,
    ) -> Result<SelectStatement, DbErr> {
        let float = sum.is_some_and(|column| self.is_float(column));
        let pointing = column::<E>(key)?;
        Ok(within(E::find(), rows)
            .select_only()
            .column_as(total::<E>(backend, sum, float)?, "total")
            .filter(
                Expr::col(pointing.as_column_ref()).equals((Alias::new(table), Alias::new("id"))),
            )
            .into_query())
    }

    fn column_of(
        &self,
        name: &str,
        key: &str,
        table: &str,
        rows: &Rows,
    ) -> Result<SelectStatement, DbErr> {
        // Keep the source table inside a derived table so a self-relation
        // cannot shadow the name of the outer row in the join condition.
        let linked = within(E::find(), rows)
            .select_only()
            .column_as(column::<E>("id")?, "linked_id")
            .column_as(column::<E>(name)?, "linked_value")
            .into_query();
        let alias = Alias::new(if table == "stationmaster_related_order" {
            "stationmaster_linked_order"
        } else {
            "stationmaster_related_order"
        });
        Ok(sea_orm::sea_query::Query::select()
            .column((alias.clone(), Alias::new("linked_value")))
            .from_subquery(linked, alias.clone())
            .and_where(
                Expr::col((alias, Alias::new("linked_id")))
                    .equals((Alias::new(table), Alias::new(key))),
            )
            .to_owned())
    }

    fn ids_where(
        &self,
        backend: DatabaseBackend,
        name: &str,
        filter: &Filter,
        rows: &Rows,
    ) -> Result<SelectStatement, DbErr> {
        Ok(
            narrowed::<E, A>(within(E::find(), rows), backend, name, filter)?
                .select_only()
                .column(column::<E>("id")?)
                .into_query(),
        )
    }

    async fn count(&self, db: &DatabaseConnection, query: &Query) -> Result<u64, DbErr> {
        filtered::<E, A>(db.get_database_backend(), query)?
            .count(db)
            .await
    }

    async fn list(
        &self,
        db: &DatabaseConnection,
        query: &Query,
    ) -> Result<(Vec<Value>, u64), DbErr> {
        let total = self.count(db, query).await?;
        let offset = (query.page - 1).saturating_mul(query.per_page);
        let rows = self.rows(db, query, offset, query.per_page).await?;
        Ok((rows, total))
    }

    async fn rows(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        offset: u64,
        limit: u64,
    ) -> Result<Vec<Value>, DbErr> {
        let mut select = filtered::<E, A>(db.get_database_backend(), query)?;
        let mut last = Order::Desc;
        for (name, descending) in &query.sort {
            last = if *descending { Order::Desc } else { Order::Asc };
            select = match query.order_values.get(name) {
                Some(value) => select.order_by(value.clone(), last.clone()),
                None => select.order_by(column::<E>(query.column(name))?, last.clone()),
            };
        }
        // Equal values need a fixed order, or pages overlap.
        if !query.sort.iter().any(|(name, _)| name == "id") {
            select = select.order_by(column::<E>("id")?, last);
        }
        let models = select.offset(offset).limit(limit).all(db).await?;
        models.iter().map(to_json).collect()
    }

    async fn find(
        &self,
        db: &DatabaseConnection,
        id: Id,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        let model = one::<E, _>(db, id, rows).await?;
        model.as_ref().map(to_json).transpose()
    }

    async fn pick(
        &self,
        db: &DatabaseConnection,
        ids: Option<Vec<Id>>,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        let id = column::<E>("id")?;
        let mut select = within(E::find(), rows).order_by(age::<E>()?, Order::Desc);
        select = match ids {
            Some(ids) => select.filter(id.is_in(ids)),
            None => select.limit(limit),
        };
        select.all(db).await?.iter().map(to_json).collect()
    }

    async fn matching(
        &self,
        db: &DatabaseConnection,
        name: &str,
        text: &str,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        let id = column::<E>("id")?;
        let mut select = within(E::find(), rows);
        if !text.is_empty() {
            let backend = db.get_database_backend();
            let mut any = Condition::any().add(holds(backend, column::<E>(name)?, text));
            let typed = text.trim_start_matches('#').parse::<Id>();
            if let Some(typed) = typed.ok().filter(|t| t.is_uuid() == self.is_uuid("id")) {
                any = any.add(id.eq(typed));
            }
            select = select.filter(any);
        }
        let found = select.order_by(age::<E>()?, Order::Desc).limit(limit);
        found.all(db).await?.iter().map(to_json).collect()
    }

    async fn exists(
        &self,
        db: &DatabaseConnection,
        held: Map<String, Value>,
        except: Option<Id>,
    ) -> Result<bool, DbErr> {
        let mut select = E::find();
        // A null isn't a value to convert: it's matched as one.
        let (blank, filled): (Map<_, _>, Map<_, _>) =
            held.into_iter().partition(|(_, value)| value.is_null());
        for name in blank.keys() {
            select = select.filter(column::<E>(name)?.is_null());
        }
        for (column, value) in values::<E, A>(filled, None)? {
            let value = column.save_as(Expr::val(value));
            select = select.filter(Expr::col(column.as_column_ref()).eq(value));
        }
        if let Some(id) = except {
            select = select.filter(column::<E>("id")?.ne(id));
        }
        Ok(select.limit(1).one(db).await?.is_some())
    }

    async fn count_where(
        &self,
        db: &DatabaseConnection,
        name: &str,
        value: sea_orm::Value,
    ) -> Result<u64, DbErr> {
        E::find()
            .filter(column::<E>(name)?.eq(value))
            .count(db)
            .await
    }

    async fn count_containing(
        &self,
        db: &DatabaseConnection,
        name: &str,
        text: &str,
    ) -> Result<u64, DbErr> {
        E::find()
            .filter(column::<E>(name)?.contains(text))
            .count(db)
            .await
    }

    async fn create(
        &self,
        db: &DatabaseConnection,
        input: Map<String, Value>,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        let mut active = A::new();
        for (column, value) in values::<E, A>(input, None)? {
            active.set(column, value);
        }
        let transaction = db.begin().await?;
        let row = to_json(&active.insert(&transaction).await?)?;
        if !matches!(rows, Rows::All) {
            let id = Id::from_json(&row["id"])
                .ok_or_else(|| DbErr::Custom("the new row has no id".into()))?;
            if one::<E, _>(&transaction, id, rows).await?.is_none() {
                transaction.rollback().await?;
                return Ok(None);
            }
        }
        transaction.commit().await?;
        Ok(Some(row))
    }

    async fn update_in(
        &self,
        transaction: &DatabaseTransaction,
        id: Id,
        input: Map<String, Value>,
        rows: &Rows,
        expected: Option<(&str, &Value)>,
    ) -> Result<Written, DbErr> {
        let mut select = within(E::find().filter(column::<E>("id")?.eq(id)), rows);
        // Hold the row, so nobody changes it between the check and the write.
        // SQLite has one writer at a time and ignores this.
        if expected.is_some() {
            select = select.lock_exclusive();
        }
        let Some(model) = select.one(transaction).await? else {
            return Ok(Written::NotFound);
        };
        let before = to_json(&model)?;
        if let Some((name, value)) = expected {
            if before[name] != *value {
                return Ok(Written::Stale);
            }
        }
        let mut active: A = model.into_active_model();
        for (column, value) in values::<E, A>(input, Some(before))? {
            active.set(column, value);
        }
        let row = to_json(&active.update(transaction).await?)?;
        if !matches!(rows, Rows::All) && one::<E, _>(transaction, id, rows).await?.is_none() {
            return Ok(Written::Outside);
        }
        Ok(Written::Saved(row))
    }

    async fn delete(&self, db: &DatabaseTransaction, id: Id, rows: &Rows) -> Result<bool, DbErr> {
        let Some(model) = one::<E, _>(db, id, rows).await? else {
            return Ok(false);
        };
        let active: A = model.into_active_model();
        active.delete(db).await?;
        Ok(true)
    }
}

/// The join table of a many-to-many: each row ties an `owner` id to an `other`
/// id.
#[async_trait]
pub(crate) trait Links: Send + Sync {
    /// Whether the join table has both columns.
    fn has_columns(&self) -> bool;
    /// The `(owner, other)` pairs of these owners.
    async fn of(&self, db: &DatabaseConnection, owners: &[Id]) -> Result<Vec<(Id, Id)>, DbErr>;
    /// Make `owner` linked to exactly `others`.
    async fn set(&self, db: &DatabaseConnection, owner: Id, others: &[Id]) -> Result<(), DbErr>;
    /// Remove every link `owner` holds.
    async fn clear(&self, db: &DatabaseTransaction, owner: Id) -> Result<(), DbErr>;
    /// How many rows link to `other`.
    async fn count_to(&self, db: &DatabaseConnection, other: Id) -> Result<u64, DbErr>;
}

pub(crate) struct SeaLinks<E, A> {
    pub owner: String,
    pub other: String,
    pub entity: PhantomData<fn() -> (E, A)>,
}

#[async_trait]
impl<E, A> Links for SeaLinks<E, A>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    fn has_columns(&self) -> bool {
        E::Column::from_str(&self.owner).is_ok() && E::Column::from_str(&self.other).is_ok()
    }

    async fn of(&self, db: &DatabaseConnection, owners: &[Id]) -> Result<Vec<(Id, Id)>, DbErr> {
        let rows = E::find()
            .filter(column::<E>(&self.owner)?.is_in(owners.iter().copied()))
            .order_by(column::<E>(&self.other)?, Order::Asc)
            .all(db)
            .await?;
        let mut pairs = Vec::with_capacity(rows.len());
        for row in &rows {
            let row = to_json(row)?;
            if let (Some(owner), Some(other)) = (
                Id::from_json(&row[&self.owner]),
                Id::from_json(&row[&self.other]),
            ) {
                pairs.push((owner, other));
            }
        }
        Ok(pairs)
    }

    async fn set(&self, db: &DatabaseConnection, owner: Id, others: &[Id]) -> Result<(), DbErr> {
        let current: Vec<Id> = self.of(db, &[owner]).await?.iter().map(|p| p.1).collect();
        let removed: Vec<Id> = current
            .iter()
            .copied()
            .filter(|id| !others.contains(id))
            .collect();
        let transaction = db.begin().await?;
        if !removed.is_empty() {
            E::delete_many()
                .filter(column::<E>(&self.owner)?.eq(owner))
                .filter(column::<E>(&self.other)?.is_in(removed))
                .exec(&transaction)
                .await?;
        }
        for other in others.iter().filter(|id| !current.contains(id)) {
            let mut input = Map::new();
            input.insert(self.owner.clone(), owner.into());
            input.insert(self.other.clone(), (*other).into());
            let mut active = A::new();
            for (column, value) in values::<E, A>(input, None)? {
                active.set(column, value);
            }
            active.insert(&transaction).await?;
        }
        transaction.commit().await
    }

    async fn clear(&self, db: &DatabaseTransaction, owner: Id) -> Result<(), DbErr> {
        E::delete_many()
            .filter(column::<E>(&self.owner)?.eq(owner))
            .exec(db)
            .await?;
        Ok(())
    }

    async fn count_to(&self, db: &DatabaseConnection, other: Id) -> Result<u64, DbErr> {
        E::find()
            .filter(column::<E>(&self.other)?.eq(other))
            .count(db)
            .await
    }
}
