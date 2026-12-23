//! Which fields a user may see and change.

use std::{borrow::Cow, fmt, future::Future, pin::Pin, sync::Arc};

use crate::Context;

use super::permission::both;
use crate::resource::repeater::every_field;
use crate::resource::{Field, Resource};

type Check = dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync;

/// The app's yes or no about one user.
#[derive(Clone)]
pub(crate) struct Gate(Arc<Check>);

impl Gate {
    pub(crate) fn new<F, Fut>(check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        Self(Arc::new(move |ctx, pid| Box::pin(check(ctx, pid))))
    }

    /// Passed only by whoever passes `earlier`, if there is one, and `check`.
    pub(crate) fn after<F, Fut>(earlier: Option<Self>, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        Self(Arc::new(move |ctx, pid| {
            let earlier = earlier.as_ref().map(|e| (e.0)(ctx.clone(), pid.clone()));
            let this = check(ctx, pid);
            Box::pin(async move { both(earlier, this).await })
        }))
    }

    /// Passed only by whoever passes `other` too, if there is one.
    pub(super) fn and(self, other: Option<Self>) -> Self {
        Self::after(other, move |ctx, pid| (self.0)(ctx, pid))
    }

    pub(crate) async fn passes(&self, ctx: &Context, pid: &str) -> bool {
        (self.0)(ctx.clone(), pid.to_string()).await
    }
}

impl fmt::Debug for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Gate")
    }
}

impl Field {
    /// Show this field only to users `check` says yes to, given their `pid`.
    /// For everyone else it doesn't exist: not on any page or in an export,
    /// and it can't be searched, sorted, filtered or written.
    ///
    /// ```ignore
    /// Field::number("cost").visible_if(|ctx, pid| async move { is_manager(&ctx, &pid).await })
    /// ```
    #[must_use]
    pub fn visible_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.see = Some(Gate::after(self.see.take(), check));
        self
    }

    /// Let only users `check` says yes to change this field. To everyone else
    /// it's [`readonly`](Field::readonly).
    ///
    /// ```ignore
    /// Field::number("price").editable_if(|ctx, pid| async move { is_manager(&ctx, &pid).await })
    /// ```
    #[must_use]
    pub fn editable_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.edit = Some(Gate::after(self.edit.take(), check));
        self
    }
}

impl Field {
    /// What the fields of the items are to `pid`: which files they may act on,
    /// and the choices the app has for them.
    fn fill_items<'a>(
        &'a mut self,
        ctx: &'a Context,
        pid: &'a str,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            for item in &mut self.look.list.fields {
                if let Some(rule) = &item.file_rule {
                    item.denied_files = rule.denied(ctx, pid).await;
                }
                item.fill_choices(ctx, pid, None).await;
                item.fill_items(ctx, pid).await;
            }
        })
    }
}

impl Resource {
    /// This resource as user `pid` has it: without the fields and filters they
    /// may not see, with those they may not change made read-only, and with the
    /// choices the app has for them.
    ///
    /// Use it for what the user reads and sends. Whatever must cover every
    /// column, such as cleaning up after a delete, needs the resource itself.
    pub(crate) async fn for_user(&self, ctx: &Context, pid: &str) -> Cow<'_, Resource> {
        let mut asked = self.actions.iter().flat_map(|a| &a.fields);
        if every_field(&self.fields).iter().all(|(_, f)| {
            f.see.is_none() && f.edit.is_none() && f.file_rule.is_none() && f.source.is_none()
        }) && self.sections.iter().all(|section| section.see.is_none())
            && asked.all(|f| {
                f.source.is_none() && f.see.is_none() && f.edit.is_none() && f.file_rule.is_none()
            })
            && self
                .filters
                .iter()
                .all(|f| f.see.is_none() && f.source.is_none())
        {
            return Cow::Borrowed(self);
        }
        let mut theirs = self.clone();
        theirs.fields.clear();
        for section in &mut theirs.sections {
            if let Some(gate) = &section.see {
                section.visible = gate.passes(ctx, pid).await;
            }
        }
        // What may not be seen can't be seen through another field either.
        let mut hidden = Vec::new();
        for field in &self.fields {
            if field
                .section
                .is_some_and(|index| !theirs.sections[index].visible)
            {
                hidden.push(field.key.as_str());
            } else if let Some(gate) = &field.see {
                if !gate.passes(ctx, pid).await {
                    hidden.push(field.key.as_str());
                }
            }
        }
        for field in &self.fields {
            if field.column.as_deref().is_some_and(|c| hidden.contains(&c)) {
                continue;
            }
            if hidden.contains(&field.key.as_str()) {
                // Nor may it name the records, or order them.
                if theirs.title.as_ref() == Some(&field.key) {
                    theirs.title = None;
                }
                theirs.sort.retain(|(key, _)| key != &field.key);
                continue;
            }
            let mut field = field.clone();
            if let Some(gate) = &field.edit {
                field.readonly |= !gate.passes(ctx, pid).await;
            }
            if let Some(rule) = &field.file_rule {
                field.denied_files = rule.denied(ctx, pid).await;
            }
            field.fill_choices(ctx, pid, None).await;
            field.fill_items(ctx, pid).await;
            theirs.fields.push(field);
        }
        for action in &mut theirs.actions {
            let mut visible = Vec::new();
            for mut field in action.fields.drain(..) {
                if let Some(gate) = &field.see {
                    if !gate.passes(ctx, pid).await {
                        continue;
                    }
                }
                if let Some(gate) = &field.edit {
                    field.readonly |= !gate.passes(ctx, pid).await;
                }
                if let Some(rule) = &field.file_rule {
                    field.denied_files = rule.denied(ctx, pid).await;
                }
                field.fill_choices(ctx, pid, None).await;
                visible.push(field);
            }
            action.fields = visible;
        }
        let mut filters = Vec::new();
        for mut filter in theirs.filters.drain(..) {
            if let Some(gate) = &filter.see {
                if !gate.passes(ctx, pid).await {
                    continue;
                }
            }
            filter.fill_choices(ctx, pid).await;
            filters.push(filter);
        }
        theirs.filters = filters;
        Cow::Owned(theirs)
    }
}

impl Resource {
    /// Offer record comments to readers. The rule separately grants posting
    /// and deleting one's own comments. Configure the storage table with
    /// [`ActiveAdmin::comments`](crate::ActiveAdmin::comments).
    #[must_use]
    pub fn comments<F, Fut>(mut self, may_write: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.comments = Some(Gate::after(self.comments.take(), may_write));
        self
    }

    pub(crate) async fn may_comment(&self, ctx: &Context, pid: &str) -> bool {
        match &self.comments {
            Some(rule) => rule.passes(ctx, pid).await,
            None => false,
        }
    }
}
