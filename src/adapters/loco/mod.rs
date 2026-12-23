//! Loco integration.
//!
//! A thin layer on top of the HTTP adapter: build the kernel context from a
//! Loco `AppContext`, implement the auth and storage ports with Loco's
//! own, and keep the Loco-specific parts of the CLI generators in step. Nothing
//! outside this module and `adapters::http` should name `loco_rs`.

#[cfg(feature = "testing")]
pub mod testing;
mod webhooks;

use std::{path::Path, sync::Arc, time::Duration};

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::StreamExt;
use loco_rs::{
    app::AppContext,
    auth::jwt,
    config::StorageConfig,
    controller::extractor::auth::{extract_token, get_jwt_from_config},
    environment, storage,
};

use crate::kernel::{
    context::{Context, Environment},
    ports::storage::{
        DirectUploadDriver, PresignedUpload, Storage, StorageDriver, StorageError, StorageKind,
        StorageStream, StoredFile, UploadObject,
    },
};
use crate::ActiveAdmin;

/// Loco's storage, as the panel's [`StorageDriver`].
struct LocoStorage {
    store: Arc<storage::Storage>,
    kind: StorageKind,
}

fn failed(error: storage::StorageError) -> StorageError {
    StorageError::new(error.to_string())
}

#[async_trait]
impl StorageDriver for LocoStorage {
    fn kind(&self) -> StorageKind {
        self.kind
    }

    fn direct_uploads(&self) -> Option<&dyn DirectUploadDriver> {
        (self.kind == StorageKind::External).then_some(self)
    }

    async fn upload(&self, path: &Path, content: &Bytes) -> Result<(), StorageError> {
        self.store.upload(path, content).await.map_err(failed)
    }

    async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError> {
        self.store.download::<Vec<u8>>(path).await.map_err(failed)
    }

    async fn download_stream(&self, path: &Path) -> Result<StorageStream, StorageError> {
        let stream = self.store.download_stream(path).await.map_err(failed)?;
        let mut pieces =
            stream.map(|piece| piece.map_err(|error| StorageError::new(error.to_string())));
        // Loco opens the file on the first read: whether it's there is known
        // here, and not halfway through an answer.
        let first = pieces.next().await.transpose()?;
        Ok(futures_util::stream::iter(first.map(Ok))
            .chain(pieces)
            .boxed())
    }

    async fn delete(&self, path: &Path) -> Result<(), StorageError> {
        self.store.delete(path).await.map_err(failed)
    }

    async fn list(&self, path: &Path, recursive: bool) -> Result<Vec<StoredFile>, StorageError> {
        let entries = self.store.list(path, recursive).await.map_err(failed)?;
        Ok(entries
            .into_iter()
            .map(|entry| StoredFile {
                path: entry.path,
                is_dir: entry.is_dir,
                last_modified: entry.last_modified,
            })
            .collect())
    }
}

#[async_trait]
impl DirectUploadDriver for LocoStorage {
    async fn presign_upload(
        &self,
        path: &Path,
        _size: u64,
        expires: Duration,
    ) -> Result<PresignedUpload, StorageError> {
        let mut options = storage::drivers::PresignPutOptions::default();
        options.content_type = Some("application/octet-stream".into());
        let signed = self
            .store
            .presign_put(path, expires, options)
            .await
            .map_err(failed)?;
        if signed.method.as_str() != "PUT" {
            return Err(StorageError::new("the storage driver did not sign a PUT"));
        }
        let headers = signed
            .headers
            .iter()
            .filter(|(name, _)| !matches!(name.as_str(), "host" | "content-length"))
            .map(|(name, value)| {
                value
                    .to_str()
                    .map(|value| (name.to_string(), value.to_string()))
                    .map_err(|_| StorageError::new("the signed upload header is not text"))
            })
            .collect::<Result<_, _>>()?;
        Ok(PresignedUpload {
            url: signed.url(),
            headers,
        })
    }

    async fn inspect_upload(
        &self,
        path: &Path,
        prefix_bytes: usize,
    ) -> Result<UploadObject, StorageError> {
        let entry = self.store.stat(path).await.map_err(failed)?;
        let size = entry
            .content_length
            .filter(|_| !entry.is_dir)
            .ok_or_else(|| StorageError::new("the storage driver did not report a file size"))?;
        let mut prefix = Vec::with_capacity(prefix_bytes);
        if prefix_bytes > 0 {
            let mut stream = self.store.download_stream(path).await.map_err(failed)?;
            while prefix.len() < prefix_bytes {
                let Some(chunk) = stream.next().await else {
                    break;
                };
                let chunk = chunk.map_err(|error| StorageError::new(error.to_string()))?;
                prefix.extend_from_slice(&chunk[..chunk.len().min(prefix_bytes - prefix.len())]);
            }
        }
        Ok(UploadObject {
            size,
            prefix: prefix.into(),
        })
    }

