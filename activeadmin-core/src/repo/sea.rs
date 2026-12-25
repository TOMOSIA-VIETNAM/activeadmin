//! The SeaORM implementation of [`Repo`] and [`Links`].

mod convert;
mod filter;
mod ident;
mod links;
mod order;
mod report;

use std::{collections::HashSet, marker::PhantomData, str::FromStr, sync::Arc};

use async_trait::async_trait;
use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, Func, SelectStatement},
    ActiveModelBehavior, ActiveModelTrait, ColumnTrait, ColumnType, Condition, ConnectionTrait,
    DatabaseBackend, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait, FromQueryResult,
    IntoActiveModel, Iterable, Order, PaginatorTrait, PrimaryKeyToColumn, QueryFilter, QueryOrder,
    QuerySelect, QueryTrait, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

use self::{
    convert::{column, to_json, values},
    filter::{filtered, narrowed, within},
    ident::{id_kind, is_named},
    order::key,
    report::total,
};
use super::{
    dialect::{self, holds},
    keyset, Filter, Keyset, Query, Repo, Written,
};
use crate::{id::IdKind, Id, Rows, Summary};

pub use links::SeaLinks;

pub struct SeaRepo<E, A> {
    /// The columns of a composite key; empty for a table keyed by `id`.
    key: Vec<String>,
    entity: PhantomData<fn() -> (E, A)>,
}

impl<E, A> SeaRepo<E, A> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            key: Vec::new(),
            entity: PhantomData,
        }
    }
}

/// Ids of a composite key asked for in one statement. Each binds a value per
/// column, and databases cap how many one statement takes.
const IDS_PER_PICK: usize = 5_000;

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
        let count = Expr::from(Func::count(Expr::cust("*")));
        let select = filtered::<E, A>(backend, query)?
            .select_only()
            .column_as(raw.cast_as(Alias::new(dialect::text(backend))), "value")
            .column_as(
                count.clone().cast_as(Alias::new(dialect::integer(backend))),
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
        let number = Alias::new(dialect::float(backend));
        for (index, &(key, measure)) in fields.iter().enumerate() {
            let value = Expr::col(column::<E>(key)?.as_column_ref());
            let alias = format!("summary_{index}");
            let figure = match measure {
                Summary::Count => {
                    Expr::from(Func::count(value)).cast_as(Alias::new(dialect::integer(backend)))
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
            Expr::col(pointing.as_column_ref()).cast_as(Alias::new(dialect::integer(backend)))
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
            select = select.order_by(key.column, key.order(backward)).column_as(
                dialect::read(backend, key.column),
                format!("station_key_{at}"),
            );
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
        typed: &[Id],
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        let mut select = within(E::find(), rows);
        if !text.is_empty() {
            let backend = db.get_database_backend();
            let mut any = Condition::any().add(holds(backend, column::<E>(name)?, text));
            for id in typed.iter().filter(|id| self.names_record(**id)) {
                any = any.add(self.is(*id)?);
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
            .filter(holds(db.get_database_backend(), column::<E>(name)?, text))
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
