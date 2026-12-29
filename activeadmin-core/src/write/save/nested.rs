//! Plan the submitted child rows, then write the entire form in one transaction.

use std::collections::HashSet;

use sea_orm::{DatabaseTransaction, TransactionTrait};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Actor, Failure, New, Planned, UpdateScope, Write};
use crate::{
    repo::Written,
    resource::relations::{self, AssocAction},
    Action, Id, Resource, Rows,
};

#[derive(Deserialize)]
struct Group {
    resource: String,
    key: String,
    rows: Vec<ChildInput>,
}

#[derive(Deserialize)]
struct ChildInput {
    id: Option<Id>,
    #[serde(default)]
    values: Map<String, Value>,
    #[serde(default)]
    delete: bool,
}

struct Child<'a> {
    path: String,
    key: String,
    plan: Change<'a>,
}

enum Change<'a> {
    Create(Box<New<'a>>),
    Update(Box<Planned<'a>>),
    Delete(Box<Deletion<'a>>),
}

impl Change<'_> {
    /// The unique fields this row gives a value that an earlier row of its
    /// group already gave, as noted in `taken`.
    fn repeats(&self, taken: &mut HashSet<(String, String)>) -> Vec<String> {
        let (resource, input, before) = match self {
            Self::Create(plan) => (plan.whole, &plan.input, None),
            Self::Update(plan) => (plan.whole, &plan.input, Some(&plan.before)),
            Self::Delete(_) => return Vec::new(),
        };
        let mut repeated = Vec::new();
        for field in &resource.fields {
            let Some(unique) = &field.constraints.unique else {
                continue;
            };
            let columns = std::iter::once(&field.key).chain(&unique.within);
            let changed = columns.clone().any(|column| {
                input
                    .get(column)
                    .is_some_and(|new| before.is_none_or(|old| old[column] != *new))
            });
            let held: Vec<Value> = columns
                .map(|column| {
                    let value = input.get(column).or_else(|| before.map(|old| &old[column]));
                    value.cloned().unwrap_or_default()
                })
                .collect();
            if !changed || held[0].is_null() || held[0] == "" {
                continue;
            }
            if !taken.insert((field.key.clone(), Value::from(held).to_string())) {
                repeated.push(field.key.clone());
            }
        }
        repeated
    }
}

struct Deletion<'a> {
    resource: &'a Resource,
    id: Id,
    reach: Rows,
    before: Value,
    expected: Vec<(String, Value)>,
}

impl<'a> Actor<'a> {
    pub(super) async fn create_with_children(
        &self,
        name: &str,
        input: &Map<String, Value>,
        nested: &Value,
    ) -> Result<Value, Failure> {
        let mut parent = self.plan_create(name, input, None, &[]).await?;
        let mut children = self.plan_children(&parent.resource, None, nested).await?;
        let transaction = self.ctx.db.begin().await?;
        let row = self.create_in(&mut parent, &transaction).await?;
        let id = parent.whole.row_id(&row).ok_or(Failure::NotFound)?;
        let written = self.write_children(id, &mut children, &transaction).await?;
        transaction.commit().await?;
        self.finish_children(children, written).await?;
        self.finish_create(parent, row).await
    }

    pub(super) async fn update_with_children(
        &self,
        name: &str,
        id: &str,
        input: &Map<String, Value>,
        write: Write,
        nested: &Value,
        scope: Option<UpdateScope<'_>>,
    ) -> Result<Value, Failure> {
        let mut parent = self.plan_update(name, id, input, write, scope, &[]).await?;
        let mut children = self
            .plan_children(&parent.resource, Some(parent.id), nested)
            .await?;
        parent.expected.push(("id".into(), parent.id.into()));
        if let Some(column) = &parent.whole.lock {
            if parent.expected.iter().all(|(key, _)| key != column) {
                parent
                    .expected
                    .push((column.clone(), parent.before[column].clone()));
            }
        }
        let transaction = self.ctx.db.begin().await?;
        let row = self.update_in(&mut parent, &transaction).await?;
        let written = self
            .write_children(parent.id, &mut children, &transaction)
            .await?;
        transaction.commit().await?;
        self.finish_children(children, written).await?;
        self.finish_update(parent, row).await
    }

