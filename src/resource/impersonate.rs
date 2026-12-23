//! Signing in as the person a record is about.

use std::{future::Future, pin::Pin, sync::Arc};

use serde_json::Value;

use super::{access::both, Kind, Resource};
use crate::Context;

pub(crate) type Rule =
    Arc<dyn Fn(Context, String, Value) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

impl Resource {
    /// Let an admin sign in as the person this record is about. The callback
    /// is asked whether this admin may impersonate this record; `false` refuses.
    ///
    /// The resource needs a text field `pid`, the same identifier sign-in uses.
    /// The column may be text or a UUID. By default another user who can enter
    /// the panel can't be impersonated, and neither can the admin themselves.
    ///
    /// ```ignore
    /// users::resource()
    ///     .field(Field::text("pid"))
    ///     .impersonate(|_ctx, admin_pid, target| async move {
    ///         admin_pid != target["pid"].as_str().unwrap_or_default()
    ///     })
    /// ```
    #[must_use]
    pub fn impersonate<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let earlier = self.impersonate.take();
        self.impersonate = Some(Arc::new(move |ctx: Context, pid: String, record: Value| {
            let earlier = earlier
                .as_ref()
                .map(|e| e(ctx.clone(), pid.clone(), record.clone()));
            let this = check(ctx, pid, record);
            Box::pin(async move { both(earlier, this).await })
        }));
        self
    }

    /// What's wrong with impersonation on this resource, if anything.
    pub(crate) fn bad_impersonate(&self) -> Option<String> {
        self.impersonate.as_ref()?;
        if self.singleton {
            return Some("`impersonate` isn't for a resource with one record".into());
        }
        let Some(field) = self.fields.iter().find(|field| field.key == "pid") else {
            return Some("`impersonate` needs a text field `pid`".into());
        };
        if field.kind != Kind::Text || !(self.repo.is_text("pid") || self.repo.is_uuid("pid")) {
            return Some("`impersonate`: `pid` needs a text or uuid column".into());
        }
        None
    }

    /// Whether `admin` may sign in as the person `record` is about.
    pub(crate) async fn may_impersonate(&self, ctx: &Context, admin: &str, record: &Value) -> bool {
        let Some(rule) = &self.impersonate else {
            return false;
        };
        let Some(pid) = pid_of(record) else {
            return false;
        };
        if pid == admin {
            return false;
        }
        rule(ctx.clone(), admin.to_string(), record.clone()).await
    }
}

/// The login identifier on a record, if it is a non-empty string.
pub(crate) fn pid_of(record: &Value) -> Option<&str> {
    record["pid"]
        .as_str()
        .map(str::trim)
        .filter(|pid| !pid.is_empty())
}
