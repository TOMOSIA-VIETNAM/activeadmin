//! Moving records about a tree, and keeping it one.

use std::collections::HashSet;

use sea_orm::{
    sea_query::{Alias, Expr},
    DatabaseTransaction, DbErr, ExprTrait, TransactionTrait,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Actor, Failure, Planned, Write};
use crate::{repo::Filter, Action, Id, Resource, Rows};

/// Where a record goes.
#[derive(Deserialize)]
pub struct MoveNode {
    /// The record to go under; `None` for the top level.
    parent: Option<Id>,
    /// The one it's shown under now, so a move made on a stale tree is refused.
    from: Option<Id>,
    /// The record there to go just before, or else just after. Neither: last.
    before: Option<Id>,
    after: Option<Id>,
    /// The scope the tree was shown in.
    #[serde(default)]
    scope: String,
    #[serde(rename = "_version")]
    version: Option<Value>,
}

impl Planned<'_> {
    /// The record this edit puts the tree node under, if it's another one.
    pub(super) fn reparents(&self) -> Option<Id> {
        let tree = self.whole.tree.as_ref()?;
        let repo = &self.whole.repo;
        let parent = repo.id_as(&tree.parent, self.input.get(&tree.parent)?)?;
        (repo.read_id(&tree.parent, &self.before) != Some(parent)).then_some(parent)
    }
}

impl<'a> Actor<'a> {
    /// A save that sends back the parent a record had isn't checked for
    /// circles, so it goes through only while the record still has that parent.
    pub(super) fn keep_parent(
        whole: &Resource,
        before: &Value,
        input: &Map<String, Value>,
        expected: &mut Vec<(String, Value)>,
    ) {
        let Some(tree) = &whole.tree else {
            return;
        };
        if input.get(&tree.parent).is_some_and(|sent| {
            !sent.is_null()
                && whole.repo.id_as(&tree.parent, sent) == whole.repo.read_id(&tree.parent, before)
        }) {
            expected.push((tree.parent.clone(), before[&tree.parent].clone()));
        }
    }

    /// Hold these rows until the transaction ends, all at once and in one
    /// order, so that two moves can't each hold what the other wants. Gives
    /// what each is under now.
    async fn hold(
        &self,
        whole: &Resource,
        mut ids: Vec<Id>,
        transaction: &DatabaseTransaction,
    ) -> Result<Vec<(Id, Option<Id>)>, Failure> {
        let tree = whole.tree.as_ref().ok_or(Failure::NotFound)?;
        ids.sort_unstable();
        ids.dedup();
        let mut held = Vec::with_capacity(ids.len());
        // Below what a query can bind.
        for batch in ids.chunks(10_000) {
            let found = whole
                .repo
                .parents(transaction, &tree.parent, batch.to_vec(), true)
                .await;
            held.extend(found.map_err(busy)?);
        }
        Ok(held)
    }

    /// Refuse to put a record under itself or one of its descendants. The
    /// records from the new parent up are held until the transaction ends, so
    /// that two moves at once can't close a circle between them. Records `also`
    /// to be written are held along with them.
    pub(super) async fn check_cycle(
        &self,
        plan: &Planned<'a>,
        parent: Id,
        also: &[Id],
        transaction: &DatabaseTransaction,
    ) -> Result<(), Failure> {
        let Some(tree) = &plan.whole.tree else {
            return Ok(());
        };
        let repo = &plan.whole.repo;
        let cycle = || {
            let message = self.messages.t("tree.cycle", &[]);
            Failure::Invalid(Map::from_iter([(tree.parent.clone(), message.into())]))
        };
        let mut chain = Vec::new();
        let mut seen = HashSet::from([plan.id]);
        let mut next = Some(parent);
        while let Some(id) = next {
            if !seen.insert(id) {
                return Err(cycle());
            }
            let found = repo
                .parents(transaction, &tree.parent, vec![id], false)
                .await
                .map_err(busy)?;
            next = found.first().and_then(|(_, parent)| *parent);
            chain.push((id, next));
        }
        let ids = seen.into_iter().chain(also.iter().copied()).collect();
        let held = self.hold(plan.whole, ids, transaction).await?;
        // Holding them may have waited for another move to finish.
        if chain.iter().any(|link| !held.contains(link)) {
            return Err(Failure::Stale);
        }
        Ok(())
    }

