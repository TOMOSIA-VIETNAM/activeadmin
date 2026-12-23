//! Tenant data contexts and the host application's membership rule.

use std::{collections::HashSet, future::Future, pin::Pin};

use crate::Context;

use crate::ActiveAdmin;

/// A tenant with its own application data context. The mount context still
/// supplies sign-in, two-step verification and the membership lookup.
pub struct Tenant {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) app: Context,
}

impl Tenant {
    /// Use a distinct database or schema and a dedicated storage namespace for
    /// each tenant. The key appears in panel API URLs.
    #[must_use]
    pub fn new(key: &str, label: &str, app: impl Into<Context>) -> Self {
        let mut app = app.into();
        app.tenant = Some(key.into());
        Self {
            key: key.to_string(),
            label: label.to_string(),
            app,
        }
    }
}

type Membership =
    dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = Vec<String>> + Send>> + Send + Sync;

pub(crate) struct Tenancy {
    pub(crate) tenants: Vec<Tenant>,
    pub(crate) memberships: Box<Membership>,
}

pub(crate) fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Tenancy {
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.tenants.is_empty() {
            return Err("`tenants` needs at least one tenant".into());
        }
        let mut seen = HashSet::new();
        for tenant in &self.tenants {
            if !valid_key(&tenant.key) || tenant.label.trim().is_empty() {
                return Err(format!(
                    "tenant `{}` needs a key of letters, digits, '-' or '_' and a label",
                    tenant.key
                ));
            }
            if !seen.insert(&tenant.key) {
                return Err(format!("tenant `{}` is declared twice", tenant.key));
            }
        }
        Ok(())
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Tenant> {
        self.tenants.iter().find(|tenant| tenant.key == key)
    }
}

impl ActiveAdmin {
    /// Enable tenant-specific data routes. The membership lookup receives the
    /// mount context and the signed-in user's PID. Return the keys they may
    /// use. Membership is checked on every tenant request.
    #[must_use]
    pub fn tenants<F, Fut>(
        mut self,
        tenants: impl IntoIterator<Item = Tenant>,
        memberships: F,
    ) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Vec<String>> + Send + 'static,
    {
        self.tenancy = Some(Tenancy {
            tenants: tenants.into_iter().collect(),
            memberships: Box::new(move |app, pid| Box::pin(memberships(app, pid))),
        });
        self
    }
}
