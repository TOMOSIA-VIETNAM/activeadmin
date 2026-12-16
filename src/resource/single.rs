//! A resource with one record, such as the settings of the app.

use std::str::FromStr;

use sea_orm::{ActiveModelBehavior, ActiveModelTrait, EntityTrait, IntoActiveModel, TryIntoModel};
use serde::{de::DeserializeOwned, Serialize};

use super::Resource;
use crate::{repo::Query, Rows};

impl Resource {
    /// A resource that has one record, such as the settings of the app. The
    /// menu opens it on its form, which creates the record the first time it's
    /// saved. There's no list, no deleting and no second record: creating one
    /// while there is one is refused.
    ///
    /// ```ignore
    /// Resource::singleton::<settings::Entity, settings::ActiveModel>("settings", "Settings")
    ///     .field(Field::text("site_name"))
    /// ```
    ///
    /// Everything about the fields, access, `rows`, hooks and the history is as
    /// for [`Resource::new`]. `mount` refuses what only a list has: `exportable`,
    /// scopes, `duplicate`, bulk editing and the trash.
    pub fn singleton<E, A>(name: &str, label: &str) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        let mut resource = Self::new::<E, A>(name, label);
        resource.singleton = true;
        resource
    }

    /// A query for the rows there are, whoever may reach them.
    pub(crate) fn everything(&self) -> Query {
        let mut query = self.query(&std::collections::HashMap::new());
        query.rows = Rows::All;
        query
    }

    /// A query for the first of the rows `rows` lets through.
    pub(crate) fn first_of(&self, rows: Rows) -> Query {
        let mut query = self.everything();
        query.rows = rows;
        query.sort = vec![("id".to_string(), false)];
        query
    }

    /// Why this can't have just the one record, if it can't.
    pub(crate) fn bad_singleton(&self) -> Option<&'static str> {
        if !self.singleton {
            None
        } else if self.exportable {
            Some("a singleton has no list to export")
        } else if !self.scopes.is_empty() {
            Some("a singleton has no list to have scopes")
        } else if self.copied_fields().is_some() {
            Some("a singleton can't be duplicated, it has only the one record")
        } else if self.bulk_fields().next().is_some() {
            Some("a singleton has no list to edit in bulk")
        } else if self.trash.is_some() {
            Some("a singleton can't be deleted, so it has no trash")
        } else {
            None
        }
    }
}
