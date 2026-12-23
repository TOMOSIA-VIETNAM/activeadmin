use std::{borrow::Cow, collections::HashSet};

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts, HeaderValue, Method},
};

use super::{error::Error, locale::Lang, request_context, AppState};
use crate::{
    authentication::Bearer,
    resource::{relations::Targets, Searched},
    write::Actor,
    Action, Resource, Rows,
};

/// Proof that the request comes from a signed-in user the app allows in.
#[derive(Clone)]
pub(super) struct Admin {
    pub pid: String,
    /// The language to answer in.
    pub lang: Lang,
    /// The admin who started this sign-in, when acting as someone else.
    pub impersonator: Option<String>,
    /// The impersonation token, when acting as someone else.
    pub impersonation: Option<crate::impersonate::Token>,
    /// Kept for the request, and by a job it starts.
    searched: Searched,
}

impl Admin {
    /// `pid` acting for themselves, once it is known they may.
    pub(super) fn plain(pid: String, lang: Lang) -> Self {
        Self {
            pid,
            lang,
            impersonator: None,
            impersonation: None,
            searched: Searched::default(),
        }
    }

    /// This user, as what changes records knows them.
    pub(super) fn actor<'a>(&'a self, state: &'a AppState) -> Actor<'a> {
        Actor {
            ctx: &state.ctx,
            active_admin: &state.active_admin,
            pid: &self.pid,
            impersonator: self.impersonator.as_deref(),
            tenant: state.tenant.as_deref(),
            messages: &self.lang.messages,
            searched: &self.searched,
        }
    }

    pub(super) async fn may(&self, state: &AppState, resource: &Resource, action: Action) -> bool {
        self.actor(state).may(resource, action).await
    }

    /// The resource called `name`, if this user may do `action` with it, with
    /// only the fields they may see.
    pub(super) async fn resource<'a>(
        &'a self,
        state: &'a AppState,
        name: &str,
        action: Action,
    ) -> Result<Cow<'a, Resource>, Error> {
        let theirs = self.actor(state).resource(name, action).await?;
        Ok(super::totals::visible(self, state, theirs).await)
    }

    /// The rows of `resource` this user may reach.
    pub(super) async fn rows(&self, state: &AppState, resource: &Resource) -> Rows {
        self.actor(state).rows(resource).await
    }

    /// The same, for each resource `owner` points to.
    pub(super) async fn target_rows<'a>(
        &self,
        state: &AppState,
        owner: &'a Resource,
    ) -> Targets<'a> {
        self.actor(state).target_rows(owner).await
    }

    /// Names of the resources `owner` points to that this user may not read.
    pub(super) async fn hidden_targets<'a>(
        &self,
        state: &AppState,
        owner: &'a Resource,
    ) -> HashSet<&'a str> {
        self.actor(state).hidden_targets(owner).await
    }
}

/// A signed-in user the app allows in, whether or not they gave the second
/// step yet.
pub(super) struct Signed {
    pub pid: String,
    pub lang: Lang,
    /// Says which sign-in this is: a hash of the token it came with.
    pub session: String,
    /// Set when the request carries an impersonation token.
    pub impersonation: Option<crate::impersonate::Token>,
}

fn bearer_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

impl FromRequestParts<AppState> for Signed {
    type Rejection = Error;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if state.active_admin.authenticate.is_some() && !from_the_panel(parts) {
            return Err(Error::SessionOrigin);
        }
        let impersonation = match bearer_token(parts) {
            Some(token) if crate::impersonate::looks_like(token) => {
                let key = state
                    .active_admin
                    .signing_key
                    .as_deref()
                    .filter(|key| !key.trim().is_empty())
                    .ok_or(Error::Unauthorized)?;
                Some(
                    crate::impersonate::valid(key, token)
                        .filter(|credential| {
                            credential.panel == state.active_admin.base()
                                && !state.ended.has(credential)
                        })
                        .ok_or(Error::Unauthorized)?,
                )
            }
            _ => None,
        };
        let (pid, session) = if let Some(token) = &impersonation {
            (token.target.clone(), Some(token_text(parts)))
        } else if let Some(authenticate) = &state.active_admin.authenticate {
            let identity = authenticate(state.identity.clone(), parts.headers.clone())
                .await
                .filter(|identity| !identity.pid.trim().is_empty())
                .ok_or(Error::Unauthorized)?;
            let session = identity
                .session
                .filter(|session| !session.trim().is_empty());
            if state.active_admin.mfa.is_some() && session.is_none() {
                return Err(Error::Unauthorized);
            }
            (identity.pid, session)
        } else {
            let bearer = state
                .active_admin
                .bearer
                .as_ref()
                .ok_or(Error::Unauthorized)?;
            let pid = bearer(parts).ok_or(Error::Unauthorized)?;
            let cookie = signing_cookie(parts, bearer, &pid);
            // The browser adds a cookie to whatever any page asks for.
            if cookie.is_some() && !parts.method.is_safe() && !from_the_panel(parts) {
                return Err(Error::SessionOrigin);
            }
            (pid, Some(cookie.unwrap_or_else(|| sent(parts))))
        };
        let impersonator = impersonation.as_ref().map(|token| token.admin.as_str());
        let lang = request_context::authorize_as(parts, state, &pid, impersonator).await?;
        if let Some(token) = &impersonation {
            if !super::impersonate::still_may(parts, state, token).await? {
                return Err(Error::Unauthorized);
            }
        }
        Ok(Self {
            pid,
            lang,
            session: session
                .as_deref()
                .map(crate::mfa::fingerprint)
                .unwrap_or_default(),
            impersonation,
        })
    }
}

