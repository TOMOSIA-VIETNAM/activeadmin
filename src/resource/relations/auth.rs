//! Who may use one association. The rule only narrows what the child resource
//! already allows.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::Context;

use super::HasMany;
use crate::{resource::access::both, Resource};

/// What someone is trying to do through one association.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssocAction {
    /// See the panel and load its rows.
    View,
    /// Add a child from this association.
    Create,
    /// Link an existing child.
    Attach,
    /// Clear the link without deleting the child.
    Detach,
    /// Delete a child from this association.
    Destroy,
}

/// Which association the next [`Resource::authorize_association`] applies to.
#[derive(Clone, Copy)]
pub(crate) enum RelationEnd {
    Many,
    One,
}

type Callback = Arc<
    dyn Fn(Context, String, AssocAction) -> Pin<Box<dyn Future<Output = bool> + Send>>
        + Send
        + Sync,
>;

#[derive(Clone)]
pub(crate) struct AssocRule(Callback);

impl std::fmt::Debug for AssocRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AssocRule")
    }
}

impl HasMany {
    /// Whether this association allows `action`. No rule means it does.
    pub(crate) async fn permits(&self, ctx: &Context, pid: &str, action: AssocAction) -> bool {
        let Some(rule) = &self.rule else {
            return true;
        };
        (rule.0)(ctx.clone(), pid.to_string(), action).await
    }
}

impl Resource {
    /// Narrow who may use the preceding [`has_many`](Self::has_many),
    /// [`has_many_attachable`](Self::has_many_attachable),
    /// [`has_many_lazy`](Self::has_many_lazy) or [`has_one`](Self::has_one).
    ///
    /// The rule only removes permission. Viewing, creating, attaching,
    /// detaching and destroying still need whatever the child resource already
    /// requires. Without a rule, the association behaves as before.
    ///
    /// A denied view is the same as an association that was never declared.
    /// Create and destroy apply to this panel and to nested rows. The child
    /// resource's own New and Delete pages keep the child's permissions.
    ///
    /// ```ignore
    /// .has_many_attachable("products", "category_id")
    /// .authorize_association(|_ctx, pid, action| async move {
    ///     pid == "admin" || action == AssocAction::View
    /// })
    /// ```
    #[must_use]
    pub fn authorize_association<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String, AssocAction) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let slot = match self.last_relation {
            Some(RelationEnd::Many) => self.has_many.last_mut().map(|r| &mut r.rule),
            Some(RelationEnd::One) => self.has_one.last_mut().map(|r| &mut r.rule),
            None => {
                self.misplaced_association = true;
                None
            }
        };
        if let Some(slot) = slot {
            let earlier = slot.take();
            *slot = Some(AssocRule(Arc::new(
                move |ctx: Context, pid: String, action| {
                    let earlier = earlier
                        .as_ref()
                        .map(|e| (e.0)(ctx.clone(), pid.clone(), action));
                    let this = rule(ctx, pid, action);
                    Box::pin(async move { both(earlier, this).await })
                },
            )));
        }
        self
    }
}
