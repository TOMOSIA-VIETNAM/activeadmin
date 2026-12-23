//! The order rows are listed in.

use std::str::FromStr;

use sea_orm::{
    ActiveModelBehavior, ActiveModelTrait, ColumnTrait, DbErr, EntityTrait, IntoActiveModel,
    TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};

use super::{convert::column, ident::id_kind, SeaRepo};
use crate::{
    id::IdKind,
    repo::{keyset::Key, Query},
};

pub(super) fn key<E: EntityTrait>(name: &str, descending: bool) -> Result<Key<E::Column>, DbErr>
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

impl<E, A> SeaRepo<E, A>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    /// The columns that tell which rows are newest. Random UUIDs, string ids
    /// and composite keys don't.
    pub(super) fn age(&self) -> Result<Vec<E::Column>, DbErr> {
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
    pub(super) fn order<'a>(&'a self, query: &'a Query) -> Vec<(&'a str, &'a str, bool)> {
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
