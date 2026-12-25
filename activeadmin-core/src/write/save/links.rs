//! Many-to-many links: taking them from the input and storing them.

use sea_orm::DatabaseTransaction;
use serde_json::{Map, Value};

use super::Links;
use crate::{
    resource::relations,
    write::{Actor, Failure},
    Resource,
};

impl Actor<'_> {
    pub(super) async fn links_in(
        &self,
        transaction: &DatabaseTransaction,
        owner: &Resource,
        row: &Value,
        links: &mut Links<'_>,
    ) -> Result<(), Failure> {
        let id = owner.row_id(row).ok_or(Failure::NotFound)?;
        for (field, ids) in links.drain(..) {
            let link = field.link.as_ref().ok_or(Failure::NotFound)?;
            let changed = link.0.set_in(transaction, id, &ids).await?;
            for other in changed.removed {
                self.association_callback(
                    transaction,
                    &field.link_hooks,
                    &field.key,
                    id,
                    other,
                    false,
                )
                .await?;
            }
            for other in changed.added {
                self.association_callback(
                    transaction,
                    &field.link_hooks,
                    &field.key,
                    id,
                    other,
                    true,
                )
                .await?;
            }
        }
        Ok(())
    }

    /// Write the links of a just-saved row, and return it with them.
    pub(super) async fn save_links(
        &self,
        resource: &Resource,
        mut row: Value,
        links: Links<'_>,
    ) -> Result<Value, Failure> {
        if let Some(id) = resource.row_id(&row) {
            for (field, ids) in links {
                let link = field.link.as_ref().ok_or(Failure::NotFound)?;
                link.0.set(&self.ctx.db, id, &ids).await?;
            }
        }
        relations::load_links(&self.ctx.db, resource, std::slice::from_mut(&mut row)).await?;
        Ok(row)
    }
}

/// Whether a record and its links are written in one transaction, so that
/// neither is kept without the other. An app that writes the record itself
/// does so on a connection of its own.
pub(super) fn saved_together(resource: &Resource, links: &Links<'_>) -> bool {
    links
        .iter()
        .any(|(field, _)| field.link_hooks.configured() || !resource.saves_itself())
}

/// Pull what was typed into the inputs with no column out of validated input.
pub(super) fn take_virtual(
    resource: &Resource,
    input: &mut Map<String, Value>,
) -> Map<String, Value> {
    resource
        .fields
        .iter()
        .filter(|field| field.virtual_input)
        .filter_map(|field| Some((field.key.clone(), input.remove(&field.key)?)))
        .collect()
}

/// Pull the many-to-many ids out of validated input: they aren't columns.
pub(super) fn take_links<'a>(
    resources: &[Resource],
    resource: &'a Resource,
    input: &mut Map<String, Value>,
) -> Links<'a> {
    resource
        .fields
        .iter()
        .filter_map(|field| {
            field.link.as_ref()?;
            let value = input.remove(&field.key)?;
            let target = relations::find(resources, &field.target.as_ref()?.resource)?;
            let kind = target.id_kind();
            let ids = value
                .as_array()?
                .iter()
                .filter_map(|id| kind.read(id))
                .collect();
            Some((field, ids))
        })
        .collect()
}
