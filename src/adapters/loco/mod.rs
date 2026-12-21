//! Loco integration.
//!
//! A thin layer on top of the HTTP adapter: build the kernel context from a
//! Loco `AppContext`, implement the auth, storage and cache ports with Loco's
//! own, and keep the Loco-specific parts of the CLI generators in step. Nothing
//! outside this module and `adapters::http` should name `loco_rs`.

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use bytes::Bytes;
use loco_rs::{app::AppContext, storage};

use crate::kernel::{
    context::Context,
    ports::storage::{Storage, StorageDriver, StorageError, StoredFile},
};

/// Loco's storage, as the panel's [`StorageDriver`].
struct LocoStorage(Arc<storage::Storage>);

fn failed(error: storage::StorageError) -> StorageError {
    StorageError::new(error.to_string())
}

#[async_trait]
impl StorageDriver for LocoStorage {
    async fn upload(&self, path: &Path, content: &Bytes) -> Result<(), StorageError> {
        self.0.upload(path, content).await.map_err(failed)
    }

    async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError> {
        self.0.download::<Vec<u8>>(path).await.map_err(failed)
    }

    async fn delete(&self, path: &Path) -> Result<(), StorageError> {
        self.0.delete(path).await.map_err(failed)
    }

    async fn list(&self, path: &Path, recursive: bool) -> Result<Vec<StoredFile>, StorageError> {
        let entries = self.0.list(path, recursive).await.map_err(failed)?;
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

impl From<&AppContext> for Context {
    /// The database and storage come from the app; the `AppContext` itself is
    /// kept as the host state, so `ctx.host::<AppContext>()` returns it.
    fn from(app: &AppContext) -> Self {
        let storage = Storage::new(LocoStorage(app.storage.clone()));
        Context::new(app.db.clone(), storage, app.clone())
    }
}

impl From<AppContext> for Context {
    fn from(app: AppContext) -> Self {
        Context::from(&app)
    }
}
