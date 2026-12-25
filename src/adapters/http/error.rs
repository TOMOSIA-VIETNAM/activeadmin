use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use sea_orm::DbErr;
use serde_json::{json, Map, Value};

use super::{locale::Lang, AppState};
use activeadmin_core::{write::Failure, Resource};

/// Every way a request can fail. Handlers return it with `?`; [`translate`]
/// words it in the request's language.
pub(super) enum Error {
    Unauthorized,
    /// Signed in, but the second step is to be given (`verify`) or set up
    /// (`setup`) first.
    Mfa(&'static str),
    /// Too many wrong codes.
    Locked,
    Forbidden,
    SessionOrigin,
    Request(StatusCode, &'static str),
    /// In the panel, but not allowed to do this to this resource.
    NotAllowed,
    /// Allowed in general, but not for this record.
    RecordNotAllowed,
    NotFound,
    /// Messages by field, already translated.
    Invalid(Map<String, Value>),
    /// Can't delete: `count` rows of `by` point at the record.
    InUse {
        by: Box<Resource>,
        count: u64,
    },
    /// Same, but the user may not know what points at it.
    InUseHidden,
    /// An action was asked to run on no records, or too many.
    BadSelection,
    /// An export would hold more than this many rows.
    TooManyRows(u64),
    /// A custom action or a `before_` hook returned this error.
    ActionFailed(String),
    ActionStep,
    /// Saving would put the record outside the rows the user may reach.
    OutsideRows,
    /// The database already has such a record.
    Duplicate,
    /// The record was changed after the user last saw it.
    Stale,
    /// What is being taken back has been changed again since.
    Outdated,
    /// What was uploaded as a picture isn't one the panel takes.
    NotAPicture,
    /// The app's own code couldn't load a page.
    PageFailed,
    PageFormFailed,
    ContextUnavailable(String),
    SourceUnavailable,
    /// The app's search engine failed or took too long.
    SearchUnavailable,
    /// The app's storage refused.
    Storage(String),
    Database(DbErr),
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NotAllowed => Self::NotAllowed,
            Failure::NotFound => Self::NotFound,
            Failure::RecordNotAllowed => Self::RecordNotAllowed,
            Failure::Invalid(errors) => Self::Invalid(errors),
            Failure::OutsideRows => Self::OutsideRows,
            Failure::Duplicate => Self::Duplicate,
            Failure::Stale => Self::Stale,
            Failure::Outdated => Self::Outdated,
            Failure::Rejected(message) => Self::ActionFailed(message),
            Failure::InUse { by, count } => Self::InUse { by, count },
            Failure::InUseHidden => Self::InUseHidden,
            Failure::Database(error) => Self::from(error),
        }
    }
}

impl From<DbErr> for Error {
    fn from(err: DbErr) -> Self {
        match err {
            DbErr::Custom(message) if message == activeadmin_core::repo::SOURCE_UNAVAILABLE => {
                Self::SourceUnavailable
            }
            DbErr::Custom(message) if message == activeadmin_core::resource::SEARCH_UNAVAILABLE => {
                Self::SearchUnavailable
            }
            other => Self::Database(other),
        }
    }
}

impl Error {
    fn status(&self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Mfa(_) => StatusCode::FORBIDDEN,
            Self::Locked => StatusCode::TOO_MANY_REQUESTS,
            Self::Forbidden | Self::SessionOrigin | Self::NotAllowed | Self::RecordNotAllowed => {
                StatusCode::FORBIDDEN
            }
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Request(status, _) => *status,
            Self::SourceUnavailable => StatusCode::BAD_GATEWAY,
            Self::ContextUnavailable(_) | Self::SearchUnavailable => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            Self::Invalid(_)
            | Self::BadSelection
            | Self::TooManyRows(_)
            | Self::ActionFailed(_)
            | Self::NotAPicture
            | Self::OutsideRows
            | Self::Duplicate => StatusCode::UNPROCESSABLE_ENTITY,
            Self::InUse { .. }
            | Self::InUseHidden
            | Self::Stale
            | Self::Outdated
            | Self::ActionStep => StatusCode::CONFLICT,
            Self::Database(_) | Self::Storage(_) | Self::PageFailed | Self::PageFormFailed => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }

