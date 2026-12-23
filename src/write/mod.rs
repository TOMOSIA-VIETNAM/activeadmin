//! Changing records. Every create, edit and delete goes through here, so each
//! one is checked and recorded the same way, whatever asked for it.
//!
//! Like `resource`, nothing in here knows about HTTP.

mod aftermath;
mod autosave;
mod delete;
mod delete_impact;
mod files;
mod held;
mod link_hooks;
mod pivots;
mod publish;
mod references;
mod revert;
mod save;
mod through;
mod unique;
mod versions;

pub(crate) use pivots::PivotWrite;
pub(crate) use revert::revertible;

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

use crate::Context;
use sea_orm::DbErr;
use serde_json::{Map, Value};

use crate::resource::repeater::every_field;
use crate::{
    i18n::Messages,
    resource::{
        relations::{self, Targets},
        Refused, Searched,
    },
    Action, ActiveAdmin, Kind, Resource, Rows,
};

/// Someone the panel has let in, and what they may do.
pub(crate) struct Actor<'a> {
    pub ctx: &'a Context,
    pub active_admin: &'a ActiveAdmin,
    pub pid: &'a str,
    /// Who is really acting, while signed in as `pid`.
    pub impersonator: Option<&'a str>,
    pub tenant: Option<&'a str>,
    /// For what they're told, in their language.
    pub messages: &'a Messages,
    /// What search engines have answered during this request.
    pub searched: &'a Searched,
}

/// Why something couldn't be done.
pub(crate) enum Failure {
    /// Not allowed to do this to this resource.
    NotAllowed,
    /// No such thing, as far as the user can tell.
    NotFound,
    /// Allowed in general, but not for this record.
    RecordNotAllowed,
    /// Messages by field, already translated.
    Invalid(Map<String, Value>),
    /// Saving would put the record outside the rows the user may reach.
    OutsideRows,
    /// The record was changed after the user last saw it.
    Stale,
    /// What is being taken back has been changed again since.
    Outdated,
    /// The database already has such a record, and doesn't say which field.
    Duplicate,
    /// A `before_` hook said no, with this message.
    Rejected(String),
    /// Can't delete: `count` rows of `by` point at the record.
    InUse {
        by: Box<Resource>,
        count: u64,
    },
    /// Same, but the user may not know what points at it.
    InUseHidden,
    Database(DbErr),
}

impl From<DbErr> for Failure {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}

impl<'a> Actor<'a> {
    pub(crate) async fn may(&self, resource: &Resource, action: Action) -> bool {
        resource.allows(self.ctx, self.pid, action).await
    }

    /// The resource called `name`, if they may do `action` with it, with only
    /// the fields they may see.
    pub(crate) async fn resource(
        &self,
        name: &str,
        action: Action,
    ) -> Result<Cow<'a, Resource>, Failure> {
        let resource =
            relations::find(&self.active_admin.resources, name).ok_or(Failure::NotFound)?;
        if self.may(resource, action).await {
            let theirs = resource.for_user(self.ctx, self.pid).await;
            Ok(self.with_through(theirs).await)
        } else {
            Err(Failure::NotAllowed)
        }
    }

    /// Why `before_save` said no, as they're told.
    pub(crate) fn refused(&self, resource: &Resource, refused: Refused) -> Failure {
        match refused {
            Refused::ByApp(message) => Failure::Rejected(message),
            Refused::Fields(errors) => Failure::Invalid(resource.explain(errors, self.messages)),
            // A bug in the app: logged like any other the database finds.
            Refused::UnknownColumn(column) => Failure::Database(DbErr::Custom(format!(
                "before_save set `{column}`, which isn't a column"
            ))),
        }
    }

    /// Refuse if the resource's rule says this record is off limits.
    pub(crate) async fn check_record(
        &self,
        resource: &Resource,
        action: Action,
        record: &Value,
    ) -> Result<(), Failure> {
        if resource
            .allows_record(self.ctx, self.pid, action, record)
            .await
        {
            Ok(())
        } else {
            Err(Failure::RecordNotAllowed)
        }
    }

    /// The resource with all its fields, whoever is asking.
    fn whole(&self, resource: &Resource) -> Result<&'a Resource, Failure> {
        relations::find(&self.active_admin.resources, &resource.name).ok_or(Failure::NotFound)
    }

    /// The rows of `resource` they may reach.
    pub(crate) async fn rows(&self, resource: &Resource) -> Rows {
        resource.rows_for(self.ctx, self.pid, self.tenant).await
    }

    /// The same, for each resource `owner` points to.
    pub(crate) async fn target_rows<'o>(&self, owner: &'o Resource) -> Targets<'o> {
        let mut targets = Targets::new();
        for (_, field) in every_field(&owner.fields) {
            let Some(target) = &field.target else {
                continue;
            };
            if let Some(other) = relations::find(&self.active_admin.resources, &target.resource) {
                targets.insert(target.resource.as_str(), self.rows(other).await);
            }
        }
        targets
    }

    /// Names of the resources `owner` points to that they may not read.
    pub(crate) async fn hidden_targets<'o>(&self, owner: &'o Resource) -> HashSet<&'o str> {
        let mut hidden = HashSet::new();
        for (_, field) in every_field(&owner.fields) {
            let Some(target) = &field.target else {
                continue;
            };
            if let Some(other) = relations::find(&self.active_admin.resources, &target.resource) {
                if !self.may(other, Action::Read).await {
                    hidden.insert(target.resource.as_str());
                }
            }
        }
        hidden
    }

    /// Whether they may see `column` of `resource`, given as declared. One
    /// that isn't a field was chosen by the app, so it may be shown.
    pub(crate) async fn sees_column(&self, resource: &Resource, column: &str) -> bool {
        let Some(field) = resource.fields.iter().find(|f| f.key == column) else {
            return true;
        };
        if matches!(field.kind, Kind::Hidden | Kind::Password) {
            return false;
        }
        // Kept from nobody, so there's nothing to ask the app.
        if field.see.is_none() && field.section.is_none() && field.column.is_none() {
            return true;
        }
        let theirs = resource.for_user(self.ctx, self.pid).await;
        theirs.fields.iter().any(|f| f.key == column)
    }

    /// Addresses of the fields of `owner` pointing at records whose names they
    /// may not see. Those are called by their ids.
    pub(crate) async fn unnamed_fields(&self, owner: &Resource) -> HashSet<String> {
        let mut asked: HashMap<(&str, &str), bool> = HashMap::new();
        let mut unnamed = HashSet::new();
        for (address, field) in every_field(&owner.fields) {
            let Some(target) = &field.target else {
                continue;
            };
            let Some(other) = relations::find(&self.active_admin.resources, &target.resource)
            else {
                continue;
            };
            // A record link is worded by the title.
            let column = match field.kind {
                Kind::RecordLink => other.title.as_deref(),
                _ => Some(target.display.as_str()),
            };
            let Some(column) = column else {
                continue;
            };
            let key = (other.name.as_str(), column);
            let known = asked.get(&key).copied();
            let seen = match known {
                Some(seen) => seen,
                None => self.sees_column(other, column).await,
            };
            asked.insert(key, seen);
            if !seen {
                unnamed.insert(address);
            }
        }
        unnamed
    }
}
