use std::collections::{HashMap, HashSet};

use sea_orm::DbErr;
use serde_json::{Map, Value};

use crate::{
    resource::{
        relations,
        repeater::{every_field, split_address},
        Target,
    },
    Action, Id, Resource, Rows,
};

use super::Actor;

/// Keeps a lookup below the database's limit of bound values.
const BATCH: usize = 10_000;

impl Actor<'_> {
    pub(crate) async fn reference_target(&self, target: &Target) -> Option<&Resource> {
        let resource = relations::find(&self.active_admin.resources, &target.resource)?;
        if !self.may(resource, Action::Read).await {
            return None;
        }
        let visible = resource.for_user(self.ctx, self.pid).await;
        let hidden = resource
            .fields
            .iter()
            .any(|field| field.key == target.display)
            && !visible
                .fields
                .iter()
                .any(|field| field.key == target.display);
        (!hidden).then_some(resource)
    }

    pub(crate) async fn label_references(
        &self,
        resource: &Resource,
        rows: &mut [Value],
    ) -> Result<(), DbErr> {
        for field in &resource.fields {
            let Some(reference) = &field.reference else {
                continue;
            };
            for target in &reference.targets {
                let Some(other) = self.reference_target(target).await else {
                    continue;
                };
                let matching = |row: &Value| {
                    reference
                        .selection(&reference.value_at(field, row))
                        .filter(|(selected, _)| selected.resource == target.resource)
                        .and_then(|(_, id)| other.cast(id))
                };
                let ids: HashSet<_> = rows.iter().filter_map(matching).collect();
                if ids.is_empty() {
                    continue;
                }
                let reach = other.live(&self.rows(other).await);
                let found = other
                    .repo
                    .pick(&self.ctx.db, Some(ids.into_iter().collect()), 0, &reach)
                    .await?;
                let labels: HashMap<_, _> = found
                    .into_iter()
                    .filter_map(|row| {
                        let id = other.row_id(&row)?;
                        Some((id, row[&target.display].clone()))
                    })
                    .collect();
                for row in &mut *rows {
                    if let Some((id, label)) =
                        matching(row).and_then(|id| labels.get_key_value(&id))
                    {
                        row["_references"][&field.key] =
                            serde_json::json!({"type": target.resource, "id": id});
                        row["_labels"][&field.key] = label.clone();
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn hide_unseen_references(
        &self,
        resource: &Resource,
        entries: &mut [Value],
    ) -> Result<(), DbErr> {
        for field in &resource.fields {
            let Some(reference) = &field.reference else {
                continue;
            };
            let mut visible = HashMap::new();
            for target in &reference.targets {
                let Some(other) = self.reference_target(target).await else {
                    continue;
                };
                let ids: HashSet<_> = entries
                    .iter()
                    .filter_map(|entry| entry["changes"][&field.key].as_array())
                    .flatten()
                    .filter_map(|value| reference.selection(value))
                    .filter(|(selected, _)| selected.resource == target.resource)
                    .filter_map(|(_, id)| other.cast(id))
                    .collect();
                if ids.is_empty() {
                    continue;
                }
                let reach = self.rows(other).await;
                let rows = other
                    .repo
                    .pick(&self.ctx.db, Some(ids.into_iter().collect()), 0, &reach)
                    .await?;
                let labels: HashMap<_, _> = rows
                    .into_iter()
                    .filter_map(|row| Some((other.row_id(&row)?, row[&target.display].clone())))
                    .collect();
                visible.insert(target.resource.as_str(), (other.id_kind(), labels));
            }
            for entry in &mut *entries {
                if let Some(sides) = entry["changes"][&field.key].as_array_mut() {
                    for side in sides {
                        *side = reference
                            .selection(side)
                            .and_then(|(target, id)| {
                                let (kind, labels) = visible.get(target.resource.as_str())?;
                                labels.get(&kind.cast(id)?)
                            })
                            .cloned()
                            .unwrap_or(Value::Null);
                    }
                }
            }
        }
        Ok(())
    }

    /// Errors, by item, for what a `belongs_to` among the fields of items
    /// points to that isn't on offer. One query for each field, however many
    /// items there are.
    pub(super) async fn item_reference_errors(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
        before: Option<&Value>,
        targets: &relations::Targets<'_>,
    ) -> Result<Map<String, Value>, DbErr> {
        let mut errors = Map::new();
        for (address, field) in every_field(&resource.fields) {
            let (column, rest) = split_address(&address);
            let (false, Some(target)) = (rest.is_empty(), &field.target) else {
                continue;
            };
            let Some(list) = resource.field_at(column).filter(|list| list.writable()) else {
                continue;
            };
            let Some(value) = input.get(column) else {
                continue;
            };
            let Some(other) = relations::find(&self.active_admin.resources, &target.resource)
            else {
                continue;
            };
            let kind = other.id_kind();
            // What can't be an id there is kept, to be refused below.
            let mut chosen: Vec<(String, Option<Id>)> = list
                .placed_under(value, rest)
                .into_iter()
                .filter(|(_, value)| !value.is_null() && *value != "")
                .map(|(path, value)| (path, kind.read(value)))
                .collect();
            if chosen.is_empty() {
                continue;
            }
            let condition = resource.offered(field, self.ctx, self.pid, before).await;
            let reach = targets.get(target.resource.as_str());
            let mut offered = other.listed(other.live(reach.unwrap_or(&Rows::None)));
            let limited = !matches!(offered, Rows::All) || condition.is_some();
            // What some item already pointed at may stay, as a field of the
            // record may.
            if let (Some(before), true) = (before, limited) {
                let held: HashSet<Id> = list
                    .values_under(&before[column], rest)
                    .into_iter()
                    .filter_map(|value| kind.read(value))
                    .collect();
                chosen.retain(|(_, id)| !id.is_some_and(|id| held.contains(&id)));
            }
            if let Some(condition) = condition {
                offered = offered.and(condition);
            }
            let wanted: HashSet<Id> = chosen.iter().filter_map(|(_, id)| *id).collect();
            let mut found = HashSet::new();
            for batch in wanted.into_iter().collect::<Vec<_>>().chunks(BATCH) {
                let rows = other
                    .repo
                    .pick(
                        &self.ctx.db,
                        Some(batch.to_vec()),
                        batch.len() as u64,
                        &offered,
                    )
                    .await?;
                found.extend(rows.iter().filter_map(|row| other.row_id(row)));
            }
            let label = self.messages.address_label(resource, &address, field);
            for (path, _) in chosen
                .into_iter()
                .filter(|(_, id)| !id.is_some_and(|id| found.contains(&id)))
            {
                let message = self
                    .messages
                    .t("errors.missing_reference", &[("field", &label)]);
                errors.insert(path, message.into());
            }
        }
        Ok(errors)
    }

    pub(super) async fn reference_errors(
        &self,
        resource: &Resource,
        input: &Map<String, Value>,
        before: Option<&Value>,
    ) -> Result<Map<String, Value>, DbErr> {
        let mut errors = Map::new();
        for field in &resource.fields {
            let Some(reference) = &field.reference else {
                continue;
            };
            let Some(value) = input.get(&field.key) else {
                continue;
            };
            if value.is_null() || before.is_some_and(|row| reference.value_at(field, row) == *value)
            {
                continue;
            }
            let mut valid = false;
            if let Some((target, id)) = reference.selection(value) {
                let id = resource
                    .repo
                    .id_kind(&field.key)
                    .and_then(|kind| kind.cast(id))
                    .filter(|id| {
                        id.as_i64().is_none_or(|id| {
                            resource
                                .repo
                                .integer_range(&field.key)
                                .is_some_and(|(min, max)| (min..=max).contains(&i128::from(id)))
                        })
                    });
                if let Some(id) = id {
                    if let Some(other) = self.reference_target(target).await {
                        let reach = self.rows(other).await;
                        let reach = other.listed(other.live(&reach));
                        valid = other.repo.find(&self.ctx.db, id, &reach).await?.is_some();
                    }
                }
            }
            if !valid {
                let label = self.messages.field_label(resource, field);
                errors.insert(
                    field.key.clone(),
                    self.messages
                        .t("errors.reference", &[("field", &label)])
                        .into(),
                );
            }
        }
        Ok(errors)
    }
}
