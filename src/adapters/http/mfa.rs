//! The second step of signing in.

use std::borrow::Cow;

use axum::{http::StatusCode, routing, Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{
    auth::{Admin, Signed},
    error::Error,
    AppState,
};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::{
    impersonate::Token,
    mfa,
    repo::{Filter, Query, Written},
    Rows,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/mfa", routing::get(status))
        .route("/mfa/setup", routing::post(setup))
        .route("/mfa/enable", routing::post(enable))
        .route("/mfa/verify", routing::post(verify))
        .route("/mfa/disable", routing::post(disable))
}

/// What the app's JWT secret signs the proof with.
fn key(state: &AppState) -> String {
    state.active_admin.signing_key.clone().unwrap_or_default()
}

/// Keep each panel's proof tied to its own sign-in while accepting existing
/// proof for the default panel.
fn panel_session<'a>(state: &AppState, session: &'a str) -> Cow<'a, str> {
    let base = state.active_admin.base();
    if base == activeadmin_core::active_admin::DEFAULT_PATH {
        Cow::Borrowed(session)
    } else {
        Cow::Owned(format!("{base}:{session}"))
    }
}

/// The user's row in the table, if they have one.
async fn row(state: &AppState, pid: &str) -> Result<Option<Value>, Error> {
    let Some(repo) = &state.active_admin.mfa else {
        return Ok(None);
    };
    let query = Query {
        page: 1,
        per_page: 1,
        search: None,
        sort: vec![("id".to_string(), false)],
        order_values: Default::default(),
        search_also: Vec::new(),
        columns: Default::default(),
        filters: vec![("pid".to_string(), Filter::Equals(pid.into()))],
        scope: None,
        rows: Rows::All,
    };
    Ok(repo.rows(&state.identity.db, &query, 0, 1).await?.pop())
}

/// Whether the user has the second step on.
pub(super) async fn enabled(state: &AppState, pid: &str) -> bool {
    is_on(&row(state, pid).await.unwrap_or(None))
}

fn is_on(row: &Option<Value>) -> bool {
    row.as_ref().is_some_and(|r| r["enabled"] == true)
}

/// Let `pid`, signed in as `session`, through only with the second step
/// given, if it is asked of them.
pub(super) async fn gate(
    state: &AppState,
    pid: &str,
    session: &str,
    token: &str,
) -> Result<(), Error> {
    if state.active_admin.mfa.is_none() {
        return Ok(());
    }
    if is_on(&row(state, pid).await?) {
        if mfa::valid(&key(state), pid, &panel_session(state, session), token) {
            Ok(())
        } else {
            Err(Error::Mfa("verify"))
        }
    } else if state.active_admin.mfa_required {
        Err(Error::Mfa("setup"))
    } else {
        Ok(())
    }
}

/// Save `values` in the user's row, making it if there is none. Whether it was
/// saved: not if another request changed the row since `existing` was read.
async fn save(
    state: &AppState,
    pid: &str,
    existing: &Option<Value>,
    mut values: Map<String, Value>,
) -> Result<bool, Error> {
    let repo = state.active_admin.mfa.as_ref().ok_or(Error::NotFound)?;
    let row = existing
        .as_ref()
        .and_then(|row| Some((repo.read_id("id", row)?, row)));
    let Some((id, row)) = row else {
        values.insert("pid".into(), pid.into());
        repo.create(&state.identity.db, values, &Rows::All).await?;
        return Ok(true);
    };
    let as_read: Vec<_> = ["secret", "enabled", "recovery_codes", "last_step"]
        .into_iter()
        .map(|column| (column.to_string(), row[column].clone()))
        .collect();
    let written = repo
        .update(&state.identity.db, id, values, &Rows::All, &as_read)
        .await?;
    Ok(matches!(written, Written::Saved(_)))
}

/// The second step is only for the person themselves to set up, give or end.
fn themselves(impersonation: &Option<Token>) -> Result<(), Error> {
    match impersonation {
        Some(_) => Err(Error::Forbidden),
        None => Ok(()),
    }
}

fn map(values: Value) -> Map<String, Value> {
    values.as_object().cloned().unwrap_or_default()
}

fn wrong(lang: &super::locale::Lang) -> Error {
    let message = lang.messages.t("mfa.wrong", &[]);
    Error::Invalid(Map::from_iter([("code".to_string(), message.into())]))
}

/// `GET`: whether the second step is on for the user, and asked of everyone.
pub(super) async fn status(
    signed: Signed,
    RequestState(state): RequestState,
) -> Result<Json<Value>, Error> {
    if state.active_admin.mfa.is_none() {
        return Err(Error::NotFound);
    }
    let row = row(&state, &signed.pid).await?;
    Ok(Json(json!({
        "enabled": is_on(&row),
        "required": state.active_admin.mfa_required,
    })))
}

