//! What a user may do with one record, judged by what it holds.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::Context;
use serde_json::Value;

use super::permission::both;
use crate::resource::{Action, Resource};

pub(crate) type RecordRule = Arc<
    dyn Fn(Context, String, Action, Value) -> Pin<Box<dyn Future<Output = bool> + Send>>
        + Send
        + Sync,
>;

impl Resource {
    /// Limit what each user may do with a particular record: "paid orders
    /// can't be deleted". The rule gets the user's `pid`, what they're trying
    /// to do, and the record's columns as they're stored.
    ///
    /// ```ignore
    /// .authorize_record(|_ctx, _pid, action, order| async move {
    ///     action != Action::Delete || order["status"] != "paid"
    /// })
    /// ```
    ///
    /// It's asked before a record is edited ([`Action::Update`]) or deleted
    /// ([`Action::Delete`]), and before a custom action runs on it (with what
    /// the action requires). [`Resource::authorize`] must allow it too. It
    /// doesn't hide records: for that, use [`Resource::rows`].
    ///
    /// Lists ask it about every row they show, to leave out the buttons that
    /// wouldn't work, so keep it quick.
    ///
    /// Called again, both rules must allow it.
    #[must_use]
    pub fn authorize_record<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String, Action, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let earlier = self.access.record.take();
        self.access.record = Some(Arc::new(
            move |ctx: Context, pid: String, action, record: Value| {
                let earlier = earlier
                    .as_ref()
                    .map(|e| e(ctx.clone(), pid.clone(), action, record.clone()));
                let this = rule(ctx, pid, action, record);
                Box::pin(async move { both(earlier, this).await })
            },
        ));
        self
    }

    pub(crate) fn judges_records(&self) -> bool {
        self.access.record.is_some() || self.actions.iter().any(|a| a.depends_on_record())
    }

    /// Whether user `pid` may do `action` to `record`, as far as the record
    /// goes: what they may do with the resource is asked separately.
    /// Whether what may be done depends on the record itself.
    pub(crate) fn has_record_rule(&self) -> bool {
        self.access.record.is_some()
    }

    pub(crate) async fn allows_record(
        &self,
        ctx: &Context,
        pid: &str,
        action: Action,
        record: &Value,
    ) -> bool {
        match &self.access.record {
            Some(rule) => rule(ctx.clone(), pid.to_string(), action, record.clone()).await,
            None => true,
        }
    }
}
