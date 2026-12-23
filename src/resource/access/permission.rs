//! Who may do what with a resource.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::Context;

use crate::resource::Resource;

/// What someone is trying to do with a resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// See it in the menu, list it and open its records. Without this, the
    /// other actions are refused too.
    Read,
    Create,
    Update,
    Delete,
}

pub(crate) type Rule = Arc<
    dyn Fn(Context, String, Action) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync,
>;

/// Whether an earlier rule, if there is one, and this one both say yes. The
/// second isn't asked when the first says no.
pub(crate) async fn both(
    earlier: Option<Pin<Box<dyn Future<Output = bool> + Send>>>,
    this: impl Future<Output = bool> + Send,
) -> bool {
    if let Some(earlier) = earlier {
        if !earlier.await {
            return false;
        }
    }
    this.await
}

impl Resource {
    /// Limit what each user may do here, given their `pid`. This only narrows
    /// [`ActiveAdmin::authorize`](crate::ActiveAdmin::authorize), which still decides
    /// who gets into the panel. Without it nobody may do anything, unless the
    /// panel is [`open_by_default`](crate::ActiveAdmin::open_by_default) or has
    /// [`roles`](crate::ActiveAdmin::roles).
    ///
    /// ```ignore
    /// // Everyone may look, only owners may change things.
    /// .authorize(|ctx, pid, action| async move {
    ///     action == Action::Read || is_owner(&ctx, &pid).await
    /// })
    /// ```
    ///
    /// Called again, both rules must allow it.
    #[must_use]
    pub fn authorize<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String, Action) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let earlier = self.access.resource.take();
        self.access.resource = Some(Arc::new(move |ctx: Context, pid: String, action| {
            let earlier = earlier
                .as_ref()
                .map(|e| e(ctx.clone(), pid.clone(), action));
            let this = rule(ctx, pid, action);
            Box::pin(async move { both(earlier, this).await })
        }));
        self
    }

    /// Whether there is no rule about who may use this, and if so and `close`,
    /// make the rule that nobody may.
    pub(crate) fn close_if_unruled(&mut self, close: bool) -> bool {
        if self.access.resource.is_some() {
            return false;
        }
        if close {
            self.access.resource = Some(Arc::new(|_, _, _| Box::pin(async { false })));
        }
        true
    }

    /// Whether user `pid` may do `action`. Anything but reading also needs
    /// permission to read.
    pub(crate) async fn allows(&self, ctx: &Context, pid: &str, action: Action) -> bool {
        // The one record is there to keep.
        if !self.repo.supports(action) || (self.singleton && action == Action::Delete) {
            return false;
        }
        let Some(rule) = &self.access.resource else {
            return true;
        };
        if !rule(ctx.clone(), pid.to_string(), Action::Read).await {
            return false;
        }
        action == Action::Read || rule(ctx.clone(), pid.to_string(), action).await
    }
}
