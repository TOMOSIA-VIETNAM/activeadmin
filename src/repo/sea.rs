//! The SeaORM implementation of [`Repo`] and [`Links`].

use std::{
    collections::{HashMap, HashSet},
    marker::PhantomData,
    str::FromStr,
    sync::Arc,
};

use async_trait::async_trait;
use sea_orm::{
    prelude::Uuid,
    sea_query::{Alias, Expr, ExprTrait, Func, LikeExpr, SelectStatement},
    ActiveModelBehavior, ActiveModelTrait, ActiveValue, ColumnTrait, ColumnType, Condition,
    ConnectionTrait, DatabaseBackend, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait,
    FromQueryResult, IntoActiveModel, Iterable, Order, PaginatorTrait, PrimaryKeyToColumn,
    QueryFilter, QueryOrder, QuerySelect, QueryTrait, Select, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

use crate::{
    id::{join_parts, split_parts, IdKind},
    Id, Rows, Summary,
};

use super::{
    keyset::{self, Key},
    Filter, Keyset, LinkChanges, Links, Query, Repo, Written,
};

pub(crate) struct SeaRepo<E, A> {
    /// The columns of a composite key; empty for a table keyed by `id`.
    key: Vec<String>,
    entity: PhantomData<fn() -> (E, A)>,
}

impl<E, A> SeaRepo<E, A> {
    pub(crate) fn new() -> Self {
        Self {
            key: Vec::new(),
            entity: PhantomData,
        }
    }
}

/// Ids of a composite key in one group of an `OR`. SQLite refuses an expression
/// more than 1000 deep, which one long chain of them would be.
const IDS_PER_GROUP: usize = 100;

/// Ids of a composite key asked for in one statement. Each binds a value per
/// column, and databases cap how many one statement takes.
const IDS_PER_PICK: usize = 5_000;

fn any_of(conditions: Vec<Condition>) -> Condition {
    conditions
        .into_iter()
        .fold(Condition::any(), Condition::add)
}

fn to_json<M: Serialize>(model: &M) -> Result<Value, DbErr> {
    serde_json::to_value(model).map_err(|e| DbErr::Json(e.to_string()))
}

fn column<E: EntityTrait>(name: &str) -> Result<E::Column, DbErr>
where
    E::Column: FromStr,
{
    E::Column::from_str(name).map_err(|_| DbErr::Custom(format!("unknown column `{name}`")))
}

fn key<E: EntityTrait>(name: &str, descending: bool) -> Result<Key<E::Column>, DbErr>
where
    E::Column: FromStr,
{
    let column = column::<E>(name)?;
    Ok(Key {
        column,
        descending,
        nullable: column.def().is_null(),
    })
}

/// Only the rows of `select` that are among `rows`.
fn within<E: EntityTrait>(select: Select<E>, rows: &Rows) -> Select<E> {
    match rows {
        Rows::All => select,
        Rows::None => select.filter(Expr::val(1).eq(0)),
        Rows::Where(condition) => select.filter(condition.clone()),
    }
}

/// Whether `row` is the very one asked for. A database whose collation ignores
/// case, or trailing spaces, also finds `a` when asked for `A`.
fn is_named(row: &Value, id: Id) -> bool {
    id.as_str()
        .is_none_or(|text| row["id"].as_str() == Some(text))
}

fn id_kind<E: EntityTrait>(name: &str) -> Option<IdKind>
where
    E::Column: FromStr,
{
    IdKind::of(E::Column::from_str(name).ok()?.def().get_column_type())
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
    counted: &str,
    sum: Option<&str>,
    float: bool,
) -> Result<Expr, DbErr>
where
    E::Column: FromStr,
{
    let figure: Expr = match sum {
        None => Func::count(Expr::col(column::<E>(counted)?.as_column_ref())).into(),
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
        Filter::Calendar { end, from, to } => {
            let start = column::<E>(name)?;
            let bound = |column: E::Column, day: &chrono::NaiveDate| {
                Value::String(match column.def().get_column_type() {
                    ColumnType::TimestampWithTimeZone => format!("{day}T00:00:00Z"),
                    ColumnType::DateTime | ColumnType::Timestamp => format!("{day}T00:00:00"),
                    _ => day.to_string(),
                })
            };
            let mut reaches =
                Condition::any().add(compare::<E, A>(backend, start, &bound(start, from), false)?);
            if let Some(end) = end {
                let end = column::<E>(end)?;
                reaches = reaches.add(compare::<E, A>(backend, end, &bound(end, from), false)?);
            }
            select
                .filter(compare::<E, A>(backend, start, &bound(start, to), true)?)
                .filter(reaches)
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

impl<E, A> SeaRepo<E, A>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    /// The columns that tell one row from another.
    fn id_columns(&self) -> Vec<&str> {
        if self.key.is_empty() {
            vec!["id"]
        } else {
            self.key.iter().map(String::as_str).collect()
        }
    }

    /// A row as JSON. One with a composite key gets its `id` made of the key.
    fn to_row(&self, model: &E::Model) -> Result<Value, DbErr> {
        let mut row = to_json(model)?;
        if !self.key.is_empty() {
            let parts: Vec<String> = self
                .key
                .iter()
                .map(|name| match &row[name.as_str()] {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                .collect();
            row["id"] = join_parts(&parts).into();
        }
        Ok(row)
    }

    /// The value of each key column in `id`, or `None` if no record of this
    /// table could be written that way: `01` isn't `1`.
    fn key_values(&self, id: Id) -> Option<Vec<sea_orm::Value>> {
        let text = id.as_str()?;
        let parts = split_parts(text);
        if parts.len() != self.key.len() {
            return None;
        }
        let mut written = Vec::with_capacity(parts.len());
        let mut values = Vec::with_capacity(parts.len());
        for (name, part) in self.key.iter().zip(parts) {
            let value: sea_orm::Value = match id_kind::<E>(name)? {
                IdKind::Int => {
                    let number: i64 = part.parse().ok()?;
                    written.push(number.to_string());
                    number.into()
                }
                IdKind::Uuid => {
                    let uuid = Uuid::parse_str(&part).ok()?;
                    written.push(uuid.to_string());
                    uuid.into()
                }
                IdKind::Text => {
                    written.push(part.clone());
                    part.into()
                }
            };
            values.push(value);
        }
        (join_parts(&written) == text).then_some(values)
    }

    /// The rows with any of `ids`.
    fn only(&self, ids: &[Id]) -> Result<Condition, DbErr> {
        if self.key.is_empty() {
            let id = column::<E>("id")?;
            return Ok(Condition::all().add(id.is_in(ids.iter().copied())));
        }
        let mut conditions = Vec::with_capacity(ids.len());
        for values in ids.iter().filter_map(|id| self.key_values(*id)) {
            let mut row = Condition::all();
            for (name, value) in self.key.iter().zip(values) {
                row = row.add(column::<E>(name)?.eq(value));
            }
            conditions.push(row);
        }
        if conditions.is_empty() {
            return Ok(Condition::all().add(Expr::val(1).eq(0)));
        }
        while conditions.len() > IDS_PER_GROUP {
            conditions = conditions
                .chunks(IDS_PER_GROUP)
                .map(|group| any_of(group.to_vec()))
                .collect();
        }
        Ok(any_of(conditions))
    }

    /// The row with this id.
    fn is(&self, id: Id) -> Result<Condition, DbErr> {
        if self.key.is_empty() {
            Ok(Condition::all().add(column::<E>("id")?.eq(id)))
        } else {
            self.only(&[id])
        }
    }

    /// The row with this id, if it's among `rows`.
    async fn one<C: ConnectionTrait>(
        &self,
        db: &C,
        id: Id,
        rows: &Rows,
    ) -> Result<Option<E::Model>, DbErr> {
        let select = E::find().filter(self.is(id)?);
        match within(select, rows).one(db).await? {
            // Only a string id can find a row it doesn't name.
            Some(model) if id.as_str().is_some() => {
                Ok(is_named(&self.to_row(&model)?, id).then_some(model))
            }
            found => Ok(found),
        }
    }

    /// The columns that tell which rows are newest. Random UUIDs, string ids
    /// and composite keys don't.
    fn age(&self) -> Result<Vec<E::Column>, DbErr> {
        match E::Column::from_str("created_at") {
            Ok(created) if !self.key.is_empty() || id_kind::<E>("id") != Some(IdKind::Int) => {
                Ok(vec![created])
            }
            _ => self.id_columns().into_iter().map(column::<E>).collect(),
        }
    }

    /// The order `query` asks for: the name each column was asked by, the
    /// column, and whether it descends. It ends with what tells equal rows
    /// apart, or pages would overlap.
    fn order<'a>(&'a self, query: &'a Query) -> Vec<(&'a str, &'a str, bool)> {
        let mut order = Vec::new();
        let mut last = true;
        for (name, descending) in &query.sort {
            last = *descending;
            if name == "id" && !self.key.is_empty() {
                order.extend(self.key.iter().map(|c| ("id", c.as_str(), last)));
            } else {
                order.push((name.as_str(), query.column(name), last));
            }
        }
        if !query.sort.iter().any(|(name, _)| name == "id") {
            for column in self.id_columns() {
                // A column already ordered by its own values needs no more.
                let ordered = !self.key.is_empty()
                    && order.iter().any(|(name, other, _)| {
                        *other == column && !query.order_values.contains_key(*name)
                    });
                if !ordered {
                    order.push(("id", column, last));
                }
            }
        }
        order
    }
}

#[async_trait]
impl<E, A> Repo for SeaRepo<E, A>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    fn key_columns(&self) -> &[String] {
        &self.key
    }

    fn keyed(&self, columns: Vec<String>) -> Option<Arc<dyn Repo>> {
        Some(Arc::new(Self {
            key: columns,
            entity: PhantomData,
        }))
    }

    fn primary_key(&self) -> Vec<String> {
        E::PrimaryKey::iter()
            .map(|key| sea_orm::Iden::to_string(&key.into_column()))
            .collect()
    }

    fn names_record(&self, id: Id) -> bool {
        self.key.is_empty() || self.key_values(id).is_some()
    }

    fn ids_condition(&self, ids: &[Id]) -> Condition {
        // Only a table with neither a key nor an `id` fails here, and `mount`
        // refuses one.
        self.only(ids)
            .unwrap_or_else(|_| Condition::all().add(Expr::val(1).eq(0)))
    }

    fn nullable(&self, name: &str) -> Option<bool> {
        if name == "id" && !self.key.is_empty() {
            return Some(false);
        }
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
        // The made id of a composite key is a string.
        if name == "id" && !self.key.is_empty() {
            return Some(ColumnType::Text);
        }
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

    fn schema(&self) -> Option<String> {
        E::default().schema_name().map(str::to_owned)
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
            select = select.filter(self.only(ids)?);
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
        let total = total::<E>(backend, self.id_columns()[0], sum, float)?;
        let pointing = column::<E>(key)?;
        let kind = id_kind::<E>(key).unwrap_or(IdKind::Int);
        // A number is read as the widest type, whatever width the column has.
        let id = if kind == IdKind::Int {
            Expr::col(pointing.as_column_ref()).cast_as(Alias::new(integer(backend)))
        } else {
            Expr::col(pointing.as_column_ref())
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
            let id = match kind {
                IdKind::Int => Some(Id::Int(row.try_get("", "id")?)),
                IdKind::Uuid => Some(Id::Uuid(row.try_get("", "id")?)),
                IdKind::Text => Id::text(&row.try_get::<String>("", "id")?),
            };
            let Some(id) = id else {
                continue;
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
            .column_as(
                total::<E>(backend, self.id_columns()[0], sum, float)?,
                "total",
            )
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
        let alias = Alias::new(if table == "station_related_order" {
            "station_linked_order"
        } else {
            "station_related_order"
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
        for (name, part, descending) in self.order(query) {
            let order = if descending { Order::Desc } else { Order::Asc };
            select = match query.order_values.get(name) {
                Some(value) => select.order_by(value.clone(), order),
                None => select.order_by(column::<E>(part)?, order),
            };
        }
        let models = select.offset(offset).limit(limit).all(db).await?;
        models.iter().map(|model| self.to_row(model)).collect()
    }

    async fn seek(
        &self,
        db: &DatabaseConnection,
        query: &Query,
        from: Option<&Keyset>,
        limit: u64,
    ) -> Result<Vec<(Value, Vec<Option<String>>)>, DbErr> {
        let backend = db.get_database_backend();
        // The same order as `rows`, so the two agree.
        let keys = self
            .order(query)
            .into_iter()
            .map(|(_, part, descending)| key::<E>(part, descending))
            .collect::<Result<Vec<_>, _>>()?;
        let mut select = filtered::<E, A>(backend, query)?;
        if let Some(from) = from {
            select = select.filter(keyset::beyond(backend, &keys, from)?);
        }
        let backward = from.is_some_and(|from| from.backward);
        for (at, key) in keys.iter().enumerate() {
            select = select
                .order_by(key.column, key.order(backward))
                .column_as(keyset::read(backend, key), format!("station_key_{at}"));
        }
        db.query_all(&select.limit(limit).into_query())
            .await?
            .iter()
            .map(|row| {
                let values = (0..keys.len())
                    .map(|at| row.try_get("", &format!("station_key_{at}")))
                    .collect::<Result<_, _>>()?;
                Ok((self.to_row(&E::Model::from_query_result(row, "")?)?, values))
            })
            .collect()
    }

    async fn find(
        &self,
        db: &DatabaseConnection,
        id: Id,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        let model = self.one(db, id, rows).await?;
        model.as_ref().map(|model| self.to_row(model)).transpose()
    }

    async fn pick(
        &self,
        db: &DatabaseConnection,
        ids: Option<Vec<Id>>,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        let too_many = |ids: &&Vec<Id>| !self.key.is_empty() && ids.len() > IDS_PER_PICK;
        if let Some(many) = ids.as_ref().filter(too_many) {
            let mut found = Vec::new();
            for some in many.chunks(IDS_PER_PICK) {
                found.extend(self.pick(db, Some(some.to_vec()), limit, rows).await?);
            }
            return Ok(found);
        }
        let mut select = within(E::find(), rows);
        for newest in self.age()? {
            select = select.order_by(newest, Order::Desc);
        }
        // Only string ids can match a row they don't name.
        let wanted: Option<HashSet<Id>> = ids
            .as_ref()
            .filter(|ids| ids.iter().any(|id| id.as_str().is_some()))
            .map(|ids| ids.iter().copied().collect());
        select = match ids {
            Some(ids) => select.filter(self.only(&ids)?),
            None => select.limit(limit),
        };
        let rows: Vec<Value> = select
            .all(db)
            .await?
            .iter()
            .map(|model| self.to_row(model))
            .collect::<Result<_, _>>()?;
        Ok(match wanted {
            Some(wanted) => rows
                .into_iter()
                .filter(|row| {
                    self.read_id("id", row)
                        .is_some_and(|id| wanted.contains(&id))
                })
                .collect(),
            None => rows,
        })
    }

    async fn matching(
        &self,
        db: &DatabaseConnection,
        name: &str,
        text: &str,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        let mut select = within(E::find(), rows);
        if !text.is_empty() {
            let backend = db.get_database_backend();
            let mut any = Condition::any().add(holds(backend, column::<E>(name)?, text));
            let typed = match self.id_kind("id") {
                Some(IdKind::Text) => Id::text(text),
                kind => kind.and_then(|kind| kind.parse(text.trim_start_matches('#'))),
            };
            if let Some(typed) = typed.filter(|id| self.names_record(*id)) {
                any = any.add(self.is(typed)?);
            }
            select = select.filter(any);
        }
        for newest in self.age()? {
            select = select.order_by(newest, Order::Desc);
        }
        let found = select.limit(limit).all(db).await?;
        found.iter().map(|model| self.to_row(model)).collect()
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
            select = if self.key.is_empty() {
                select.filter(column::<E>("id")?.ne(id))
            } else {
                select.filter(self.is(id)?.not())
            };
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

    async fn create_in(
        &self,
        transaction: &DatabaseTransaction,
        input: Map<String, Value>,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        let mut active = A::new();
        for (column, value) in values::<E, A>(input, None)? {
            active.set(column, value);
        }
        let row = self.to_row(&active.insert(transaction).await?)?;
        if !matches!(rows, Rows::All) {
            let id = self
                .read_id("id", &row)
                .ok_or_else(|| DbErr::Custom("the new row has no id".into()))?;
            if self.one(transaction, id, rows).await?.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(row))
    }

    async fn update_in(
        &self,
        transaction: &DatabaseTransaction,
        id: Id,
        input: Map<String, Value>,
        rows: &Rows,
        expected: &[(String, Value)],
    ) -> Result<Written, DbErr> {
        let mut select = within(E::find().filter(self.is(id)?), rows);
        // Hold the row, so nobody changes it between the check and the write.
        // SQLite has one writer at a time and ignores this.
        if !expected.is_empty() {
            select = select.lock_exclusive();
        }
        let Some(model) = select.one(transaction).await? else {
            return Ok(Written::NotFound);
        };
        let mut before = self.to_row(&model)?;
        if !is_named(&before, id) {
            return Ok(Written::NotFound);
        }
        if expected.iter().any(|(name, value)| before[name] != *value) {
            return Ok(Written::Stale);
        }
        if input.is_empty() {
            return Ok(Written::Saved(before));
        }
        // The made id is no column.
        if let Some(columns) = before.as_object_mut().filter(|_| !self.key.is_empty()) {
            columns.remove("id");
        }
        let mut active: A = model.into_active_model();
        for (column, value) in values::<E, A>(input, Some(before))? {
            active.set(column, value);
        }
        let row = self.to_row(&active.update(transaction).await?)?;
        if !matches!(rows, Rows::All) && self.one(transaction, id, rows).await?.is_none() {
            return Ok(Written::Outside);
        }
        Ok(Written::Saved(row))
    }

    async fn parents(
        &self,
        db: &DatabaseTransaction,
        name: &str,
        ids: Vec<Id>,
        lock: bool,
    ) -> Result<Vec<(Id, Option<Id>)>, DbErr> {
        let id = column::<E>("id")?;
        // In one order, so that two of these can't hold what the other wants.
        let mut select = E::find()
            .filter(id.is_in(ids.iter().copied()))
            .order_by(id, Order::Asc);
        if lock {
            select = select.lock_exclusive();
        }
        let mut found = Vec::new();
        for model in select.all(db).await? {
            let row = to_json(&model)?;
            let id = id_kind::<E>("id").and_then(|kind| kind.read(&row["id"]));
            if let Some(id) = id.filter(|id| ids.contains(id)) {
                let parent = id_kind::<E>(name).and_then(|kind| kind.read(&row[name]));
                found.push((id, parent));
            }
        }
        Ok(found)
    }

    async fn delete(&self, db: &DatabaseTransaction, id: Id, rows: &Rows) -> Result<bool, DbErr> {
        let select = within(E::find().filter(self.is(id)?), rows).lock_exclusive();
        let Some(model) = select.one(db).await? else {
            return Ok(false);
        };
        if id.as_str().is_some() && !is_named(&self.to_row(&model)?, id) {
            return Ok(false);
        }
        let active: A = model.into_active_model();
        active.delete(db).await?;
        Ok(true)
    }
}

/// The id in one of a join table's columns.
fn link_id<E: EntityTrait>(column: &str, row: &Value) -> Option<Id>
where
    E::Column: FromStr,
{
    id_kind::<E>(column)?.read(&row[column])
}

pub(crate) struct SeaLinks<E, A> {
    pub owner: String,
    pub other: String,
    pub entity: PhantomData<fn() -> (E, A)>,
}

impl<E: EntityTrait, A> SeaLinks<E, A>
where
    E::Column: FromStr,
{
    fn for_owner(&self, owner: Id) -> Result<Select<E>, DbErr> {
        Ok(E::find().filter(column::<E>(&self.owner)?.eq(owner)))
    }

    async fn pairs(&self, db: &impl ConnectionTrait, owners: &[Id]) -> Result<Vec<(Id, Id)>, DbErr>
    where
        E::Model: Serialize + Send + Sync,
    {
        let rows = E::find()
            .filter(column::<E>(&self.owner)?.is_in(owners.iter().copied()))
            .order_by(column::<E>(&self.other)?, Order::Asc)
            .all(db)
            .await?;
        let mut pairs = Vec::with_capacity(rows.len());
        for row in &rows {
            let row = to_json(row)?;
            if let (Some(owner), Some(other)) = (
                link_id::<E>(&self.owner, &row),
                link_id::<E>(&self.other, &row),
            ) {
                pairs.push((owner, other));
            }
        }
        Ok(pairs)
    }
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

    fn keys(&self) -> (&str, &str) {
        (&self.owner, &self.other)
    }

    fn linked_ids(&self, owner: Id) -> Result<SelectStatement, DbErr> {
        Ok(self
            .for_owner(owner)?
            .select_only()
            .column(column::<E>(&self.other)?)
            .into_query())
    }

    fn owners_linked_to(&self, targets: &[Id]) -> Result<SelectStatement, DbErr> {
        Ok(E::find()
            .select_only()
            .column(column::<E>(&self.owner)?)
            .filter(column::<E>(&self.other)?.is_in(targets.iter().copied()))
            .into_query())
    }

    async fn attributes(
        &self,
        db: &DatabaseConnection,
        owner: Id,
        targets: &[Id],
    ) -> Result<HashMap<Id, Value>, DbErr> {
        if targets.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = self
            .for_owner(owner)?
            .filter(column::<E>(&self.other)?.is_in(targets.iter().copied()))
            .all(db)
            .await?;
        let mut attributes = HashMap::new();
        for row in &rows {
            let row = to_json(row)?;
            if let Some(id) = link_id::<E>(&self.other, &row) {
                attributes.insert(id, row);
            }
        }
        Ok(attributes)
    }

    async fn attach(
        &self,
        db: &DatabaseTransaction,
        owner: Id,
        target: Id,
        mut input: Map<String, Value>,
    ) -> Result<(), DbErr> {
        input.insert(self.owner.clone(), owner.into());
        input.insert(self.other.clone(), target.into());
        let mut active = A::new();
        for (column, value) in values::<E, A>(input, None)? {
            active.set(column, value);
        }
        active.insert(db).await?;
        Ok(())
    }

    async fn edit(
        &self,
        db: &DatabaseTransaction,
        owner: Id,
        target: Id,
        input: Map<String, Value>,
    ) -> Result<bool, DbErr> {
        let Some(model) = self
            .for_owner(owner)?
            .filter(column::<E>(&self.other)?.eq(target))
            .one(db)
            .await?
        else {
            return Ok(false);
        };
        if !input.is_empty() {
            let before = to_json(&model)?;
            let mut active: A = model.into_active_model();
            for (column, value) in values::<E, A>(input, Some(before))? {
                active.set(column, value);
            }
            active.update(db).await?;
        }
        Ok(true)
    }

    async fn detach(&self, db: &DatabaseTransaction, owner: Id, target: Id) -> Result<bool, DbErr> {
        let deleted = E::delete_many()
            .filter(column::<E>(&self.owner)?.eq(owner))
            .filter(column::<E>(&self.other)?.eq(target))
            .exec(db)
            .await?;
        Ok(deleted.rows_affected > 0)
    }

    async fn of(&self, db: &DatabaseConnection, owners: &[Id]) -> Result<Vec<(Id, Id)>, DbErr> {
        self.pairs(db, owners).await
    }

    async fn set_in(
        &self,
        db: &DatabaseTransaction,
        owner: Id,
        others: &[Id],
    ) -> Result<LinkChanges, DbErr> {
        let current: Vec<Id> = self
            .pairs(db, &[owner])
            .await?
            .iter()
            .map(|p| p.1)
            .collect();
        let removed: Vec<Id> = current
            .iter()
            .copied()
            .filter(|id| !others.contains(id))
            .collect();
        if !removed.is_empty() {
            E::delete_many()
                .filter(column::<E>(&self.owner)?.eq(owner))
                .filter(column::<E>(&self.other)?.is_in(removed.iter().copied()))
                .exec(db)
                .await?;
        }
        let added = others
            .iter()
            .copied()
            .filter(|id| !current.contains(id))
            .collect::<Vec<_>>();
        for other in &added {
            let mut input = Map::new();
            input.insert(self.owner.clone(), owner.into());
            input.insert(self.other.clone(), (*other).into());
            let mut active = A::new();
            for (column, value) in values::<E, A>(input, None)? {
                active.set(column, value);
            }
            active.insert(db).await?;
        }
        Ok(LinkChanges { added, removed })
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