    async fn plan_children(
        &self,
        parent: &Resource,
        parent_id: Option<Id>,
        input: &Value,
    ) -> Result<Vec<Child<'a>>, Failure> {
        let groups: Vec<Group> = serde_json::from_value(input.clone())
            .map_err(|_| self.nested_error("_nested", "nested.invalid"))?;
        let mut declared = HashSet::new();
        let mut touched = HashSet::new();
        let mut plans = Vec::new();
        let mut errors = Map::new();
        if parent.saves_itself()
            || parent
                .fields
                .iter()
                .any(|field| field.through.is_some() && field.writable())
        {
            return Err(self.nested_error("_nested", "nested.invalid"));
        }
        for (group_index, group) in groups.into_iter().enumerate() {
            let group_path = format!("_nested.{group_index}");
            let relation = parent
                .has_many
                .iter()
                .find(|relation| relation.resource == group.resource && relation.key == group.key)
                .ok_or_else(|| self.nested_error(&group_path, "nested.invalid"))?;
            let Some(options) = relation.nested else {
                return Err(self.nested_error(&group_path, "nested.invalid"));
            };
            if !relation
                .permits(self.ctx, self.pid, AssocAction::View)
                .await
            {
                return Err(Failure::NotAllowed);
            }
            let may_create = relation
                .permits(self.ctx, self.pid, AssocAction::Create)
                .await;
            let may_destroy = relation
                .permits(self.ctx, self.pid, AssocAction::Destroy)
                .await;
            let allowed = self.resource(&group.resource, Action::Read).await?;
            if !allowed.fields.iter().any(|field| field.key == group.key) {
                return Err(Failure::NotAllowed);
            }
            if !declared.insert((group.resource.clone(), group.key.clone())) {
                return Err(self.nested_error(&group_path, "nested.invalid"));
            }
            let removed = group.rows.iter().filter(|row| row.delete).count();
            let limit = usize::from(options.limit);
            if removed > limit || group.rows.len() - removed > limit {
                return Err(self.nested_error(&group_path, "nested.limit"));
            }
            // What the rows deleted for good hold is free for the others.
            let mut leaving = Vec::new();
            for row in group.rows.iter().filter(|row| row.delete) {
                let Some(id) = row.id.and_then(|id| allowed.cast(id)) else {
                    continue;
                };
                if allowed.trash.is_none() && may_destroy {
                    let reach = self.rows(&allowed).await;
                    if let Some(before) = allowed.repo.find(&self.ctx.db, id, &reach).await? {
                        leaving.push(before);
                    }
                }
            }
            let mut taken = HashSet::new();
            for (index, mut input) in group.rows.into_iter().enumerate() {
                let path = format!("{group_path}.{index}");
                if let Some(id) = input.id {
                    let id = allowed.cast(id);
                    input.id = Some(id.ok_or_else(|| self.nested_error(&path, "nested.invalid"))?);
                }
                if (input.delete && !may_destroy) || (input.id.is_none() && !may_create) {
                    return Err(Failure::NotAllowed);
                }
                if let Some(id) = input.id {
                    if !touched.insert((allowed.repo.table(), id)) {
                        return Err(self.nested_error(&path, "nested.invalid"));
                    }
                }
                match self
                    .plan_child(&group.resource, &group.key, parent_id, input, &leaving)
                    .await
                {
                    Ok(plan) => {
                        // The database can't yet see the other rows of this save.
                        for field in plan.repeats(&mut taken) {
                            let message = self.taken(&allowed, &field);
                            errors.insert(format!("{path}.{field}"), message);
                        }
                        plans.push(Child {
                            path,
                            key: group.key.clone(),
                            plan,
                        });
                    }
                    Err(failure) => match self.child_failure(&path, failure) {
                        Failure::Invalid(fields) => errors.extend(fields),
                        other => return Err(other),
                    },
                }
            }
        }
        if errors.is_empty() {
            Ok(plans)
        } else {
            Err(Failure::Invalid(errors))
        }
    }

    async fn plan_child(
        &self,
        name: &str,
        key: &str,
        parent: Option<Id>,
        mut input: ChildInput,
        leaving: &[Value],
    ) -> Result<Change<'a>, Failure> {
        input.values.remove(key);
        let Some(id) = input.id else {
            if input.delete {
                return Err(Failure::NotFound);
            }
            let pending = match parent {
                Some(parent) => {
                    input.values.insert(key.to_string(), parent.into());
                    None
                }
                None => Some(key),
            };
            let plan = self
                .plan_create(name, &input.values, pending, leaving)
                .await?;
            if let Some(parent) = parent {
                let chosen = plan.input.get(key);
                if chosen.and_then(|value| plan.resource.repo.id_as(key, value)) != Some(parent) {
                    return Err(Failure::RecordNotAllowed);
                }
            }
            return Ok(Change::Create(Box::new(plan)));
        };
        let parent = parent.ok_or(Failure::NotFound)?;
        let child = self.resource(name, Action::Read).await?;
        let address = child.address(id);
        if input.delete {
            return self
                .plan_child_delete(name, key, parent, &address)
                .await
                .map(|plan| Change::Delete(Box::new(plan)));
        }
        let child = self.resource(name, Action::Read).await?;
        let reach = self
            .rows(&child)
            .await
            .and(relations::children_of(key, parent));
        let id = child.id(&address).ok_or(Failure::NotFound)?;
        child
            .repo
            .find(&self.ctx.db, id, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        let mut plan = self
            .plan_update(name, &address, &input.values, Write::Patch, None, leaving)
            .await?;
        if plan.resource.repo.read_id(key, &plan.before) != Some(parent)
            || plan
                .input
                .get(key)
                .is_some_and(|value| plan.resource.repo.id_as(key, value) != Some(parent))
        {
            return Err(Failure::RecordNotAllowed);
        }
        plan.expected.push((key.to_string(), parent.into()));
        Ok(Change::Update(Box::new(plan)))
    }

    async fn plan_child_delete(
        &self,
        name: &str,
        key: &str,
        parent: Id,
        id: &str,
    ) -> Result<Deletion<'a>, Failure> {
        let (resource, id, reach, before) = self.doomed(name, id, Action::Delete).await?;
        if resource.repo.read_id(key, &before) != Some(parent) || resource.trashed(&before) {
            return Err(Failure::NotFound);
        }
        self.check_not_held(resource, id).await?;
        if resource.trash.is_none() {
            self.check_unused(resource, id).await?;
        }
        resource
            .deleting(self.ctx, self.pid, &before)
            .await
            .map_err(Failure::Rejected)?;
        let reach = reach.and(relations::children_of(key, parent));
        let expected = vec![(key.to_string(), parent.into())];
        Ok(Deletion {
            resource,
            id,
            reach,
            before,
            expected,
        })
    }

    async fn write_children(
        &self,
        parent: Id,
        children: &mut [Child<'a>],
        transaction: &DatabaseTransaction,
    ) -> Result<Vec<Value>, Failure> {
        let mut rows = Vec::with_capacity(children.len());
        for child in children {
            let result = match &mut child.plan {
                Change::Create(plan) => {
                    plan.input.insert(child.key.clone(), parent.into());
                    self.create_in(plan, transaction).await
                }
                Change::Update(plan) => self.update_in(plan, transaction).await,
                Change::Delete(plan) => self
                    .remove_in(plan, transaction)
                    .await
                    .map(|()| Value::Null),
            };
            rows.push(result.map_err(|error| self.child_failure(&child.path, error))?);
        }
        Ok(rows)
    }

    async fn remove_in(
        &self,
        plan: &Deletion<'a>,
        transaction: &DatabaseTransaction,
    ) -> Result<(), Failure> {
        let resource = plan.resource;
        if let Some(trash) = &resource.trash {
            let mut input = Map::from_iter([(trash.clone(), resource.now(trash))]);
            if let Some(lock) = &resource.lock {
                input.insert(
                    lock.clone(),
                    resource.next_version(lock, Some(&plan.before)),
                );
            }
            return match resource
                .repo
                .update_in(transaction, plan.id, input, &plan.reach, &plan.expected)
                .await?
            {
                Written::Saved(_) => Ok(()),
                Written::Outside => Err(Failure::OutsideRows),
                Written::NotFound | Written::Stale => Err(Failure::Stale),
            };
        }
        relations::unlink(transaction, &self.active_admin.resources, resource, plan.id).await?;
        if resource
            .repo
            .delete(transaction, plan.id, &plan.reach)
            .await?
        {
            Ok(())
        } else {
            Err(Failure::Stale)
        }
    }

    async fn finish_children(
        &self,
        children: Vec<Child<'a>>,
        rows: Vec<Value>,
    ) -> Result<(), Failure> {
        for (child, row) in children.into_iter().zip(rows) {
            match child.plan {
                Change::Create(plan) => {
                    self.finish_create(*plan, row).await?;
                }
                Change::Update(plan) => {
                    self.finish_update(*plan, row).await?;
                }
                Change::Delete(plan) => {
                    if plan.resource.trash.is_some() {
                        self.note(plan.resource, plan.id, "delete", None).await;
                        self.announce(plan.resource, plan.id, "delete", &plan.before)
                            .await;
                        plan.resource
                            .deleted(self.ctx, self.pid, &plan.before)
                            .await;
                    } else {
                        self.gone(plan.resource, plan.id, &plan.before).await;
                    }
                }
            }
        }
        Ok(())
    }

    fn nested_error(&self, path: &str, message: &str) -> Failure {
        Failure::Invalid(Map::from_iter([(
            path.to_string(),
            self.messages.t(message, &[]).into(),
        )]))
    }

    fn child_failure(&self, path: &str, failure: Failure) -> Failure {
        match failure {
            Failure::Invalid(fields) => Failure::Invalid(
                fields
                    .into_iter()
                    .map(|(key, message)| (format!("{path}.{key}"), message))
                    .collect(),
            ),
            Failure::Rejected(message) => {
                Failure::Invalid(Map::from_iter([(path.to_string(), message.into())]))
            }
            Failure::NotAllowed | Failure::RecordNotAllowed => {
                self.nested_error(path, "errors.record_not_allowed")
            }
            Failure::NotFound | Failure::Stale | Failure::Outdated => {
                self.nested_error(path, "errors.stale")
            }
            Failure::OutsideRows => self.nested_error(path, "errors.outside_rows"),
            Failure::Duplicate => self.nested_error(path, "errors.duplicate"),
            Failure::InUse { .. } | Failure::InUseHidden => {
                self.nested_error(path, "errors.in_use_hidden")
            }
            Failure::Database(error) => Failure::Database(error),
        }
    }
}
