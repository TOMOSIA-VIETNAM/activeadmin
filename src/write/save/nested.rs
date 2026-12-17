//! Plan the submitted child rows, then write the entire form in one transaction.

use std::collections::HashSet;

use sea_orm::{
    sea_query::{Alias, Expr},
    DatabaseTransaction, ExprTrait, TransactionTrait,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Actor, Failure, New, Planned, Write};
use crate::{repo::Written, resource::relations, Action, Id, Resource, Rows};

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
    Create(New<'a>),
    Update(Planned<'a>),
    Delete(Deletion<'a>),
}

struct Deletion<'a> {
    resource: &'a Resource,
    id: Id,
    reach: Rows,
    before: Value,
    expected: Vec<(String, Value)>,
}

fn children_of(key: &str, id: Id) -> sea_orm::Condition {
    sea_orm::Condition::all().add(Expr::col(Alias::new(key)).eq(id))
}

impl<'a> Actor<'a> {
    pub(super) async fn create_with_children(
        &self,
        name: &str,
        input: &Map<String, Value>,
        nested: &Value,
    ) -> Result<Value, Failure> {
        let mut parent = self.plan_create(name, input, None).await?;
        let mut children = self.plan_children(&parent.resource, None, nested).await?;
        let transaction = self.ctx.db.begin().await?;
        let row = self.create_in(&mut parent, &transaction).await?;
        let id = Id::from_json(&row["id"]).ok_or(Failure::NotFound)?;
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
    ) -> Result<Value, Failure> {
        let mut parent = self.plan_update(name, id, input, write, None).await?;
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
            let options = parent
                .has_many
                .iter()
                .find(|relation| relation.resource == group.resource && relation.key == group.key)
                .and_then(|relation| relation.nested)
                .ok_or_else(|| self.nested_error(&group_path, "nested.invalid"))?;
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
            for (index, input) in group.rows.into_iter().enumerate() {
                let path = format!("{group_path}.{index}");
                if let Some(id) = input.id {
                    if !touched.insert((allowed.repo.table(), id)) {
                        return Err(self.nested_error(&path, "nested.invalid"));
                    }
                }
                match self
                    .plan_child(&group.resource, &group.key, parent_id, input)
                    .await
                {
                    Ok(plan) => plans.push(Child {
                        path,
                        key: group.key.clone(),
                        plan,
                    }),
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
            let plan = self.plan_create(name, &input.values, pending).await?;
            if let Some(parent) = parent {
                if plan.input.get(key).and_then(Id::from_json) != Some(parent) {
                    return Err(Failure::RecordNotAllowed);
                }
            }
            return Ok(Change::Create(plan));
        };
        let parent = parent.ok_or(Failure::NotFound)?;
        let address = id.to_string();
        if input.delete {
            return self
                .plan_child_delete(name, key, parent, &address)
                .await
                .map(Change::Delete);
        }
        let child = self.resource(name, Action::Read).await?;
        let reach = self.rows(&child).await.and(children_of(key, parent));
        let id = child.id(&address).ok_or(Failure::NotFound)?;
        child
            .repo
            .find(&self.ctx.db, id, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        let mut plan = self
            .plan_update(name, &address, &input.values, Write::Patch, None)
            .await?;
        if Id::from_json(&plan.before[key]) != Some(parent)
            || plan
                .input
                .get(key)
                .is_some_and(|value| Id::from_json(value) != Some(parent))
        {
            return Err(Failure::RecordNotAllowed);
        }
        plan.expected.push((key.to_string(), parent.into()));
        Ok(Change::Update(plan))
    }

    async fn plan_child_delete(
        &self,
        name: &str,
        key: &str,
        parent: Id,
        id: &str,
    ) -> Result<Deletion<'a>, Failure> {
        let (resource, id, reach, before) = self.doomed(name, id, Action::Delete).await?;
        if Id::from_json(&before[key]) != Some(parent) || resource.trashed(&before) {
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
        let reach = reach.and(children_of(key, parent));
        let expected = vec![(key.to_string(), parent.into())];
        Ok(Deletion {
            resource,
            id,
            reach,
            before,
            expected,
        })
    }

    async fn update_in(
        &self,
        plan: &mut Planned<'a>,
        transaction: &DatabaseTransaction,
    ) -> Result<Value, Failure> {
        let columns = plan.input.keys().cloned().collect::<Vec<_>>();
        let saved = plan
            .resource
            .repo
            .update_in(
                transaction,
                plan.id,
                std::mem::take(&mut plan.input),
                &plan.reach,
                &plan.expected,
            )
            .await
            .map_err(|error| self.write_failed(plan.whole, &columns, error))?;
        let row = match saved {
            Written::Saved(row) => row,
            Written::NotFound => return Err(Failure::NotFound),
            Written::Outside => return Err(Failure::OutsideRows),
            Written::Stale => return Err(Failure::Stale),
        };
        Self::links_in(transaction, &row, &mut plan.links).await?;
        Ok(row)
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
        relations::unlink(transaction, &self.station.resources, resource, plan.id).await?;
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
                    self.finish_create(plan, row).await?;
                }
                Change::Update(plan) => {
                    self.finish_update(plan, row).await?;
                }
                Change::Delete(plan) => {
                    if plan.resource.trash.is_some() {
                        self.note(plan.resource, plan.id, "delete", None).await;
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
            Failure::NotFound | Failure::Stale => self.nested_error(path, "errors.stale"),
            Failure::OutsideRows => self.nested_error(path, "errors.outside_rows"),
            Failure::Duplicate => self.nested_error(path, "errors.duplicate"),
            Failure::InUse { .. } | Failure::InUseHidden => {
                self.nested_error(path, "errors.in_use_hidden")
            }
            Failure::Database(error) => Failure::Database(error),
        }
    }
}
