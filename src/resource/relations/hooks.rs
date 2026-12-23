use std::{fmt, sync::Arc};

use futures_util::future::BoxFuture;
use sea_orm::DatabaseTransaction;

use crate::{Field, Id, Resource};

type Callback = Arc<
    dyn for<'a> Fn(&'a DatabaseTransaction, &'a str, Id, Id) -> BoxFuture<'a, Result<(), String>>
        + Send
        + Sync,
>;

/// `callback`, run once `earlier` has gone well, if there is one.
fn after<F>(earlier: Option<Callback>, callback: F) -> Option<Callback>
where
    F: for<'a> Fn(&'a DatabaseTransaction, &'a str, Id, Id) -> BoxFuture<'a, Result<(), String>>
        + Send
        + Sync
        + 'static,
{
    let Some(earlier) = earlier else {
        return Some(Arc::new(callback));
    };
    let callback: Callback = Arc::new(callback);
    Some(Arc::new(move |transaction, pid, owner, target| {
        let (earlier, callback) = (earlier.clone(), callback.clone());
        Box::pin(async move {
            earlier(transaction, pid, owner, target).await?;
            callback(transaction, pid, owner, target).await
        })
    }))
}

#[derive(Clone, Default)]
pub(crate) struct LinkHooks {
    link: Option<Callback>,
    unlink: Option<Callback>,
}

impl fmt::Debug for LinkHooks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkHooks")
            .field("link", &self.link.is_some())
            .field("unlink", &self.unlink.is_some())
            .finish()
    }
}

impl LinkHooks {
    pub(crate) fn configured(&self) -> bool {
        self.link.is_some() || self.unlink.is_some()
    }

    pub(crate) async fn run(
        &self,
        transaction: &DatabaseTransaction,
        pid: &str,
        owner: Id,
        target: Id,
        linked: bool,
    ) -> Result<(), String> {
        let callback = if linked { &self.link } else { &self.unlink };
        if let Some(callback) = callback {
            callback(transaction, pid, owner, target).await?;
        }
        Ok(())
    }
}

impl Field {
    /// Run code when this many-to-many field adds a link. The callback receives
    /// the open transaction, user PID, owner ID, and target ID. Returning an
    /// error rolls back the changes made by the request.
    #[must_use]
    pub fn on_link<F>(mut self, callback: F) -> Self
    where
        F: for<'a> Fn(
                &'a DatabaseTransaction,
                &'a str,
                Id,
                Id,
            ) -> BoxFuture<'a, Result<(), String>>
            + Send
            + Sync
            + 'static,
    {
        self.link_hooks.link = after(self.link_hooks.link.take(), callback);
        self
    }

    /// Run code when this many-to-many field removes a link, in the same
    /// transaction as the removal.
    #[must_use]
    pub fn on_unlink<F>(mut self, callback: F) -> Self
    where
        F: for<'a> Fn(
                &'a DatabaseTransaction,
                &'a str,
                Id,
                Id,
            ) -> BoxFuture<'a, Result<(), String>>
            + Send
            + Sync
            + 'static,
    {
        self.link_hooks.unlink = after(self.link_hooks.unlink.take(), callback);
        self
    }
}

impl Resource {
    /// Run a callback when attaching a child through the preceding
    /// `has_many_attachable` panel.
    #[must_use]
    pub fn on_link<F>(mut self, callback: F) -> Self
    where
        F: for<'a> Fn(
                &'a DatabaseTransaction,
                &'a str,
                Id,
                Id,
            ) -> BoxFuture<'a, Result<(), String>>
            + Send
            + Sync
            + 'static,
    {
        if let Some(relation) = self.has_many.last_mut() {
            relation.hooks.link = after(relation.hooks.link.take(), callback);
        } else {
            self.misplaced_link_hooks = true;
        }
        self
    }

    /// Run a callback when detaching a child through the preceding
    /// `has_many_attachable` panel.
    #[must_use]
    pub fn on_unlink<F>(mut self, callback: F) -> Self
    where
        F: for<'a> Fn(
                &'a DatabaseTransaction,
                &'a str,
                Id,
                Id,
            ) -> BoxFuture<'a, Result<(), String>>
            + Send
            + Sync
            + 'static,
    {
        if let Some(relation) = self.has_many.last_mut() {
            relation.hooks.unlink = after(relation.hooks.unlink.take(), callback);
        } else {
            self.misplaced_link_hooks = true;
        }
        self
    }
}
