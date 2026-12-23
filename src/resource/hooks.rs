//! The app's own code around saving and deleting a record.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::Context;
use serde_json::{Map, Value};

use super::{Errors, Resource};
use crate::{id::IdKind, Id};

/// A record about to be saved, as [`Resource::before_save`] gets it.
#[non_exhaustive]
pub struct Saving {
    pub ctx: Context,
    /// Who is saving it.
    pub user_pid: String,
    /// Every column as stored now, or `None` for a new record.
    pub before: Option<Value>,
    /// The columns about to be written. Add to them or change them; they
    /// needn't be fields of the resource.
    pub values: Map<String, Value>,
    /// What was typed into each [`virtual_input`](crate::Field::virtual_input),
    /// by field key. When editing, only what was sent.
    pub inputs: Map<String, Value>,
    id_kind: IdKind,
    refused: Errors,
}

impl Saving {
    #[must_use]
    pub fn is_new(&self) -> bool {
        self.before.is_none()
    }

    /// The record being edited, or `None` for a new one.
    #[must_use]
    pub fn id(&self) -> Option<Id> {
        self.before
            .as_ref()
            .and_then(|before| self.id_kind.read(&before["id"]))
    }

    /// Don't save: `message` is wrong with `field`, and is shown under it. As
    /// with [`Errors::add`], it may be a key in your locale files.
    ///
    /// ```ignore
    /// .before_save(|mut booking| async move {
    ///     if taken(&booking.ctx, &booking.values).await? {
    ///         booking.refuse("starts_on", "Already booked");
    ///     }
    ///     Ok(booking)
    /// })
    /// ```
    pub fn refuse(&mut self, field: &str, message: impl Into<String>) {
        self.refused.add(field, message);
    }

    /// Write `value` to `column`.
    pub fn set(&mut self, column: &str, value: impl Into<Value>) {
        self.values.insert(column.to_string(), value.into());
    }
}

/// A record just saved, as [`Resource::after_save`] gets it.
#[derive(Clone)]
#[non_exhaustive]
pub struct Saved {
    pub ctx: Context,
    /// Who saved it.
    pub user_pid: String,
    /// Every column as it was, or `None` if the record is new.
    pub before: Option<Value>,
    /// Every column as stored now.
    pub record: Value,
    /// What was typed into each [`virtual_input`](crate::Field::virtual_input),
    /// by field key. When editing, only what was sent.
    pub inputs: Map<String, Value>,
}

/// A record being deleted, as [`Resource::before_delete`] and
/// [`Resource::after_delete`] get it.
#[derive(Clone)]
#[non_exhaustive]
pub struct Deletion {
    pub ctx: Context,
    /// Who is deleting it.
    pub user_pid: String,
    /// Every column as stored.
    pub record: Value,
}

type Boxed<T> = Pin<Box<dyn Future<Output = T> + Send>>;

pub(crate) type DeleteHook = Arc<dyn Fn(Deletion) -> Boxed<Result<(), String>> + Send + Sync>;

pub(crate) type SaveWith = Arc<dyn Fn(Saving) -> Boxed<Result<Id, String>> + Send + Sync>;

pub(crate) type BeforeSave = Arc<dyn Fn(Saving) -> Boxed<Result<Saving, String>> + Send + Sync>;
pub(crate) type AfterSave = Arc<dyn Fn(Saved) -> Boxed<Result<(), String>> + Send + Sync>;

/// What the app declared of them, in the order they run.
#[derive(Clone, Default)]
pub(super) struct Hooks {
    before_save: Option<BeforeSave>,
    pub(super) save_with: Option<SaveWith>,
    destroy_with: Option<DeleteHook>,
    after_save: Vec<AfterSave>,
    before_delete: Vec<DeleteHook>,
    after_delete: Vec<DeleteHook>,
}

impl Resource {
    pub(crate) fn destroys_itself(&self) -> bool {
        self.hooks.destroy_with.is_some()
    }