    /// The message, for one failure among several in a response that
    /// otherwise succeeds.
    pub(super) fn reason(&self, lang: &Lang) -> String {
        self.log();
        let body = self.body(lang);
        body["message"].as_str().unwrap_or_default().to_string()
    }

    /// What the app's developer needs to know, that the user isn't told.
    fn log(&self) {
        if let Self::Storage(err) = self {
            tracing::error!(target: "loco_rs::station", error = %err, "admin panel storage error");
        }
        if let Self::Database(err) = self {
            // Logged under `loco_rs` because Loco's default filter hides other
            // crates.
            tracing::error!(target: "loco_rs::station", error = %err, "admin panel database error");
        }
        if let Self::ContextUnavailable(err) = self {
            tracing::error!(target: "loco_rs::station", error = %err, "admin panel request context failed");
        }
    }

    pub(super) fn body(&self, lang: &Lang) -> Value {
        let text = |key| lang.messages.t(key, &[]);
        let message = match self {
            Self::Unauthorized => text("errors.unauthorized"),
            Self::Mfa(step) => {
                return json!({ "message": text("mfa.needed"), "mfa": step });
            }
            Self::Locked => text("mfa.locked"),
            Self::Forbidden => text("errors.forbidden"),
            Self::SessionOrigin => text("errors.session_origin"),
            Self::Request(_, key) => text(key),
            Self::NotAllowed => text("errors.not_allowed"),
            Self::RecordNotAllowed => text("errors.record_not_allowed"),
            Self::NotFound => text("errors.not_found"),
            Self::InUseHidden => text("errors.in_use_hidden"),
            Self::BadSelection => text("errors.bad_selection"),
            Self::TooManyRows(max) => lang
                .messages
                .t("errors.too_many_rows", &[("max", &max.to_string())]),
            Self::ActionFailed(message) => message.clone(),
            Self::ActionStep => text("errors.action_step"),
            Self::Database(_) => text("errors.database"),
            Self::Storage(_) => text("errors.storage"),
            Self::PageFailed => text("errors.page_failed"),
            Self::PageFormFailed => text("page_form.failed"),
            Self::ContextUnavailable(_) => text("errors.context_unavailable"),
            Self::SourceUnavailable => text("errors.source_unavailable"),
            Self::SearchUnavailable => text("errors.search_unavailable"),
            Self::NotAPicture => text("errors.not_a_picture"),
            Self::OutsideRows => text("errors.outside_rows"),
            Self::Duplicate => text("errors.duplicate"),
            Self::Stale => text("errors.stale"),
            Self::Outdated => text("history.outdated"),
            Self::InUse { by, count } => lang.messages.t(
                "errors.in_use",
                &[
                    ("count", &count.to_string()),
                    ("resource", &lang.messages.resource_label(by)),
                ],
            ),
            Self::Invalid(errors) => {
                let all: Vec<_> = errors.values().filter_map(Value::as_str).collect();
                return json!({ "message": all.join(", "), "errors": errors });
            }
        };
        json!({ "message": message })
    }
}

/// An empty response carrying the error, for [`translate`] to fill in.
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let mut response = self.status().into_response();
        response.extensions_mut().insert(Arc::new(self));
        response
    }
}

/// Middleware: write the body of failed requests.
pub(super) async fn translate(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let lang = Lang::of(&state, request.headers());
    let path = request.uri().path().strip_prefix(state.active_admin.base());
    let rest = path.is_some_and(|path| {
        path.strip_prefix(super::rest::PREFIX)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'))
    });
    let no_store = rest
        || path.is_some_and(|path| {
            path == "/api/assistant"
                || path == "/api/notifications"
                || path.starts_with("/api/notifications/")
                || path == "/api/tenants"
                || path.starts_with("/api/tenants/")
                || (state.active_admin.authenticate.is_some() && path.starts_with("/api/"))
        });
    let mut response = next.run(request).await;
    if let Some(error) = response.extensions_mut().remove::<Arc<Error>>() {
        error.log();
        response = (error.status(), Json(error.body(&lang))).into_response();
    }
    if rest && response.status() == StatusCode::UNAUTHORIZED {
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    if no_store {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}
