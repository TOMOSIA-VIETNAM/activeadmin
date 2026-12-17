use sea_orm::DatabaseTransaction;
use serde_json::Map;

use super::{Actor, Failure};
use crate::{resource::relations::LinkHooks, Id};

impl Actor<'_> {
    pub(super) async fn association_callback(
        &self,
        transaction: &DatabaseTransaction,
        hooks: &LinkHooks,
        key: &str,
        owner: Id,
        target: Id,
        linked: bool,
    ) -> Result<(), Failure> {
        hooks
            .run(transaction, self.pid, owner, target, linked)
            .await
            .map_err(|reason| {
                let key_for_message = if linked {
                    "errors.link_refused"
                } else {
                    "errors.unlink_refused"
                };
                let message = self.messages.t(key_for_message, &[]);
                let reason = self.messages.t(&reason, &[]);
                let detail = [message.as_str(), reason.trim()]
                    .into_iter()
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                Failure::Invalid(Map::from_iter([(key.to_string(), detail.into())]))
            })
    }
}