    /// Put record `id` under another one, and where among those there, in one
    /// transaction.
    pub async fn move_node(
        &self,
        name: &str,
        id: &str,
        mut movement: MoveNode,
    ) -> Result<(), Failure> {
        let resource = self.resource(name, Action::Read).await?;
        let Some(tree) = resource.tree.clone() else {
            return Err(Failure::NotFound);
        };
        if resource.tree_parent().is_none() {
            return Err(Failure::NotFound);
        }
        if !self.may(&resource, Action::Update).await {
            return Err(Failure::NotAllowed);
        }
        let id = resource.id(id).ok_or(Failure::NotFound)?;
        for other in [
            &mut movement.parent,
            &mut movement.from,
            &mut movement.before,
            &mut movement.after,
        ] {
            if let Some(sent) = *other {
                *other = Some(resource.cast(sent).ok_or(Failure::NotFound)?);
            }
        }
        let visible = self.tree_rows(&resource, &movement.scope).await?;
        let db = &self.ctx.db;
        let row = resource
            .repo
            .find(db, id, &visible)
            .await?
            .ok_or(Failure::NotFound)?;
        let current = resource.repo.read_id(&tree.parent, &row);
        let shown = match current {
            Some(parent) => resource
                .repo
                .find(db, parent, &visible)
                .await?
                .map(|_| parent),
            None => None,
        };
        if shown != movement.from {
            return Err(Failure::Stale);
        }
        // Staying at the top keeps a parent this user can't see.
        let moved = movement.parent != shown;
        let invalid = |column: &str| {
            let message = self.messages.t("tree.invalid", &[]);
            Failure::Invalid(Map::from_iter([(column.to_owned(), message.into())]))
        };
        let anchored = movement.before.is_some() || movement.after.is_some();
        let order = tree.order.as_deref().filter(|order| {
            resource
                .fields
                .iter()
                .any(|f| f.key == *order && f.writable() && !f.lock_on_edit)
        });
        if (order.is_none() && anchored) || (movement.before.is_some() && movement.after.is_some())
        {
            return Err(invalid(&tree.parent));
        }
        if movement.parent == Some(id) {
            return Err(Failure::Invalid(Map::from_iter([(
                tree.parent.clone(),
                self.messages.t("tree.cycle", &[]).into(),
            )])));
        }

        let mut input = Map::new();
        if moved {
            let parent = movement.parent.map_or(Value::Null, Value::from);
            input.insert(tree.parent.clone(), parent);
        }
        let mut siblings = Vec::new();
        if let Some(order) = order.filter(|_| moved || anchored) {
            let mut query = resource.everything();
            query.rows = visible.clone();
            query.sort = vec![(order.to_owned(), false)];
            query.filters.push(match movement.parent {
                Some(parent) => (tree.parent.clone(), Filter::Equals(parent.into())),
                None => (
                    String::new(),
                    Filter::Matches(self.tree_top(&resource, &visible)?),
                ),
            });
            let count = resource.repo.count(db, &query).await?;
            let mut rows = resource.repo.rows(db, &query, 0, count).await?;
            let is = |row: &Value, id: Id| resource.row_id(row) == Some(id);
            rows.retain(|other| !is(other, id));
            let place = |anchor: Id| rows.iter().position(|other| is(other, anchor));
            let at = match (movement.before, movement.after) {
                (Some(before), _) => place(before).ok_or(Failure::Stale)?,
                (None, Some(after)) => place(after).ok_or(Failure::Stale)? + 1,
                (None, None) => rows.len(),
            };
            let held: Vec<Option<i128>> = rows.iter().map(|other| whole(&other[order])).collect();
            let range = resource
                .repo
                .integer_range(order)
                .ok_or(Failure::NotFound)?;
            let (position, others) =
                positions(&held, at, whole(&row[order]), range).ok_or_else(|| invalid(order))?;
            if whole(&row[order]) != Some(position) {
                input.insert(order.to_owned(), number(position));
            }
            for (index, position) in others {
                let other = resource.row_id(&rows[index]).ok_or(Failure::Stale)?;
                let old = rows[index][order].clone();
                siblings.push((other, order.to_owned(), old, number(position)));
            }
        }
        if input.is_empty() && siblings.is_empty() {
            return Ok(());
        }

        let mut wanted = input.clone();
        if let Some(version) = movement.version {
            wanted.insert("_version".into(), version);
        }
        let mut plan = self
            .plan_update(
                name,
                &resource.address(id),
                &wanted,
                Write::Patch,
                None,
                &[],
            )
            .await?;
        // A field they may not write is left out of the plan, not refused.
        if input.iter().any(|(key, value)| !written(&plan, key, value)) {
            return Err(Failure::RecordNotAllowed);
        }
        if plan.resource.repo.read_id(&tree.parent, &plan.before) != current {
            return Err(Failure::Stale);
        }
        for column in input.keys() {
            let held = row[column].clone();
            plan.expected.push((column.clone(), held));
        }
        siblings.sort_unstable_by_key(|(other, ..)| *other);
        let mut plans = vec![plan];
        for (other, column, old, new) in siblings {
            let input = Map::from_iter([(column.clone(), new.clone())]);
            let mut plan = self
                .plan_update(
                    name,
                    &resource.address(other),
                    &input,
                    Write::Patch,
                    None,
                    &[],
                )
                .await?;
            if plan.before[&column] != old {
                return Err(Failure::Stale);
            }
            if !written(&plan, &column, &new) {
                return Err(Failure::RecordNotAllowed);
            }
            plan.expected.push((column, old));
            plans.push(plan);
        }
        for plan in &mut plans {
            if let Some(lock) = &plan.whole.lock {
                let version = plan.before[lock].clone();
                plan.expected.push((lock.clone(), version));
            }
        }
        let transaction = db.begin().await?;
        let ids: Vec<Id> = plans.iter().map(|plan| plan.id).collect();
        match plans[0].reparents() {
            Some(parent) => {
                self.check_cycle(&plans[0], parent, &ids, &transaction)
                    .await?;
            }
            None => {
                self.hold(plans[0].whole, ids, &transaction).await?;
            }
        }
        let mut saved = Vec::with_capacity(plans.len());
        for plan in &mut plans {
            saved.push(self.update_in(plan, &transaction).await?);
        }
        transaction.commit().await?;
        for (plan, row) in plans.into_iter().zip(saved) {
            self.finish_update(plan, row).await?;
        }
        Ok(())
    }

