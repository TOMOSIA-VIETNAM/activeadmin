//! Records someone else is editing.

use super::{Actor, Failure};
use crate::{edit_locks, Id, Resource};

impl Actor<'_> {
    /// Refuse to change a record while someone else holds a live lock on it.
    pub(crate) async fn check_not_held(&self, resource: &Resource, id: Id) -> Result<(), Failure> {
        let (Some(_), Some(locks)) = (resource.lockable, &self.active_admin.edit_locks) else {
            return Ok(());
        };
        let held = edit_locks::holder(&**locks, &self.ctx.db, &resource.name, id).await?;
        match held.filter(|owner| owner != self.pid) {
            None => Ok(()),
            Some(owner) => {
                let name =
                    edit_locks::name_of(self.ctx, self.active_admin.user_name.as_ref(), &owner)
                        .await;
                Err(Failure::Rejected(
                    self.messages.t("errors.record_held", &[("name", &name)]),
                ))
            }
        }
    }
}
