//! Primary keys and ids: which row an id names.

use std::str::FromStr;

use sea_orm::{
    prelude::Uuid,
    sea_query::{Expr, ExprTrait},
    ActiveModelBehavior, ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DbErr,
    EntityTrait, IntoActiveModel, QueryFilter, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use super::{
    convert::{column, to_json},
    filter::within,
    SeaRepo,
};
use crate::{
    id::{join_parts, split_parts, IdKind},
    Id, Rows,
};

/// Ids of a composite key in one group of an `OR`. SQLite refuses an expression
/// more than 1000 deep, which one long chain of them would be.
const IDS_PER_GROUP: usize = 100;

fn any_of(conditions: Vec<Condition>) -> Condition {
    conditions
        .into_iter()
        .fold(Condition::any(), Condition::add)
}

/// Whether `row` is the very one asked for. A database whose collation ignores
/// case, or trailing spaces, also finds `a` when asked for `A`.
pub(super) fn is_named(row: &Value, id: Id) -> bool {
    id.as_str()
        .is_none_or(|text| row["id"].as_str() == Some(text))
}

pub(super) fn id_kind<E: EntityTrait>(name: &str) -> Option<IdKind>
where
    E::Column: FromStr,
{
    IdKind::of(E::Column::from_str(name).ok()?.def().get_column_type())
}

impl<E, A> SeaRepo<E, A>
where
    E: EntityTrait,
    E::Column: FromStr,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
    A: ActiveModelTrait<Entity = E> + ActiveModelBehavior + TryIntoModel<E::Model> + Send + 'static,
{
    /// The columns that tell one row from another.
    pub(super) fn id_columns(&self) -> Vec<&str> {
        if self.key.is_empty() {
            vec!["id"]
        } else {
            self.key.iter().map(String::as_str).collect()
        }
    }

    /// A row as JSON. One with a composite key gets its `id` made of the key.
    pub(super) fn to_row(&self, model: &E::Model) -> Result<Value, DbErr> {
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
    pub(super) fn key_values(&self, id: Id) -> Option<Vec<sea_orm::Value>> {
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
    pub(super) fn only(&self, ids: &[Id]) -> Result<Condition, DbErr> {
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
    pub(super) fn is(&self, id: Id) -> Result<Condition, DbErr> {
        if self.key.is_empty() {
            Ok(Condition::all().add(column::<E>("id")?.eq(id)))
        } else {
            self.only(&[id])
        }
    }

    /// The row with this id, if it's among `rows`.
    pub(super) async fn one<C: ConnectionTrait>(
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
}