    /// The records of a tree this user is shown in `scope`.
    pub async fn tree_rows(&self, resource: &Resource, scope: &str) -> Result<Rows, Failure> {
        let rows = resource.listed(resource.live(&self.rows(resource).await));
        if scope.is_empty() {
            return Ok(rows);
        }
        let condition = resource.condition_of(scope).ok_or(Failure::NotFound)?;
        Ok(rows.and(condition))
    }

    /// The records at the top: those with no parent, or one that isn't shown.
    pub fn tree_top(
        &self,
        resource: &Resource,
        visible: &Rows,
    ) -> Result<sea_orm::Condition, Failure> {
        let parent = &resource.tree.as_ref().ok_or(Failure::NotFound)?.parent;
        let shown = resource.repo.ids_where(
            self.ctx.db.get_database_backend(),
            "id",
            &Filter::Present(true),
            visible,
        )?;
        Ok(sea_orm::Condition::any()
            .add(Expr::col(Alias::new(parent)).is_null())
            .add(Expr::col(Alias::new(parent)).not_in_subquery(shown)))
    }
}

/// Two moves that want each other's records end here, not in a 500.
fn busy(error: DbErr) -> Failure {
    tracing::warn!(target: "loco_rs::station", %error, "a tree move couldn't be checked");
    Failure::Stale
}

