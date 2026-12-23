//! Filters, searches and row rules turned into SeaORM conditions.

use std::str::FromStr;

use sea_orm::{
    sea_query::{Expr, ExprTrait},
    ActiveModelBehavior, ActiveModelTrait, ColumnTrait, ColumnType, Condition, DatabaseBackend,
    DbErr, EntityTrait, IntoActiveModel, QueryFilter, Select, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

use super::convert::{column, values};
use crate::{
    repo::{
        dialect::{self, holds},
        Filter, Query,
    },
    Rows,
};

/// Only the rows of `select` that are among `rows`.
pub(super) fn within<E: EntityTrait>(select: Select<E>, rows: &Rows) -> Select<E> {
    match rows {
        Rows::All => select,
        Rows::None => select.filter(Expr::val(1).eq(0)),
        Rows::Where(condition) => select.filter(condition.clone()),
    }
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
    let left = Expr::col(column.as_column_ref());
    let right = column.save_as(Expr::val(value));
    let (left, right) = if time {
        (
            dialect::moment(backend, left),
            dialect::moment(backend, right),
        )
    } else {
        (left, right)
    };
    Ok(if upper {
        left.lte(right)
    } else {
        left.gte(right)
    })
}

/// `select` with the rows whose column `name` doesn't pass `filter` left out.
pub(super) fn narrowed<E, A>(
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
pub(super) fn filtered<E, A>(backend: DatabaseBackend, query: &Query) -> Result<Select<E>, DbErr>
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
