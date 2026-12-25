//! Carry the signed-in request's context into each handler and its callbacks.

use std::sync::Arc;

use axum::{
    extract::{FromRequestParts, OriginalUri},
    http::request::Parts,
};

use super::{error::Error, locale::Lang, AppState};
use activeadmin_core::{
    i18n::Messages, kernel::context::Shared, ActiveAdmin, Context, RequestContext,
};

#[derive(Clone)]
struct Binding {
    active_admin: Arc<ActiveAdmin>,
    request: Arc<RequestContext>,
    shared: Option<Shared>,
    messages: Arc<Messages>,
}

impl Binding {
    fn get<'a>(parts: &'a Parts, state: &AppState) -> Option<&'a Self> {
        parts.extensions.get::<Self>().filter(|bound| {
            Arc::ptr_eq(&bound.active_admin, &state.active_admin)
                && bound.request.tenant == state.tenant
        })
    }

    async fn new(parts: &Parts, state: &AppState, pid: &str, lang: &Lang) -> Result<Self, Error> {
        let path = parts
            .extensions
            .get::<OriginalUri>()
            .map_or_else(|| parts.uri.path(), |uri| uri.0.path());
        let request = Arc::new(RequestContext {
            user_pid: pid.to_owned(),
            tenant: state.tenant.clone(),
            locale: lang.code.clone(),
            method: parts.method.to_string(),
            path: path.to_owned(),
        });
        let shared = match state
            .active_admin
            .context_factory
            .as_ref()
            .expect("validated at mount")
        {
            Some(build) => Some(
                build(
                    state
                        .identity
                        .for_request(request.clone(), None)
                        .speaking(lang.messages.clone()),
                    pid.to_owned(),
                )
                .await
                .map_err(Error::ContextUnavailable)?,
            ),
            None => None,
        };
        Ok(Self {
            active_admin: state.active_admin.clone(),
            request,
            shared,
            messages: lang.messages.clone(),
        })
    }

    fn state(&self, state: &AppState) -> AppState {
        AppState {
            ctx: self.bind(&state.ctx),
            identity: self.bind(&state.identity),
            ..state.clone()
        }
    }

    fn bind(&self, context: &Context) -> Context {
        context
            .for_request(self.request.clone(), self.shared.clone())
            .speaking(self.messages.clone())
    }
}

/// The route's state with the authenticated request data attached to both
/// contexts. Extract after Admin, Signed, or the REST client.
pub(super) struct RequestState(pub AppState);

impl FromRequestParts<AppState> for RequestState {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Error> {
        let bound = Binding::get(parts, state).ok_or(Error::Unauthorized)?;
        Ok(Self(bound.state(state)))
    }
}

/// Called after identifying the caller, before the panel's authorization rule.
pub(super) async fn authorize(
    parts: &mut Parts,
    state: &AppState,
    pid: &str,
) -> Result<Lang, Error> {
    authorize_as(parts, state, pid, None).await
}

/// Identify the request as `pid`. Panel entry is decided for `impersonator`
/// when someone is signed in as another user.
pub(super) async fn authorize_as(
    parts: &mut Parts,
    state: &AppState,
    pid: &str,
    impersonator: Option<&str>,
) -> Result<Lang, Error> {
    let lang = Lang::of(state, &parts.headers);
    if Binding::get(parts, state).is_none_or(|bound| bound.request.user_pid != pid) {
        let bound = Binding::new(parts, state, pid, &lang).await?;
        parts.extensions.insert(bound);
    }
    let ctx = identity(parts, state)?;
    let who = impersonator.unwrap_or(pid);
    if !(state.active_admin.authorize)(ctx, who.to_owned()).await {
        return Err(Error::Forbidden);
    }
    Ok(lang)
}

/// The state as a request of `pid`'s would have it, whoever sent this one.
pub(super) async fn acting_as(
    parts: &Parts,
    state: &AppState,
    pid: &str,
) -> Result<AppState, Error> {
    let lang = Lang::of(state, &parts.headers);
    Ok(Binding::new(parts, state, pid, &lang).await?.state(state))
}

pub(super) fn identity(parts: &Parts, state: &AppState) -> Result<Context, Error> {
    let bound = Binding::get(parts, state).ok_or(Error::Unauthorized)?;
    Ok(bound.bind(&state.identity))
}
