//! Opt-in declarations for the versioned REST API.

use std::{collections::HashSet, future::Future, pin::Pin};

use crate::{Action, ActiveAdmin, Context};

type Verify = dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = Option<RestToken>> + Send>>
    + Send
    + Sync;

#[derive(Default)]
struct Grants(Vec<(String, Vec<Action>)>);

impl Grants {
    fn add(&mut self, resource: &str, actions: &[Action]) {
        self.0.push((resource.into(), actions.to_vec()));
    }

    fn allows(&self, resource: &str, action: Action) -> bool {
        // Granting a resource again adds to what it was granted.
        let granted = |wanted: Action| {
            self.0
                .iter()
                .any(|(name, actions)| name == resource && actions.contains(&wanted))
        };
        granted(Action::Read) && granted(action)
    }
}

/// A bearer credential verified by the host. Its grants narrow the panel's
/// declarations and the user's panel permissions.
pub struct RestToken {
    pub pid: String,
    pub session: Option<String>,
    pub tenant: Option<String>,
    grants: Grants,
}

impl RestToken {
    /// Start with no grants for the verified user's PID.
    pub fn new(pid: impl Into<String>) -> Self {
        Self {
            pid: pid.into(),
            session: None,
            tenant: None,
            grants: Grants::default(),
        }
    }

    /// Grant operations on a resource. Include [`Action::Read`] for any
    /// operation on it, including a write.
    #[must_use]
    pub fn allow(mut self, resource: &str, actions: &[Action]) -> Self {
        self.grants.add(resource, actions);
        self
    }

    /// Bind the token to one tenant. The user must still be a member.
    #[must_use]
    pub fn tenant(mut self, key: &str) -> Self {
        self.tenant = Some(key.into());
        self
    }

    /// The stable ID of the verified session that owns this credential,
    /// as supplied to [`crate::Identity::session`]. Required when the panel
    /// uses MFA. The caller still needs the panel's proof for that session.
    #[must_use]
    pub fn session(mut self, id: &str) -> Self {
        self.session = Some(id.into());
        self
    }

    pub fn allows(&self, resource: &str, action: Action) -> bool {
        self.grants.allows(resource, action)
    }
}

/// Configuration for a public HTTP contract using the panel's data policies.
/// The host verifies bearer tokens and owns their issuance and revocation.
pub struct RestApi {
    pub verify: Box<Verify>,
    grants: Grants,
}

impl RestApi {
    /// Supply a lookup that returns a verified user's identity and grants.
    /// It receives the mount context and the bearer value, without the
    /// `Bearer` prefix.
    pub fn new<F, Fut>(verify: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<RestToken>> + Send + 'static,
    {
        Self {
            verify: Box::new(move |ctx, token| Box::pin(verify(ctx, token))),
            grants: Grants::default(),
        }
    }

    /// Expose a resource with these operations. Read is required for each
    /// exposed resource. The token and the panel also have to permit them.
    #[must_use]
    pub fn resource(mut self, name: &str, actions: &[Action]) -> Self {
        self.grants.add(name, actions);
        self
    }

    pub fn allows(&self, resource: &str, action: Action) -> bool {
        self.grants.allows(resource, action)
    }

    pub fn check(&self, active_admin: &ActiveAdmin) -> Result<(), String> {
        let messages = &active_admin.translations[&active_admin.locales[0]];
        let invalid = |key, name| messages.t(key, &[("resource", name)]);
        if self.grants.0.is_empty() {
            return Err(invalid("rest_api.no_resources", ""));
        }
        let mut names = HashSet::new();
        for (name, actions) in &self.grants.0 {
            if !crate::tenant::valid_key(name) {
                return Err(invalid("rest_api.invalid_name", name));
            }
            let resource = active_admin
                .resources
                .iter()
                .find(|resource| &resource.name == name);
            let Some(resource) = resource.filter(|_| names.insert(name)) else {
                return Err(invalid("rest_api.invalid_resource", name));
            };
            if !actions.contains(&Action::Read)
                || actions.iter().enumerate().any(|(at, action)| {
                    actions[..at].contains(action)
                        || !resource.repo.supports(*action)
                        || (resource.singleton && *action == Action::Delete)
                })
            {
                return Err(invalid("rest_api.invalid_actions", name));
            }
        }
        Ok(())
    }
}

impl ActiveAdmin {
    /// Enable REST v1 under the configured panel path. The browser API
    /// remains available with its own authentication.
    #[must_use]
    pub fn rest_api(mut self, api: RestApi) -> Self {
        self.rest_api = Some(api);
        self
    }
}

#[cfg(test)]
mod grant_tests {
    use super::*;

    #[test]
    fn granting_a_resource_again_adds_to_it() {
        let mut grants = Grants::default();
        grants.add("products", &[Action::Read]);
        grants.add("products", &[Action::Update]);
        assert!(grants.allows("products", Action::Update));
        assert!(!grants.allows("products", Action::Delete));
    }
}
