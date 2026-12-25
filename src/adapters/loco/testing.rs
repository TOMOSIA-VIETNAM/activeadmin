//! In-process tests for a panel mounted in a Loco app.

use crate::adapters::Mount;
use std::path::Path;

use axum::{
    body::{to_bytes, Body},
    http::{header, Method, Request, StatusCode},
    Router,
};
use loco_rs::{
    app::AppContext,
    auth::jwt::JWT,
    config::{JWTLocation, JWTLocationConfig},
    Error, Result,
};
use serde::Serialize;
use serde_json::{Map, Value};
use tower::ServiceExt;
use url::{Position, Url};

use activeadmin_core::{i18n::Messages, ActiveAdmin, Id};

/// The selected records and submitted values for a custom action.
#[derive(Default, Serialize)]
pub struct ActionRequest<'a> {
    pub ids: &'a [Id],
    pub input: Map<String, Value>,
    pub confirmation: &'a str,
}

/// An in-process client for the mounted panel. Use with the app's test context.
/// It constructs requests for Axum and returns the panel's real status and body.
#[derive(Clone)]
pub struct Client<'a> {
    router: Router,
    ctx: &'a AppContext,
    pid: Option<&'a str>,
    locale: &'a str,
    base: String,
}

impl<'a> Client<'a> {
    /// Mount a panel in an empty router. Declaration errors are returned
    /// immediately, before any request can be made.
    pub fn mount(active_admin: ActiveAdmin, ctx: &'a AppContext) -> Result<Self> {
        let base = active_admin.base().to_string();
        let mut client = Self::new(active_admin.mount(Router::new(), ctx)?, ctx);
        client.base = base;
        Ok(client)
    }

    /// Use the app's already mounted router and the context used to build it.
    pub fn new(router: Router, ctx: &'a AppContext) -> Self {
        Self {
            router,
            ctx,
            pid: None,
            locale: "",
            base: activeadmin_core::active_admin::DEFAULT_PATH.to_string(),
        }
    }

    /// Set the path for a router supplied to [`Client::new`].
    #[must_use]
    pub fn path(mut self, path: &str) -> Self {
        self.base = path.strip_suffix('/').unwrap_or(path).to_string();
        self
    }

    /// Send requests with a Loco JWT for this user ID. The app's authorization
    /// rules still run. A client without a user sends anonymous requests.
    #[must_use]
    pub fn as_user(mut self, pid: &'a str) -> Self {
        self.pid = Some(pid);
        self
    }

    /// Ask the panel to use this language, if it offers it.
    #[must_use]
    pub fn locale(mut self, locale: &'a str) -> Self {
        self.locale = locale;
        self
    }

    /// Read the list with the same query parameters as the panel.
    pub async fn list(
        &self,
        resource: &str,
        query: &[(&str, &str)],
    ) -> Result<(StatusCode, Value)> {
        self.send(Method::GET, &[resource], query, None).await
    }

    /// Submit the fields of a new record.
    pub async fn create(&self, resource: &str, fields: Value) -> Result<(StatusCode, Value)> {
        self.send(Method::POST, &[resource], &[], Some(fields))
            .await
    }

    /// Run a registered custom action, with its usual authorization and input.
    pub async fn action(
        &self,
        resource: &str,
        action: &str,
        request: ActionRequest<'_>,
    ) -> Result<(StatusCode, Value)> {
        self.send(
            Method::POST,
            &[resource, "actions", action],
            &[],
            Some(serde_json::to_value(request)?),
        )
        .await
    }

    fn error(&self, key: &str, details: &[(&str, &str)]) -> Error {
        let dir = Path::new("config/locales");
        let locale = if self.locale.is_empty() {
            "en"
        } else {
            self.locale
        };
        let messages = Messages::load(locale, dir).or_else(|_| Messages::load("en", dir));
        Error::Message(messages.map_or_else(
            |error| error.to_string(),
            |messages| messages.t(key, details),
        ))
    }

    async fn send(
        &self,
        method: Method,
        path: &[&str],
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<(StatusCode, Value)> {
        let mut url = Url::parse("http://activeadmin.test").expect("test URL");
        url.set_path(&format!("{}/api/resources/", self.base));
        if path.iter().any(|part| matches!(*part, "" | "." | "..")) {
            return Err(self.error("testing.path", &[]));
        }
        url.path_segments_mut()
            .expect("base URL")
            .pop_if_empty()
            .extend(path);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let mut request = Request::builder()
            .method(method)
            .header("x-activeadmin-request", "1");
        if !self.locale.is_empty() {
            request = request.header("x-locale", self.locale);
        }
        if let Some(pid) = self.pid {
            let config = self
                .ctx
                .config
                .get_jwt_config()
                .map_err(|_| self.error("testing.jwt_config", &[]))?;
            let token = JWT::new(&config.secret)
                .generate_token(config.expiration, pid.to_owned(), Map::new())
                .map_err(|_| self.error("testing.jwt_sign", &[]))?;
            let location = match &config.location {
                None => &JWTLocation::Bearer,
                Some(JWTLocationConfig::Single(location)) => location,
                Some(JWTLocationConfig::Multiple(locations)) => locations
                    .first()
                    .ok_or_else(|| self.error("testing.jwt_config", &[]))?,
            };
            match location {
                JWTLocation::Bearer => {
                    request = request.header(header::AUTHORIZATION, format!("Bearer {token}"))
                }
                JWTLocation::Cookie { name } => {
                    request = request.header(header::COOKIE, format!("{name}={token}"))
                }
                JWTLocation::Query { name } => {
                    url.query_pairs_mut().append_pair(name, &token);
                }
            }
        }
        let request = request
            .uri(&url[Position::BeforePath..])
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |value| Body::from(value.to_string())))
            .map_err(|error| self.error("testing.request", &[("reason", &error.to_string())]))?;
        let response = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("Axum router is infallible");
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, usize::MAX)
            .await
            .map_err(|error| self.error("testing.response", &[("reason", &error.to_string())]))?;
        let json = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|content_type| content_type.starts_with("application/json"));
        let body = if bytes.is_empty() {
            Value::Null
        } else if json {
            serde_json::from_slice(&bytes).map_err(|error| {
                self.error("testing.response", &[("reason", &error.to_string())])
            })?
        } else {
            String::from_utf8(bytes.to_vec())
                .map(Value::String)
                .map_err(|error| {
                    self.error("testing.response", &[("reason", &error.to_string())])
                })?
        };
        Ok((parts.status, body))
    }
}
