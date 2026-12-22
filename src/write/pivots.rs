//! Changes to a many-to-many table made from the parent record.

use std::borrow::Cow;

use sea_orm::{
    sea_query::{Alias, Expr},
    ExprTrait, TransactionTrait,
};
use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{
    resource::{Target, Write},
    Action, Field, Id, Kind, Resource, Rows,
};

pub(crate) enum PivotWrite {
    Attach(Map<String, Value>),
    Edit(Map<String, Value>),
    Detach,
}

pub(crate) struct Pivot<'a> {
    pub owner: Cow<'a, Resource>,
    pub owner_id: Id,
    pub row: Value,
    pub field: Field,
    pub target: Target,
    pub other: Cow<'a, Resource>,
}

impl Pivot<'_> {
    fn can_change(&self) -> bool {
        !self.field.readonly
            && !self.owner.trashed(&self.row)
            && !self.field.lock_on_edit
            && self
                .field
                .lock_when
                .as_ref()
                .is_none_or(|rule| !rule.holds(&self.row))
    }

    pub fn membership(&self, linked: bool) -> Result<sea_orm::Condition, Failure> {
        let table = Alias::new(self.other.repo.table());
        let id = Expr::col((table, Alias::new("id")));
        let link = self.field.link.as_ref().ok_or(Failure::NotFound)?;
        let ids = link.0.linked_ids(self.owner_id)?;
        Ok(sea_orm::Condition::all().add(if linked {
            id.in_subquery(ids)
        } else {
            id.not_in_subquery(ids)
        }))
    }
}

impl<'a> Actor<'a> {
    pub async fn pivot(
        &self,
        name: &str,
        key: &str,
        id: &str,
        changing: bool,
    ) -> Result<Pivot<'a>, Failure> {
        let owner = self.resource(name, Action::Read).await?;
        if changing && !self.may(&owner, Action::Update).await {
            return Err(Failure::NotAllowed);
        }
        let owner_id = owner.id(id).ok_or(Failure::NotFound)?;
        let reach = self.rows(&owner).await;
        let row = owner
            .repo
            .find(&self.ctx.db, owner_id, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        let field = owner
            .fields
            .iter()
            .find(|field| {
                field.association_table
                    && field.key == key
                    && field.show_when.as_ref().is_none_or(|rule| rule.holds(&row))
            })
            .cloned()
            .ok_or(Failure::NotFound)?;
        let mut target = field.target.clone().ok_or(Failure::NotFound)?;
        let other = self.resource(&target.resource, Action::Read).await?;
        let whole = self.whole(&other)?;
        // A restricted target column must not be exposed as a searchable label.
        let declared = whole.fields.iter().any(|field| field.key == target.display);
        let visible = other.fields.iter().any(|field| {
            field.key == target.display
                && field.show_when.is_none()
                && !matches!(field.kind, Kind::Hidden | Kind::Password)
        });
        if declared && !visible {
            target.display = "id".into();
        }
        let pivot = Pivot {
            owner,
            owner_id,
            row,
            field,
            target,
            other,
        };
        if changing {
            if !pivot.can_change() {
                return Err(Failure::RecordNotAllowed);
            }
            self.check_record(&pivot.owner, Action::Update, &pivot.row)
                .await?;
            self.check_not_held(&pivot.owner, owner_id).await?;
        }
        Ok(pivot)
    }

    pub async fn may_edit_pivot(&self, pivot: &Pivot<'_>) -> bool {
        pivot.can_change()
            && self.may(&pivot.owner, Action::Update).await
            && self
                .check_record(&pivot.owner, Action::Update, &pivot.row)
                .await
                .is_ok()
            && self
                .check_not_held(&pivot.owner, pivot.owner_id)
                .await
                .is_ok()
    }

    pub async fn pivot_rows(&self, pivot: &Pivot<'_>, offering: bool) -> Result<Rows, Failure> {
        let reach = self.rows(&pivot.other).await;
        let live = pivot.other.listed(pivot.other.live(&reach));
        if !offering {
            return Ok(live);
        }
        if !Resource::can_choose(&pivot.field, &pivot.row) {
            return Ok(Rows::None);
        }
        let condition = pivot
            .owner
            .offered(&pivot.field, self.ctx, self.pid, Some(&pivot.row))
            .await;
        Ok(match condition {
            Some(condition) => live.and(condition),
            None => live,
        })
    }

    pub async fn change_pivot(
        &self,
        pivot: &Pivot<'_>,
        target: &str,
        action: PivotWrite,
    ) -> Result<(), Failure> {
        let target_id = pivot.other.id(target).ok_or(Failure::NotFound)?;
        let attaching = matches!(action, PivotWrite::Attach(_));
        let reach = self.pivot_rows(pivot, attaching).await?;
        let db = &self.ctx.db;
        pivot
            .other
            .repo
            .find(db, target_id, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        let link = pivot.field.link.as_ref().ok_or(Failure::NotFound)?;
        let validate = |values: &Map<String, Value>, write| {
            let model = pivot
                .field
                .pivot_resource(&pivot.owner)
                .ok_or(Failure::NotFound)?;
            model
                .check_input(values, self.messages, write, None)
                .map_err(Failure::Invalid)
        };
        if attaching
            && link
                .0
                .attributes(db, pivot.owner_id, &[target_id])
                .await?
                .contains_key(&target_id)
        {
            return Err(Failure::Duplicate);
        }
        let transaction = db.begin().await?;
        let change = match action {
            PivotWrite::Attach(input) => {
                let values = validate(&input, Write::Create)?;
                link.0
                    .attach(&transaction, pivot.owner_id, target_id, values)
                    .await
                    .map_err(|error| {
                        self.write_failed(
                            &pivot.owner,
                            std::slice::from_ref(&pivot.field.key),
                            error,
                        )
                    })?;
                Some(true)
            }
            PivotWrite::Edit(input) => {
                let values = validate(&input, Write::Patch)?;
                if !link
                    .0
                    .edit(&transaction, pivot.owner_id, target_id, values)
                    .await?
                {
                    return Err(Failure::NotFound);
                }
                None
            }
            PivotWrite::Detach => {
                if !link
                    .0
                    .detach(&transaction, pivot.owner_id, target_id)
                    .await?
                {
                    return Err(Failure::NotFound);
                }
                Some(false)
            }
        };
        if let Some(linked) = change {
            self.association_callback(
                &transaction,
                &pivot.field.link_hooks,
                &pivot.field.key,
                pivot.owner_id,
                target_id,
                linked,
            )
            .await?;
        }
        transaction.commit().await?;
        self.note(&pivot.owner, pivot.owner_id, "update", None)
            .await;
        let whole = self.whole(&pivot.owner)?;
        self.announce_stored(whole, pivot.owner_id, "update").await;
        Ok(())
    }
}
