//! Many-to-many links kept in a join table.

use std::{collections::HashMap, marker::PhantomData, str::FromStr};

use async_trait::async_trait;
use sea_orm::{
    sea_query::SelectStatement, ActiveModelBehavior, ActiveModelTrait, ColumnTrait,
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait, IntoActiveModel,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Select, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

use super::{
    convert::{column, to_json, values},
    ident::id_kind,
};
use crate::{
    repo::{LinkChanges, Links},
    Id,
};

/// The id in one of a join table's columns.
fn link_id<E: EntityTrait>(column: &str, row: &Value) -> Option<Id>
where
    E::Column: FromStr,
{
    id_kind::<E>(column)?.read(&row[column])
}

pub(crate) struct SeaLinks<E, A> {
    pub(crate) owner: String,
    pub(crate) other: String,
    pub(crate) entity: PhantomData<fn() -> (E, A)>,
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