    /// Run your code before a record is created or edited through the panel,
    /// after the form has been checked. Return what to save, or a message
    /// saying why not. Called again, the hooks run in order, each getting what
    /// the one before returned, until one refuses.
    ///
    /// ```ignore
    /// posts::resource().before_save(|mut post| async move {
    ///     if post.is_new() {
    ///         let author = author_id(&post.ctx, &post.user_pid).await?;
    ///         post.set("author_id", author);
    ///     }
    ///     Ok(post)
    /// })
    /// ```
    #[must_use]
    pub fn before_save<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(Saving) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Saving, String>> + Send + 'static,
    {
        let hook: BeforeSave = Arc::new(move |saving| Box::pin(hook(saving)));
        self.hooks.before_save = Some(match self.hooks.before_save.take() {
            Some(earlier) => Arc::new(move |saving| {
                let (earlier, hook) = (earlier.clone(), hook.clone());
                Box::pin(async move {
                    let saving = earlier(saving).await?;
                    if saving.refused.is_empty() {
                        hook(saving).await
                    } else {
                        Ok(saving)
                    }
                })
            }),
            None => hook,
        });
        self
    }

    /// Run your code once a record has been created or edited through the
    /// panel: to send an email, or clear a cache. The record is saved by then,
    /// so an error is only logged.
    ///
    /// ```ignore
    /// posts::resource().after_save(|post| async move {
    ///     clear_cache(&post.ctx, &post.record["slug"]).await
    /// })
    /// ```
    #[must_use]
    pub fn after_save<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(Saved) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.hooks
            .after_save
            .push(Arc::new(move |saved| Box::pin(hook(saved))));
        self
    }

    /// Write records yourself instead of the panel: through a service, or into
    /// several tables. It gets what would have been written, after the form
    /// has been checked and [`before_save`](Resource::before_save) has had its
    /// say, and returns the id of the saved record. An `Err` is shown to the
    /// user.
    ///
    /// Write every value you're given: a
    /// [`lock_version`](Resource::lock_version) is among them. The panel saves
    /// many-to-many choices itself. It can't keep what you write inside
    /// [`rows`](Resource::rows): a record saved out of the user's reach stays
    /// saved, and they are told so.
    ///
    /// ```ignore
    /// orders::resource().save_with(|order| async move {
    ///     match order.id() {
    ///         Some(id) => amend(&order.ctx, id, order.values).await,
    ///         None => place(&order.ctx, order.values).await,
    ///     }
    /// })
    /// ```
    #[must_use]
    pub fn save_with<F, Fut>(mut self, save: F) -> Self
    where
        F: Fn(Saving) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Id, String>> + Send + 'static,
    {
        if self.hooks.save_with.is_some() {
            self.repeated = Some("save_with");
        }
        self.hooks.save_with = Some(Arc::new(move |saving| Box::pin(save(saving))));
        self
    }

    /// Delete records yourself instead of the panel: to cancel an order rather
    /// than remove it. The panel still checks who may, and refuses while other
    /// records point at it. An `Err` is shown to the user. Any many-to-many
    /// links are yours to remove.
    ///
    /// With [`soft_delete`](Resource::soft_delete), deleting still moves a
    /// record to the trash; this replaces deleting it from there for good.
    /// [`after_delete`](Resource::after_delete) runs only if the record is
    /// gone afterwards.
    ///
    /// ```ignore
    /// orders::resource().destroy_with(|order| async move {
    ///     cancel(&order.ctx, &order.record["id"]).await
    /// })
    /// ```
    #[must_use]
    pub fn destroy_with<F, Fut>(mut self, destroy: F) -> Self
    where
        F: Fn(Deletion) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        if self.hooks.destroy_with.is_some() {
            self.repeated = Some("destroy_with");
        }
        self.hooks.destroy_with = Some(Arc::new(move |deletion| Box::pin(destroy(deletion))));
        self
    }

    /// Run your code before a record is deleted through the panel. Return a
    /// message to keep it.
    ///
    /// ```ignore
    /// orders::resource().before_delete(|order| async move {
    ///     if order.record["status"] == "paid" {
    ///         return Err("A paid order can't be deleted".into());
    ///     }
    ///     Ok(())
    /// })
    /// ```
    #[must_use]
    pub fn before_delete<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(Deletion) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.hooks
            .before_delete
            .push(Arc::new(move |deletion| Box::pin(hook(deletion))));
        self
    }

    /// Run your code once a record has been deleted through the panel. It's
    /// gone by then, so an error is only logged.
    #[must_use]
    pub fn after_delete<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(Deletion) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.hooks
            .after_delete
            .push(Arc::new(move |deletion| Box::pin(hook(deletion))));
        self
    }

    /// Whether the app lets `record` be deleted, and if not, why.
    pub(crate) async fn deleting(
        &self,
        ctx: &Context,
        user_pid: &str,
        record: &Value,
    ) -> Result<(), String> {
        for hook in &self.hooks.before_delete {
            hook(deletion(ctx, user_pid, record)).await?;
        }
        Ok(())
    }

    pub(crate) async fn deleted(&self, ctx: &Context, user_pid: &str, record: &Value) {
        for hook in &self.hooks.after_delete {
            if let Err(error) = hook(deletion(ctx, user_pid, record)).await {
                tracing::error!(target: "loco_rs::station", resource = %self.name, %error, "after_delete failed");
            }
        }
    }

    /// Delete `record` with the app's own code, if it brought any.
    pub(crate) async fn destroyed_by_app(
        &self,
        ctx: &Context,
        user_pid: &str,
        record: &Value,
    ) -> Option<Result<(), String>> {
        let destroy = self.hooks.destroy_with.as_ref()?;
        Some(destroy(deletion(ctx, user_pid, record)).await)
    }

    /// Whether the app writes records itself, instead of the panel.
    pub(crate) fn saves_itself(&self) -> bool {
        self.hooks.save_with.is_some()
    }

    /// Write a record with the app's own code, if it brought any.
    pub(crate) async fn saved_by_app(
        &self,
        ctx: &Context,
        user_pid: &str,
        before: Option<&Value>,
        values: &Map<String, Value>,
        inputs: &Map<String, Value>,
    ) -> Option<Result<Id, String>> {
        let save = self.hooks.save_with.as_ref()?;
        let saving = Saving {
            ctx: ctx.clone(),
            user_pid: user_pid.to_string(),
            before: before.cloned(),
            values: values.clone(),
            inputs: inputs.clone(),
            id_kind: self.id_kind(),
            refused: Errors::default(),
        };
        Some(save(saving).await)
    }

    /// What to write, once the app's hook has had its say.
    pub(crate) async fn saving(
        &self,
        ctx: &Context,
        user_pid: &str,
        before: Option<&Value>,
        values: Map<String, Value>,
        inputs: &Map<String, Value>,
    ) -> Result<Map<String, Value>, Refused> {
        let Some(hook) = &self.hooks.before_save else {
            return Ok(values);
        };
        let saving = Saving {
            ctx: ctx.clone(),
            user_pid: user_pid.to_string(),
            before: before.cloned(),
            values,
            inputs: inputs.clone(),
            id_kind: self.id_kind(),
            refused: Errors::default(),
        };
        let saving = hook(saving).await.map_err(Refused::ByApp)?;
        if !saving.refused.is_empty() {
            return Err(Refused::Fields(saving.refused));
        }
        let values = saving.values;
        // The database layer would drop a misspelled column without a word.
        match values.keys().find(|c| self.repo.nullable(c).is_none()) {
            Some(column) => Err(Refused::UnknownColumn(column.clone())),
            None => Ok(values),
        }
    }

    pub(crate) async fn saved(
        &self,
        ctx: &Context,
        user_pid: &str,
        before: Option<Value>,
        record: &Value,
        inputs: Map<String, Value>,
    ) {
        if self.hooks.after_save.is_empty() {
            return;
        }
        let saved = Saved {
            ctx: ctx.clone(),
            user_pid: user_pid.to_string(),
            before,
            record: record.clone(),
            inputs,
        };
        for hook in &self.hooks.after_save {
            if let Err(error) = hook(saved.clone()).await {
                tracing::error!(target: "loco_rs::station", resource = %self.name, %error, "after_save failed");
            }
        }
    }
}

fn deletion(ctx: &Context, user_pid: &str, record: &Value) -> Deletion {
    Deletion {
        ctx: ctx.clone(),
        user_pid: user_pid.to_string(),
        record: record.clone(),
    }
}

/// Why `before_save` stopped a save.
pub(crate) enum Refused {
    /// The app said no, with this message.
    ByApp(String),
    /// The app said what's wrong with which fields.
    Fields(Errors),
    /// The app set a column the table doesn't have.
    UnknownColumn(String),
}
