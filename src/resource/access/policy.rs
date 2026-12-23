//! Everything a user may do with a resource, in one type.

use std::{future::Future, sync::Arc};

use serde_json::Value;

use crate::{
    resource::{Action, Resource},
    Context,
};

use super::{rows::RowRule, Gate, Rows};

/// Who may do what with a resource, as a Pundit policy says in Rails. Give it to
/// the resource with [`Resource::policy`]. Its methods can be `async fn`:
///
/// ```ignore
/// struct ProductPolicy;
///
/// impl Policy for ProductPolicy {
///     const FIELDS: &'static [&'static str] = &["cost"];
///
///     async fn allows(&self, ctx: &Context, pid: &str, action: Action) -> bool {
///         action == Action::Read || is_manager(ctx, pid).await
///     }
///
///     async fn sees_field(&self, ctx: &Context, pid: &str, _field: &str) -> bool {
///         is_manager(ctx, pid).await
///     }
/// }
/// ```
///
/// Only [`allows`](Policy::allows) has to be written: the others narrow it, and
/// allow everything until they are.
pub trait Policy: Send + Sync + 'static {
    /// The fields to ask [`sees_field`](Policy::sees_field) and
    /// [`edits_field`](Policy::edits_field) about. They aren't asked about any
    /// other. `mount` refuses a field the resource doesn't have, and a policy
    /// that answers for fields has to name them here.
    const FIELDS: &'static [&'static str] = &[];

    /// Whether the user may do `action` here at all, as
    /// [`Resource::authorize`] decides.
    fn allows(&self, ctx: &Context, pid: &str, action: Action)
        -> impl Future<Output = bool> + Send;

    /// Whether the user may do `action` to this record, as
    /// [`Resource::authorize_record`] decides.
    fn allows_record(
        &self,
        _ctx: &Context,
        _pid: &str,
        _action: Action,
        _record: &Value,
    ) -> impl Future<Output = bool> + Send {
        async { true }
    }

    /// The rows the user can reach, as [`Resource::rows`] decides. A
    /// [custom source](Resource::custom) can't be narrowed by a condition: one
    /// is taken there to mean no rows.
    fn rows(&self, _ctx: &Context, _pid: &str) -> impl Future<Output = Rows> + Send {
        async { Rows::All }
    }

    /// Whether the user sees one of [`FIELDS`](Policy::FIELDS), as
    /// [`Field::visible_if`](crate::Field::visible_if) decides.
    fn sees_field(
        &self,
        _ctx: &Context,
        _pid: &str,
        _field: &str,
    ) -> impl Future<Output = bool> + Send {
        async { true }
    }

    /// Whether the user may change one of [`FIELDS`](Policy::FIELDS), as
    /// [`Field::editable_if`](crate::Field::editable_if) decides.
    fn edits_field(
        &self,
        _ctx: &Context,
        _pid: &str,
        _field: &str,
    ) -> impl Future<Output = bool> + Send {
        async { true }
    }
}

/// What a policy says of one field, added to it at mount.
#[derive(Clone)]
pub(super) struct FieldRule {
    key: &'static str,
    see: Gate,
    edit: Gate,
}

impl Resource {
    /// Decide who may do what here with a [`Policy`]. It joins the closures
    /// given to [`authorize`](Resource::authorize), [`rows`](Resource::rows)
    /// and the like, and other policies: all of them must allow it.
    #[must_use]
    pub fn policy<P: Policy>(self, policy: P) -> Self {
        let policy = Arc::new(policy);
        let (whole, record, rows) = (policy.clone(), policy.clone(), policy.clone());
        let mut resource = self
            .authorize(move |ctx, pid, action| {
                let policy = whole.clone();
                async move { policy.allows(&ctx, &pid, action).await }
            })
            .authorize_record(move |ctx, pid, action, row| {
                let policy = record.clone();
                async move { policy.allows_record(&ctx, &pid, action, &row).await }
            });
        resource
            .access
            .rows
            .push(RowRule::Policy(Arc::new(move |ctx, pid, ()| {
                let policy = rows.clone();
                Box::pin(async move { policy.rows(&ctx, &pid).await })
            })));
        for key in P::FIELDS {
            let (see, edit) = (policy.clone(), policy.clone());
            resource.access.fields.push(FieldRule {
                key,
                see: Gate::new(move |ctx, pid| {
                    let policy = see.clone();
                    async move { policy.sees_field(&ctx, &pid, key).await }
                }),
                edit: Gate::new(move |ctx, pid| {
                    let policy = edit.clone();
                    async move { policy.edits_field(&ctx, &pid, key).await }
                }),
            });
        }
        resource
    }

    /// Put what the policies say of fields on the fields, once all are known.
    pub(crate) fn follow_policies(&mut self) -> Result<(), String> {
        for rule in std::mem::take(&mut self.access.fields) {
            let mut found = false;
            for field in self.fields.iter_mut().filter(|f| f.key == rule.key) {
                found = true;
                field.see = Some(rule.see.clone().and(field.see.take()));
                field.edit = Some(rule.edit.clone().and(field.edit.take()));
            }
            if !found {
                return Err(format!(
                    "a policy names the field `{}`, which isn't declared",
                    rule.key
                ));
            }
        }
        Ok(())
    }
}