    async fn copy_upload(&self, from: &Path, to: &Path) -> Result<(), StorageError> {
        self.store.copy(from, to).await.map_err(failed)
    }
}

impl From<&AppContext> for Context {
    /// The database and storage come from the app; the `AppContext` itself is
    /// kept as the host state, so `ctx.host::<AppContext>()` returns it.
    fn from(app: &AppContext) -> Self {
        let kind = match app.config.storage {
            StorageConfig::Null => StorageKind::Unconfigured,
            StorageConfig::Local(_) => StorageKind::Local,
            _ => StorageKind::External,
        };
        let store = app.storage.clone();
        let environment = match &app.environment {
            environment::Environment::Development => Environment::Development,
            environment::Environment::Production => Environment::Production,
            environment::Environment::Test => Environment::Test,
            environment::Environment::Any(name) => Environment::Other(name.clone()),
        };
        Context::new(
            app.db.clone(),
            Storage::new(LocoStorage { store, kind }),
            environment,
            app.clone(),
        )
    }
}

impl From<AppContext> for Context {
    fn from(app: AppContext) -> Self {
        Context::from(&app)
    }
}

impl ActiveAdmin {
    /// Add the panel's routes at its configured path, in a Loco app.
    ///
    /// Users sign in with the app's JWT unless [`ActiveAdmin::authenticate`] is
    /// set, and the JWT secret signs two-step verification proof unless
    /// [`ActiveAdmin::signing_key`] is. Fails in the same cases as
    /// [`ActiveAdmin::mount_with`], which does the rest.
    ///
    /// ```ignore
    /// async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
    ///     crate::admin::active_admin().mount(router, ctx)
    /// }
    /// ```
    pub fn mount(
        mut self,
        router: axum::Router,
        ctx: &AppContext,
    ) -> loco_rs::Result<axum::Router> {
        if self.authenticate.is_none() && self.bearer.is_none() {
            self.bearer = Some(bearer(ctx));
        }
        if self.signing_key.is_none() {
            self.signing_key = signing_key(ctx);
        }
        self.webhook_sender = webhooks::sender(&self, ctx)?;
        // Open streams would keep a graceful shutdown waiting.
        if let (Some(realtime), false) = (
            &self.realtime,
            ctx.environment == environment::Environment::Test,
        ) {
            realtime.close_on(loco_rs::boot::shutdown_signal());
        }
        Ok(self.mount_with(router, Context::from(ctx))?)
    }
}

/// Who is signed in, from Loco's JWT: the token is looked for where the app's
/// `auth.jwt.location` says, then checked against its secret.
pub(crate) fn bearer(app: &AppContext) -> crate::authentication::Bearer {
    let app = app.clone();
    Box::new(move |parts| {
        let config = get_jwt_from_config(&app).ok()?;
        let token = extract_token(config, parts).ok()?;
        let claims = jwt::JWT::new(&config.secret).validate(&token).ok()?;
        Some(claims.claims.pid)
    })
}

/// The app's JWT secret, which signs two-step verification proof unless the
/// app sets `ActiveAdmin::signing_key`.
pub(crate) fn signing_key(app: &AppContext) -> Option<String> {
    app.config
        .get_jwt_config()
        .ok()
        .map(|config| config.secret.clone())
}

impl From<crate::kernel::error::Error> for loco_rs::Error {
    fn from(error: crate::kernel::error::Error) -> Self {
        match error {
            crate::kernel::error::Error::Message(message) => Self::Message(message),
            crate::kernel::error::Error::Io(error) => Self::IO(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::kernel::error::Error;

    #[test]
    fn a_message_becomes_a_loco_message_with_the_same_text() {
        let error = loco_rs::Error::from(Error::Message("activeadmin: wrong".into()));
        assert!(matches!(&error, loco_rs::Error::Message(text) if text == "activeadmin: wrong"));
        assert_eq!(error.to_string(), "activeadmin: wrong");
    }

    #[test]
    fn an_io_error_becomes_a_loco_io_error() {
        let error = loco_rs::Error::from(Error::from(std::io::Error::other("gone")));
        assert!(matches!(error, loco_rs::Error::IO(_)));
    }
}
