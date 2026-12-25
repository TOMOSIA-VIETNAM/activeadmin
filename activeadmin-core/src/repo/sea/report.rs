//! The figure that counts and sums are read as.

use std::str::FromStr;

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, Func},
    ColumnTrait, DatabaseBackend, DbErr, EntityTrait,
};

use super::convert::column;
use crate::repo::dialect;

/// How many rows, or `sum` added up, as one type whatever the column's.
pub(super) fn total<E: EntityTrait>(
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
        dialect::float(backend)
    } else {
        dialect::integer(backend)
    };
    Ok(figure.cast_as(Alias::new(kind)))
}
