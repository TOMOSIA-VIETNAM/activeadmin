//! How a host app supplies a signed-in identity to the panel.

use std::{future::Future, pin::Pin};

use crate::kernel::error::{Error, Result};
use crate::Context;
use axum::http::HeaderMap;
use loco_rs::app::AppContext;

use crate::Station;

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

pub(crate) struct AuthPaths {
    pub(crate) login: String,
    pub(crate) logout: String,
}

impl Station {
    /// Use a host app's verified identity instead of Loco JWT authentication.
    /// The app still needs an [authorization rule](Station::authorize) and
    /// [sign-in and sign-out paths](Station::auth_paths).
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

    pub(super) fn check_authentication(&self, ctx: &AppContext) -> Result<()> {
        let bad = |reason| Err(Error::Message(format!("admin station: {reason}")));
        match (&self.authenticate, &self.auth_paths) {
            (None, None) => return Ok(()),
            (None, Some(_)) => return bad("`auth_paths` needs `Station::authenticate`"),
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
            && !ctx
                .config
                .get_jwt_config()
                .is_ok_and(|jwt| !jwt.secret.trim().is_empty())
        {
            return bad("custom authentication with MFA needs a Loco JWT signing secret");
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
