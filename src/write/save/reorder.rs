//! Move records using the normal edit plans and commit those plans together.

use sea_orm::TransactionTrait;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Actor, Failure, Write};
use crate::{Action, Id};

#[derive(Deserialize)]
pub(crate) struct MoveRecords {
    page: u64,
    per_page: u64,
    /// The original order, so a move made on a stale page cannot be replayed.
    ids: Vec<Id>,
    from: Id,
    to: Id,
}

impl Actor<'_> {
    pub(crate) async fn reorder(&self, name: &str, movement: MoveRecords) -> Result<(), Failure> {
        let resource = self.resource(name, Action::Read).await?;
        let Some(position) = resource.position.as_deref() else {
            return Err(Failure::NotFound);
        };
        if !self.may(&resource, Action::Update).await || resource.position_field().is_none() {
            return Err(Failure::NotAllowed);
        }
        let invalid = || {
            Failure::Invalid(Map::from_iter([(
                position.to_owned(),
                self.messages.t("reorder.invalid", &[]).into(),
            )]))
        };
        let offset = movement
            .page
            .checked_sub(1)
            .and_then(|page| page.checked_mul(movement.per_page))
            .filter(|offset| *offset <= i64::MAX as u64)
            .ok_or_else(invalid)?;
        if !resource.page_sizes().contains(&movement.per_page)
            || movement.ids.len() > movement.per_page as usize
        {
            return Err(invalid());
        }
        let ids: Vec<Id> = movement
            .ids
            .iter()
            .map(|id| resource.cast(*id))
            .collect::<Option<_>>()
            .ok_or_else(invalid)?;
        let moving = resource.cast(movement.from);
        let onto = resource.cast(movement.to);
        let from = ids.iter().position(|id| Some(*id) == moving);
        let to = ids.iter().position(|id| Some(*id) == onto);
        let (Some(from), Some(to)) = (from, to) else {
            return Err(invalid());
        };

        let mut query = resource.everything();
        query.rows = resource.listed(resource.live(&self.rows(&resource).await));
        let db = &self.ctx.db;
        let start = offset.saturating_sub(1);
        let before_page = (offset - start) as usize;
        let mut rows = resource
            .repo
            .rows(
                db,
                &query,
                start,
                movement.per_page + before_page as u64 + 1,
            )
            .await?;
        let verify_page = |rows: &[Value], start: usize| {
            let page = rows.iter().skip(start).take(movement.per_page as usize);
            page.map(|row| resource.row_id(row))
                .eq(ids.iter().copied().map(Some))
        };
        if !verify_page(&rows, before_page) {
            return Err(Failure::Stale);
        }
        if from == to {
            return Ok(());
        }

        let mut start = before_page;
        let first_changed = start + from.min(to);
        let last_changed = start + from.max(to);
        let bound_start = first_changed.saturating_sub(1);
        let bound_end = (last_changed + 2).min(rows.len());
        let slots = if distinct_positions(&rows[bound_start..bound_end], position) {
            rows.iter()
                .map(|row| row[position].clone())
                .collect::<Vec<_>>()
        } else {
            // Older records can share a position or have none. Give the list
            // distinct positions in its current order before applying the move.
            let count = resource.repo.count(db, &query).await?;
            rows = resource.repo.rows(db, &query, 0, count).await?;
            start = offset.try_into().map_err(|_| Failure::Stale)?;
            if !verify_page(&rows, start) {
                return Err(Failure::Stale);
            }
            let (min, max) = resource.repo.integer_range(position).ok_or_else(invalid)?;
            let first = min.max(1);
            if first + rows.len() as i128 - 1 > max {
                return Err(invalid());
            }
            (0..rows.len())
                .map(|index| Value::from((first + index as i128) as u64))
                .collect()
        };
        let moved = rows.remove(start + from);
        rows.insert(start + to, moved);
        let mut updates = Vec::new();
        for (row, slot) in rows.iter().zip(slots) {
            let old = &row[position];
            if old == &slot {
                continue;
            }
            let id = resource.row_id(row).ok_or(Failure::Stale)?;
            updates.push((id, old.clone(), slot));
        }
        // Overlapping requests lock rows in the same order.
        updates.sort_unstable_by_key(|(id, _, _)| *id);
        let mut plans = Vec::with_capacity(updates.len());
        for (id, old, slot) in updates {
            let input = Map::from_iter([(position.to_owned(), slot.clone())]);
            let mut plan = self
                .plan_update(name, &resource.address(id), &input, Write::Patch, None)
                .await?;
            if plan.before[position] != old {
                return Err(Failure::Stale);
            }
            if plan.input.get(position) != Some(&slot) {
                return Err(invalid());
            }
            plan.expected.push((position.to_owned(), old));
            if let Some(lock) = &resource.lock {
                plan.expected
                    .push((lock.clone(), plan.before[lock].clone()));
            }
            plans.push(plan);
        }
        let transaction = db.begin().await?;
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
}

fn distinct_positions(rows: &[Value], key: &str) -> bool {
    let mut previous = None;
    for row in rows {
        let value = &row[key];
        let Some(number) = value
            .as_i64()
            .map(i128::from)
            .or_else(|| value.as_u64().map(i128::from))
        else {
            return false;
        };
        if previous.is_some_and(|last| number <= last) {
            return false;
        }
        previous = Some(number);
    }
    true
}