fn written(plan: &Planned<'_>, key: &str, value: &Value) -> bool {
    plan.input
        .get(key)
        .is_some_and(|held| held == value || Id::guess(held) == Id::guess(value))
}

fn whole(value: &Value) -> Option<i128> {
    let signed = value.as_i64().map(i128::from);
    signed.or_else(|| value.as_u64().map(i128::from))
}

fn number(position: i128) -> Value {
    i64::try_from(position).map_or_else(|_| Value::from(position as u64), Value::from)
}

/// The position a record takes at index `at` among `others`, in order, and the
/// ones that have to make room, by index. `None` if the column can't hold them.
///
/// As few as possible are written: none if there's a gap, else those up to the
/// next gap. Where positions are missing or shared, all are numbered afresh.
fn positions(
    others: &[Option<i128>],
    at: usize,
    current: Option<i128>,
    (min, max): (i128, i128),
) -> Option<(i128, Vec<(usize, i128)>)> {
    let first = min.max(1);
    let ordered = others[..at]
        .iter()
        .try_fold(None, |last: Option<i128>, position| {
            position
                .filter(|position| last.is_none_or(|last| *position > last))
                .map(Some)
        });
    let Some(previous) = ordered else {
        let numbered = |index: usize| first + index as i128;
        let changes = (0..others.len())
            .map(|index| (index, numbered(index + usize::from(index >= at))))
            .filter(|(index, position)| others[*index] != Some(*position))
            .collect();
        return (numbered(others.len()) <= max).then(|| (numbered(at), changes));
    };
    let next = others.get(at).copied().flatten();
    let fits = |position: i128| {
        previous.is_none_or(|previous| position > previous)
            && others
                .get(at)
                .is_none_or(|_| next.is_some_and(|next| position < next))
    };
    let position = match current.filter(|current| fits(*current)) {
        Some(current) => current,
        None => match (previous, next) {
            (Some(previous), _) => previous + 1,
            (None, Some(next)) => (next - 1).max(first),
            (None, None) => first,
        },
    };
    let mut last = position;
    let mut changes = Vec::new();
    for (index, held) in others.iter().enumerate().skip(at) {
        if held.is_some_and(|held| held > last) {
            break;
        }
        last += 1;
        changes.push((index, last));
    }
    (last <= max).then_some((position, changes))
}

#[cfg(test)]
mod tests {
    use super::positions;

    const RANGE: (i128, i128) = (i32::MIN as i128, i32::MAX as i128);

    #[test]
    fn a_gap_takes_the_record_without_touching_others() {
        let held = [Some(10), Some(20)];
        assert_eq!(positions(&held, 1, None, RANGE), Some((11, vec![])));
        assert_eq!(positions(&held, 1, Some(15), RANGE), Some((15, vec![])));
        assert_eq!(positions(&held, 2, None, RANGE), Some((21, vec![])));
        assert_eq!(positions(&held, 0, None, RANGE), Some((9, vec![])));
        assert_eq!(positions(&[], 0, Some(7), RANGE), Some((7, vec![])));
    }

    #[test]
    fn only_those_up_to_the_next_gap_move_along() {
        let held = [Some(1), Some(2), Some(3), Some(9)];
        assert_eq!(
            positions(&held, 1, None, RANGE),
            Some((2, vec![(1, 3), (2, 4)]))
        );
    }

    #[test]
    fn shared_or_missing_positions_are_numbered_afresh() {
        assert_eq!(
            positions(&[Some(0), Some(0)], 2, None, RANGE),
            Some((3, vec![(0, 1), (1, 2)]))
        );
        assert_eq!(
            positions(&[None, Some(2)], 1, None, RANGE),
            Some((2, vec![(0, 1), (1, 3)]))
        );
        assert_eq!(
            positions(&[Some(0), Some(0)], 0, None, RANGE),
            Some((1, vec![(0, 2), (1, 3)]))
        );
    }

    #[test]
    fn a_full_column_is_refused() {
        assert_eq!(positions(&[Some(1), Some(2)], 2, None, (0, 2)), None);
    }
}
