use std::collections::BTreeMap;

use sea_orm::Condition;
use serde::Serialize;

use super::{Actor, Failure};
use crate::{resource::relations, Action, Id, Resource, Rows};

#[derive(Default, Serialize)]
pub(crate) struct DeleteImpact {
    pub items: Vec<Dependency>,
    pub restricted: bool,
}

#[derive(Serialize)]
pub(crate) struct Dependency {
    pub resource: String,
    pub count: u64,
}

struct Source<'a> {
    resource: &'a Resource,
    all: Condition,
    visible: Condition,
    label: Option<String>,
}

impl Actor<'_> {
    /// Preview the dependencies that can prevent these records from being deleted.
    pub async fn delete_impact(
        &self,
        name: &str,
        ids: &[Id],
        forever: bool,
    ) -> Result<DeleteImpact, Failure> {
        let owner = self.resource(name, Action::Delete).await?;
        let reach = self.rows(&owner).await;
        let db = &self.ctx.db;
        let records = owner
            .repo
            .pick(db, Some(ids.to_vec()), ids.len() as u64, &reach)
            .await?;
        if records.len() != ids.len() {
            return Err(Failure::NotFound);
        }
        for row in &records {
            self.check_record(&owner, Action::Delete, row).await?;
        }
        if owner.trash.is_some() && !forever {
            return Ok(DeleteImpact::default());
        }

        let resources = &self.active_admin.resources;
        let mut sources = BTreeMap::new();
        for source in resources {
            let fields = relations::incoming(resources, source, &owner, ids)?;
            if fields.is_empty() {
                continue;
            }
            let group = sources
                .entry(source.repo.table())
                .or_insert_with(|| Source {
                    resource: source,
                    all: Condition::any(),
                    visible: Condition::any(),
                    label: None,
                });
            let all = fields
                .iter()
                .fold(Condition::any(), |filter, (_, expression)| {
                    filter.add(expression.clone())
                });
            group.all = std::mem::replace(&mut group.all, Condition::any()).add(all);
            if !self.may(source, Action::Read).await {
                continue;
            }
            let readable = source.for_user(self.ctx, self.pid).await;
            let mut references = fields
                .into_iter()
                .filter(|(key, _)| readable.fields.iter().any(|field| field.key == *key));
            let Some((_, first)) = references.next() else {
                continue;
            };
            let visible = references
                .fold(Condition::any().add(first), |filter, (_, expression)| {
                    filter.add(expression)
                });
            let visible = match self.rows(source).await {
                Rows::All => visible,
                Rows::None => continue,
                Rows::Where(reach) => Condition::all().add(reach).add(visible),
            };
            group.visible = std::mem::replace(&mut group.visible, Condition::any()).add(visible);
            group
                .label
                .get_or_insert_with(|| self.messages.resource_label(source));
        }

        let mut impact = DeleteImpact::default();
        for source in sources.into_values() {
            let mut query = source.resource.everything();
            query.rows = Rows::Where(source.all);
            let total = source.resource.repo.count(db, &query).await?;
            if total == 0 {
                continue;
            }
            let mut visible = 0;
            if let Some(resource) = source.label {
                query.rows = Rows::Where(source.visible);
                visible = source.resource.repo.count(db, &query).await?;
                if visible > 0 {
                    impact.items.push(Dependency {
                        resource,
                        count: visible,
                    });
                }
            }
            impact.restricted |= visible < total;
        }
        Ok(impact)
    }
}
