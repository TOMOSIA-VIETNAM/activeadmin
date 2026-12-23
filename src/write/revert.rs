//! Taking back one edit from the history.

use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{
    history,
    resource::{relations, Write},
    Action, Field, Kind, Resource,
};

/// Whether an edit of this field can be taken back from what the history
/// holds. Files can't: the ones an edit replaced are deleted. Neither can
/// fields the history words differently from how they're written.
fn takes_back(field: &Field) -> bool {
    field.writable()
        && field.on_show
        && !field.virtual_input
        && field.through.is_none()
        && field.reference.is_none()
        && !field.holds_files()
        && !field.any_item(|item| item.holds_files() || item.kind == Kind::RichText)
        && !matches!(field.kind, Kind::Password | Kind::Location | Kind::RichText)
}

/// Whether a history entry is an edit that `resource`, as this user has it,
/// could take back: every field it changed, or none.
pub(crate) fn revertible(resource: &Resource, action: &str, changes: &Value) -> bool {
    let Some(changes) = changes.as_object().filter(|c| !c.is_empty()) else {
        return false;
    };
    action == "update"
        && changes.iter().all(|(key, change)| {
            change.as_array().is_some_and(|sides| sides.len() == 2)
                && resource
                    .fields
                    .iter()
                    .any(|field| &field.key == key && takes_back(field))
        })
}

impl Actor<'_> {
    /// Put back what event `event` of the history changed on record `id`.
    ///
    /// Only while every field it changed still holds what the event left
    /// there: otherwise this would undo a later edit too.
    pub(crate) async fn revert(&self, name: &str, id: &str, event: i64) -> Result<Value, Failure> {
        // Reading too: whether it goes through says what the fields hold.
        self.resource(name, Action::Read).await?;
        let resource = self.resource(name, Action::Update).await?;
        let repo = self.station.history.as_ref().ok_or(Failure::NotFound)?;
        let key = resource.id(id).ok_or(Failure::NotFound)?;
        let db = &self.ctx.db;
        let reach = resource.live(&self.rows(&resource).await);
        let mut row = resource
            .repo
            .find(db, key, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        self.check_record(&resource, Action::Read, &row).await?;
        self.check_record(&resource, Action::Update, &row).await?;
        let table = history::subject(self.station.base(), resource.repo.table());
        let event = history::find(&**repo, db, table, key, event)
            .await?
            .ok_or(Failure::NotFound)?;
        let action = event["action"].as_str().unwrap_or_default();
        if !revertible(&resource, action, &event["changes"]) {
            return Err(self.cannot("history.not_revertible"));
        }
        relations::load_links(db, &resource, std::slice::from_mut(&mut row)).await?;
        let mut input = Map::new();
        for (field, change) in event["changes"].as_object().into_iter().flatten() {
            if row[field] != change[1] {
                return Err(Failure::Outdated);
            }
            input.insert(field.clone(), change[0].clone());
        }
        // With a lock column, a save that slips in after the check is refused.
        if let Some(lock) = &resource.lock {
            input.insert(lock.clone(), row[lock].clone());
        }
        let saved = self.update(name, id, &input, Write::Patch).await?;
        self.note(&resource, key, "revert", None).await;
        Ok(saved)
    }

    fn cannot(&self, message: &str) -> Failure {
        Failure::Rejected(self.messages.t(message, &[]))
    }
}