/// Whether the request says it was made by a page of this site, or for one that
/// only reads, by the user themselves.
fn from_the_panel(parts: &Parts) -> bool {
    let safe = matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS);
    let allowed_site = parts
        .headers
        .get("sec-fetch-site")
        .is_none_or(|site| site == "same-origin" || (safe && site == "none"));
    // The second is the name the header had before.
    let marked = ["x-activeadmin-request", "x-station-request"]
        .iter()
        .any(|name| parts.headers.get(*name).is_some_and(|value| value == "1"));
    allowed_site && (safe || marked)
}

/// The cookie that signs `pid` in, if nothing else in the request does.
fn signing_cookie(parts: &mut Parts, bearer: &Bearer, pid: &str) -> Option<String> {
    let headers = parts.headers.clone();
    parts.headers.remove(header::COOKIE)?;
    let mut found = None;
    if bearer(parts).as_deref() != Some(pid) {
        let cookies = headers.get_all(header::COOKIE);
        let each = cookies
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';').map(str::trim));
        for cookie in each {
            let Ok(alone) = HeaderValue::from_str(cookie) else {
                continue;
            };
            parts.headers.insert(header::COOKIE, alone);
            if bearer(parts).as_deref() == Some(pid) {
                found = Some(cookie.to_owned());
                break;
            }
        }
        // It takes more than one of them: any change to them is a new sign-in.
        found = found.or_else(|| {
            let all: Vec<_> = cookies.iter().filter_map(|v| v.to_str().ok()).collect();
            Some(all.join(";"))
        });
    }
    parts.headers = headers;
    found
}

/// What a request not signed in by a cookie carries to tell its sign-in by.
fn sent(parts: &Parts) -> String {
    [header::AUTHORIZATION, header::COOKIE]
        .iter()
        .find_map(|name| parts.headers.get(name)?.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

fn token_text(parts: &Parts) -> String {
    bearer_token(parts).unwrap_or_default().to_string()
}

impl FromRequestParts<AppState> for Admin {
    type Rejection = Error;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Signed {
            pid,
            lang,
            session,
            impersonation,
        } = Signed::from_request_parts(parts, state).await?;
        Self::verified(parts, state, pid, lang, &session, impersonation).await
    }
}

impl Admin {
    /// Apply the same session proof and tenant membership checks after either
    /// authentication entry point has verified the calling identity.
    pub(super) async fn verified(
        parts: &Parts,
        state: &AppState,
        pid: String,
        lang: Lang,
        session: &str,
        impersonation: Option<crate::impersonate::Token>,
    ) -> Result<Self, Error> {
        if impersonation.is_none() {
            let token = parts
                .headers
                .get("x-mfa-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default();
            super::mfa::gate(state, &pid, session, token).await?;
        }
        if let (Some(key), Some(tenancy)) = (&state.tenant, &state.active_admin.tenancy) {
            if !(tenancy.memberships)(request_context::identity(parts, state)?, pid.clone())
                .await
                .contains(key)
            {
                return Err(Error::NotFound);
            }
        }
        Ok(Self {
            impersonator: impersonation.as_ref().map(|token| token.admin.clone()),
            impersonation,
            pid,
            lang,
            searched: Searched::default(),
        })
    }
}
