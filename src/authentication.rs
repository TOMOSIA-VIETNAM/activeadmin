//! How a host app supplies a signed-in identity to the panel.

use std::{future::Future, pin::Pin};

use crate::kernel::error::{Error, Result};
use crate::Context;
use http::{request::Parts, HeaderMap};

use crate::ActiveAdmin;

/// A user verified by the host app. When the panel uses MFA, include the
/// stable, unique identifier of the verified login session as well.
pub struct Identity {
    pub(crate) pid: String,
    pub(crate) session: Option<String>,
}

impl Identity {
    /// Bind the identity to a login session verified by the app.
    /// Use a new session identifier after each sign-in.
    pub fn session(pid: impl Into<String>, session: impl Into<String>) -> Self {
        Self {
            pid: pid.into(),
            session: Some(session.into()),
        }
    }
}

impl From<String> for Identity {
    fn from(pid: String) -> Self {
        Self { pid, session: None }
    }
}

pub(crate) type Authenticate = Box<
    dyn Fn(Context, HeaderMap) -> Pin<Box<dyn Future<Output = Option<Identity>> + Send>>
        + Send
        + Sync,
>;

/// Reads who is signed in from a request that carries a bearer token (for
/// Loco, its JWT), or `None` when there is none or it is not valid. The host
/// adapter provides it unless the app uses [`ActiveAdmin::authenticate`].
pub(crate) type Bearer = Box<dyn Fn(&Parts) -> Option<String> + Send + Sync>;

pub(crate) struct AuthPaths {
    pub(crate) login: String,
    pub(crate) logout: String,
}

impl ActiveAdmin {
    /// Use a host app's verified identity instead of Loco JWT authentication.
    /// The app still needs an [authorization rule](ActiveAdmin::authorize) and
    /// [sign-in and sign-out paths](ActiveAdmin::auth_paths).
    #[must_use]
    pub fn authenticate<F, Fut, I>(mut self, authenticate: F) -> Self
    where
        F: Fn(Context, HeaderMap) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<I>> + Send + 'static,
        I: Into<Identity>,
    {
        self.authenticate = Some(Box::new(move |ctx, headers| {
            let result = authenticate(ctx, headers);
            Box::pin(async move { result.await.map(Into::into) })
        }));
        self
    }

    /// The secret the panel signs two-step verification proof with, and seals
    /// list cursors with.
    ///
    /// A Loco app needs not set it: the JWT secret is used. Any other app
    /// that turns on [`ActiveAdmin::mfa`] or
    /// [`Pagination::Cursor`](crate::Pagination::Cursor) must, and should keep
    /// it as strong as a password.
    #[must_use]
    pub fn signing_key(mut self, key: impl Into<String>) -> Self {
        self.signing_key = Some(key.into());
        self
    }

    /// The host app's sign-in page (GET) and session-ending endpoint (POST).
    /// Both paths must be on the panel's origin.
    #[must_use]
    pub fn auth_paths(mut self, login: &str, logout: &str) -> Self {
        self.auth_paths = Some(AuthPaths {
            login: login.into(),
            logout: logout.into(),
        });
        self
    }

    pub(super) fn check_authentication(&self) -> Result<()> {
        let bad = |reason| Err(Error::Message(format!("activeadmin: {reason}")));
        if self.authenticate.is_none() && self.bearer.is_none() {
            return bad(
                "nothing signs users in: call `ActiveAdmin::authenticate` with `auth_paths` \
                 (a Loco app is signed in by `mount`)",
            );
        }
        match (&self.authenticate, &self.auth_paths) {
            (None, None) => return Ok(()),
            (None, Some(_)) => return bad("`auth_paths` needs `ActiveAdmin::authenticate`"),
            (Some(_), None) => {
                return bad("`authenticate` needs sign-in and sign-out `auth_paths`")
            }
            (Some(_), Some(paths)) => {
                if !local_path(&paths.login) || !local_path(&paths.logout) {
                    return bad("`auth_paths` needs same-origin absolute paths");
                }
            }
        }
        if self.mfa.is_some()
            && !self
                .signing_key
                .as_deref()
                .is_some_and(|key| !key.trim().is_empty())
        {
            return bad("custom authentication with MFA needs a signing key: call \
                 `ActiveAdmin::signing_key`, or set a Loco JWT signing secret");
        }
        if self
            .resources
            .iter()
            .any(|resource| resource.impersonate.is_some())
            && !self
                .signing_key
                .as_deref()
                .is_some_and(|key| !key.trim().is_empty())
        {
            return bad("impersonation needs a signing key: call \
                 `ActiveAdmin::signing_key`, or set a Loco JWT signing secret");
        }
        Ok(())
    }
}

pub(crate) fn local_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains(['\\', '#'])
        && !path.chars().any(|c| c.is_whitespace() || c.is_control())
}