/// `POST`: a new secret, to be confirmed with [`enable`].
pub(super) async fn setup(
    signed: Signed,
    RequestState(state): RequestState,
) -> Result<Json<Value>, Error> {
    themselves(&signed.impersonation)?;
    let existing = row(&state, &signed.pid).await?;
    if state.active_admin.mfa.is_none() {
        return Err(Error::NotFound);
    }
    if is_on(&existing) {
        return Err(Error::Forbidden);
    }
    let secret = mfa::new_secret();
    let values = map(json!({
        "secret": secret,
        "enabled": false,
        "recovery_codes": [],
        "last_step": null,
    }));
    if !save(&state, &signed.pid, &existing, values).await? {
        return Err(Error::Forbidden);
    }
    let account = match &state.active_admin.user_name {
        Some(name) => name(state.ctx.clone(), signed.pid.clone()).await,
        None => None,
    };
    let uri = mfa::uri(
        &state.active_admin.title,
        account.as_deref().unwrap_or(&signed.pid),
        &secret,
    );
    Ok(Json(
        json!({ "secret": secret, "uri": uri, "qr": mfa::qr(&uri) }),
    ))
}

#[derive(Deserialize)]
pub(super) struct Code {
    #[serde(default)]
    code: String,
}

/// Whether `code` is right for this row: a code of the app, or a recovery
/// code, which is then used up. Saves what changed.
async fn accept(
    state: &AppState,
    pid: &str,
    existing: &Option<Value>,
    code: &str,
    recovery: bool,
) -> Result<bool, Error> {
    let Some(row) = existing else {
        return Ok(false);
    };
    let secret = row["secret"].as_str().unwrap_or_default();
    let last = row["last_step"].as_u64();
    if let Some(step) = mfa::check(secret, code, mfa::now_step(), last) {
        return save(state, pid, existing, map(json!({ "last_step": step }))).await;
    }
    if recovery {
        let hashes: Vec<String> = row["recovery_codes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|h| h.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(rest) = mfa::use_recovery(&hashes, code) {
            return save(state, pid, existing, map(json!({ "recovery_codes": rest }))).await;
        }
    }
    Ok(false)
}

/// `POST`: confirm the new secret with a code from the app, and turn the
/// second step on. The recovery codes are told once, here.
pub(super) async fn enable(
    signed: Signed,
    RequestState(state): RequestState,
    Json(Code { code }): Json<Code>,
) -> Result<Json<Value>, Error> {
    themselves(&signed.impersonation)?;
    let existing = row(&state, &signed.pid).await?;
    if state.active_admin.mfa.is_none() {
        return Err(Error::NotFound);
    }
    if is_on(&existing) || existing.is_none() {
        return Err(Error::Forbidden);
    }
    if !state.attempts.take(&signed.pid) {
        return Err(Error::Locked);
    }
    if !accept(&state, &signed.pid, &existing, &code, false).await? {
        return Err(wrong(&signed.lang));
    }
    state.attempts.passed(&signed.pid);
    let codes = mfa::new_recovery_codes();
    let hashes: Vec<_> = codes.iter().map(|c| mfa::hash_recovery(c)).collect();
    // Saved on top of the row `accept` has just changed.
    let fresh = row(&state, &signed.pid).await?;
    if !save(
        &state,
        &signed.pid,
        &fresh,
        map(json!({ "enabled": true, "recovery_codes": hashes })),
    )
    .await?
    {
        return Err(Error::Forbidden);
    }
    let token = mfa::issue(
        &key(&state),
        &signed.pid,
        &panel_session(&state, &signed.session),
    );
    Ok(Json(json!({ "recovery_codes": codes, "token": token })))
}

/// `POST`: give the second step, with a code from the app or a recovery code.
pub(super) async fn verify(
    signed: Signed,
    RequestState(state): RequestState,
    Json(Code { code }): Json<Code>,
) -> Result<Json<Value>, Error> {
    themselves(&signed.impersonation)?;
    let existing = row(&state, &signed.pid).await?;
    if !is_on(&existing) {
        return Err(Error::NotFound);
    }
    if !state.attempts.take(&signed.pid) {
        return Err(Error::Locked);
    }
    if !accept(&state, &signed.pid, &existing, &code, true).await? {
        return Err(wrong(&signed.lang));
    }
    state.attempts.passed(&signed.pid);
    let token = mfa::issue(
        &key(&state),
        &signed.pid,
        &panel_session(&state, &signed.session),
    );
    Ok(Json(json!({ "token": token })))
}

/// `POST`: turn the second step off, with a code to show it is the user, unless
/// everyone has to have it.
pub(super) async fn disable(
    admin: Admin,
    RequestState(state): RequestState,
    Json(Code { code }): Json<Code>,
) -> Result<StatusCode, Error> {
    themselves(&admin.impersonation)?;
    if state.active_admin.mfa_required {
        return Err(Error::Forbidden);
    }
    let existing = row(&state, &admin.pid).await?;
    if !is_on(&existing) {
        return Err(Error::NotFound);
    }
    if !state.attempts.take(&admin.pid) {
        return Err(Error::Locked);
    }
    if !accept(&state, &admin.pid, &existing, &code, true).await? {
        return Err(wrong(&admin.lang));
    }
    state.attempts.passed(&admin.pid);
    let fresh = row(&state, &admin.pid).await?;
    if !save(
        &state,
        &admin.pid,
        &fresh,
        map(json!({ "enabled": false, "secret": "", "recovery_codes": [], "last_step": null })),
    )
    .await?
    {
        return Err(Error::Forbidden);
    }
    Ok(StatusCode::NO_CONTENT)
}
