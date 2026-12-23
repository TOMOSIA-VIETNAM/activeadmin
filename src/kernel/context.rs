//! ActiveAdmin's own request/host context.
//!
//! Replaces `loco_rs::app::AppContext` inside the kernel. The panel reads very
//! little from it: the database connection (`ctx.db`), file storage
//! (`ctx.storage`) and the deployment environment.
//!
//! A host adapter builds a [`Context`] from its own application state. For
//! Loco that is a `From<&AppContext>` in `adapters::loco`, so
//! `ActiveAdmin::mount(router, &ctx)` keeps working as it does today.
//!
//! The one thing it does not carry is the app's sign-in configuration (the JWT
//! secret). That belongs to the auth port and is still read from the Loco
//! `AppContext` kept as the host state.

use std::{any::Any, future::Future, pin::Pin, sync::Arc};

use sea_orm::DatabaseConnection;

use super::ports::storage::Storage;
use crate::i18n::Messages;

pub(crate) type Shared = Arc<dyn Any + Send + Sync>;
pub(crate) type ContextFactory = Box<
    dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = Result<Shared, String>> + Send>>
        + Send
        + Sync,
>;

/// The signed-in identity and address of a panel request.
#[derive(Debug)]
#[non_exhaustive]
pub struct RequestContext {
    pub user_pid: String,
    /// The tenant selected by the route, if it has one.
    pub tenant: Option<String>,
    pub locale: String,
    pub method: String,
    /// The full path inside the host, without the query string.
    pub path: String,
}

/// Which environment the host app runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Environment {
    /// Local development.
    Development,
    /// Live traffic.
    Production,
    /// Automated tests.
    Test,
    /// Any other name the app uses.
    Other(String),
}

impl std::fmt::Display for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Development => f.write_str("development"),
            Self::Production => f.write_str("production"),
            Self::Test => f.write_str("test"),
            Self::Other(name) => f.write_str(name),
        }
    }
}

/// What the panel needs from the app it is mounted in.
///
/// Cheap to clone: the connection is a handle and the host state is shared.
#[derive(Clone)]
pub struct Context {
    /// The app's database connection.
    pub db: DatabaseConnection,
    /// Where uploaded files live.
    pub storage: Storage,
    /// Which environment the app runs in.
    pub environment: Environment,
    host: Shared,
    /// Whose data this reaches, in a panel with tenants.
    pub(crate) tenant: Option<Arc<str>>,
    request: Option<Arc<RequestContext>>,
    shared: Option<Shared>,
    /// The words of the request's language, else of the panel's first.
    messages: Option<Arc<Messages>>,
}

impl Context {
    /// Builds a context from a connection, file storage, the environment and the
    /// host app's own state.
    ///
    /// `host` is kept so callbacks can get the full host state back with
    /// [`Context::host`]; pass `()` when there is none.
    pub fn new<H: Any + Send + Sync>(
        db: DatabaseConnection,
        storage: Storage,
        environment: Environment,
        host: H,
    ) -> Self {
        Self {
            db,
            storage,
            environment,
            host: Arc::new(host),
            tenant: None,
            request: None,
            shared: None,
            messages: None,
        }
    }

    /// The host app's own state, if it is a `T`.
    ///
    /// With Loco that is the `AppContext`, for anything the panel does not
    /// carry itself, such as the mailer or the job queue:
    /// `ctx.host::<AppContext>()`.
    pub fn host<T: Any>(&self) -> Option<&T> {
        self.host.downcast_ref()
    }

    /// Metadata of the signed-in panel request, when this context belongs to one.
    pub fn request(&self) -> Option<&RequestContext> {
        self.request.as_deref()
    }

    /// The typed value built for this request by [`crate::ActiveAdmin::context`]
    /// or [`crate::ActiveAdmin::try_context`].
    pub fn shared<T: Any>(&self) -> Option<&T> {
        self.shared.as_ref()?.downcast_ref()
    }

    /// The text of `key` in the language of the request, from the panel's
    /// translations and the app's: `ctx.t("orders.refunded")`. A key without a
    /// text gives itself back.
    #[must_use]
    pub fn t(&self, key: &str) -> String {
        self.t_with(key, &[])
    }

    /// The same, with a value for each `%{name}` in the text. A `count` also
    /// picks the plural form.
    ///
    /// ```ignore
    /// ctx.t_with("orders.shipped", &[("count", &shipped.to_string())])
    /// ```
    #[must_use]
    pub fn t_with(&self, key: &str, values: &[(&str, &str)]) -> String {
        match &self.messages {
            Some(messages) => messages.t(key, values),
            None => key.to_string(),
        }
    }

    pub(crate) fn speaking(self, messages: Arc<Messages>) -> Self {
        Self {
            messages: Some(messages),
            ..self
        }
    }

    pub(crate) fn for_request(&self, request: Arc<RequestContext>, shared: Option<Shared>) -> Self {
        Self {
            request: Some(request),
            shared,
            ..self.clone()
        }
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}
