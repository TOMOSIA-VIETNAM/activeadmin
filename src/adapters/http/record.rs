//! Finding the one record a request names.
//!
//! What a handler does before it touches a record, in one place: the id is
//! read, the record is looked for among the user's rows, and one they can't
//! reach is answered as if there were none. The resource has been asked for
//! already, with [`Admin::resource`], which checks what may be done with it.

use serde_json::Value;

use super::{auth::Admin, error::Error, AppState};
use activeadmin_core::{Id, Resource};

impl Admin {
    /// The record `id`, the trash included.
    ///
    /// The record rule isn't asked: it says what may be done with a record, not
    /// who sees it. Whoever changes one goes through [`Admin::actor`], which
    /// asks it, or calls `check_record`.
    pub(super) async fn find(
        &self,
        state: &AppState,
        resource: &Resource,
        id: Id,
    ) -> Result<Value, Error> {
        let reach = self.rows(state, resource).await;
        resource
            .repo
            .find(&state.ctx.db, id, &reach)
            .await?
            .ok_or(Error::NotFound)
    }

    /// The record at `address`, as the request's path has it, and its id.
    pub(super) async fn record(
        &self,
        state: &AppState,
        resource: &Resource,
        address: &str,
    ) -> Result<(Id, Value), Error> {
        let id = resource.id(address).ok_or(Error::NotFound)?;
        Ok((id, self.find(state, resource, id).await?))
    }

    /// The same, but one in the trash isn't there.
    pub(super) async fn live_record(
        &self,
        state: &AppState,
        resource: &Resource,
        address: &str,
    ) -> Result<(Id, Value), Error> {
        let (id, row) = self.record(state, resource, address).await?;
        if resource.trashed(&row) {
            return Err(Error::NotFound);
        }
        Ok((id, row))
    }
}
