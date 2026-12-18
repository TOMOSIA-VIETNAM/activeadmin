use std::{borrow::Cow, collections::HashSet};

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use loco_rs::controller::extractor::auth::JWT;

use super::{error::Error, locale::Lang, StationState};
use crate::{resource::relations::Targets, write::Actor, Action, Resource, Rows};

/// Proof that the request comes from a signed-in user the app allows in.
#[derive(Clone)]
pub(super) struct Admin {
    pub pid: String,
    /// The language to answer in.
    pub lang: Lang,
}

impl Admin {
    /// This user, as what changes records knows them.
    pub(super) fn actor<'a>(&'a self, state: &'a StationState) -> Actor<'a> {
        Actor {
            ctx: &state.ctx,
            station: &state.station,
            pid: &self.pid,
            tenant: state.tenant.as_deref(),
            messages: &self.lang.messages,
        }
    }

    pub(super) async fn may(
        &self,
        state: &StationState,
        resource: &Resource,
        action: Action,
    ) -> bool {
        self.actor(state).may(resource, action).await
    }

    /// The resource called `name`, if this user may do `action` with it, with
    /// only the fields they may see.
    pub(super) async fn resource<'a>(
        &'a self,
        state: &'a StationState,
        name: &str,
        action: Action,
    ) -> Result<Cow<'a, Resource>, Error> {
        let theirs = self.actor(state).resource(name, action).await?;
        Ok(super::totals::visible(self, state, theirs).await)
    }

    /// The rows of `resource` this user may reach.
    pub(super) async fn rows(&self, state: &StationState, resource: &Resource) -> Rows {
        self.actor(state).rows(resource).await
    }

    /// The same, for each resource `owner` points to.
    pub(super) async fn target_rows<'a>(
        &self,
        state: &StationState,
        owner: &'a Resource,
    ) -> Targets<'a> {
        self.actor(state).target_rows(owner).await
    }

    /// Names of the resources `owner` points to that this user may not read.
    pub(super) async fn hidden_targets<'a>(
        &self,
        state: &StationState,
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
}

impl FromRequestParts<StationState> for Signed {
    type Rejection = Error;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &StationState,
    ) -> Result<Self, Self::Rejection> {
        let jwt = JWT::from_request_parts(parts, state)
            .await
            .map_err(|_| Error::Unauthorized)?;
        let pid = jwt.claims.pid;
        if (state.station.authorize)(state.identity.clone(), pid.clone()).await {
            let lang = Lang::of(state, &parts.headers);
            let credentials = [header::AUTHORIZATION, header::COOKIE]
                .iter()
                .filter_map(|name| parts.headers.get(name)?.to_str().ok())
                .collect::<Vec<_>>()
                .join("\n");
            Ok(Self {
                pid,
                lang,
                session: crate::mfa::fingerprint(&credentials),
            })
        } else {
            Err(Error::Forbidden)
        }
    }
}

impl FromRequestParts<StationState> for Admin {
    type Rejection = Error;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &StationState,
    ) -> Result<Self, Self::Rejection> {
        let Signed { pid, lang, session } = Signed::from_request_parts(parts, state).await?;
        let token = parts
            .headers
            .get("x-mfa-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        super::mfa::gate(state, &pid, &session, token).await?;
        if let (Some(key), Some(tenancy)) = (&state.tenant, &state.station.tenancy) {
            if !(tenancy.memberships)(state.identity.clone(), pid.clone())
                .await
                .contains(key)
            {
                return Err(Error::NotFound);
            }
        }
        Ok(Self { pid, lang })
    }
}
