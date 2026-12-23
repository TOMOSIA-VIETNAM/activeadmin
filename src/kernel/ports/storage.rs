//! Storage port: where uploaded files and generated thumbnails live.
//!
//! The panel needs four things from file storage: put a file, read a file,
//! delete a file and list a folder. A host adapter implements
//! [`StorageDriver`] for its own storage (for Loco, in `adapters::loco`), and
//! the panel only ever holds a [`Storage`].
//!
//! Replaces the use of `ctx.storage` as a Loco `Storage`. [`Storage`] keeps the
//! method names the panel already calls, so call sites stay as they are.

use std::{fmt, path::Path, sync::Arc, time::Duration};

use async_trait::async_trait;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures_util::{stream::BoxStream, StreamExt};

/// Why a storage call failed, in words fit for a log or an error message.
#[derive(Debug, Clone)]
pub struct StorageError(String);

impl StorageError {
    /// An error with the given message.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StorageError {}

/// A file's content, read a piece at a time.
pub type StorageStream = BoxStream<'static, Result<Bytes, StorageError>>;

/// One entry of a folder listing.
#[derive(Debug, Clone)]
pub struct StoredFile {
    /// The full path of the entry.
    pub path: String,
    /// Whether the entry is a folder rather than a file.
    pub is_dir: bool,
    /// When it was last changed, if the storage knows.
    pub last_modified: Option<DateTime<Utc>>,
}

/// What kind of storage the app has, so the status page can say when files
/// would go somewhere that is not meant to keep them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageKind {
    /// None was configured; the host falls back to a default.
    Unconfigured,
    /// A folder on the machine the app runs on.
    Local,
    /// A service such as S3, outside the machine.
    External,
}

/// A presigned PUT request. Headers are sent to storage with the upload body.
pub struct PresignedUpload {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

/// Verified metadata and a bounded prefix from a stored object.
pub struct UploadObject {
    pub size: u64,
    pub prefix: Bytes,
}

/// Optional direct upload capabilities of the same storage used for downloads.
#[async_trait]
pub trait DirectUploadDriver: Send + Sync {
    /// Issue a short-lived PUT URL for this exact staging path. Apply a
    /// provider-side size constraint when the signing API supports it.
    async fn presign_upload(
        &self,
        path: &Path,
        size: u64,
        expires: Duration,
    ) -> Result<PresignedUpload, StorageError>;

    /// Read authoritative size and at most `prefix_bytes` of object data.
    /// Zero bytes requests metadata only.
    async fn inspect_upload(
        &self,
        path: &Path,
        prefix_bytes: usize,
    ) -> Result<UploadObject, StorageError>;

    /// Copy to the fresh final path server-side or with bounded streaming.
    async fn copy_upload(&self, from: &Path, to: &Path) -> Result<(), StorageError>;
}

/// What a host app provides so the panel can keep files.
#[async_trait]
pub trait StorageDriver: Send + Sync {
    /// What kind of storage this is.
    fn kind(&self) -> StorageKind;

    /// The driver's direct upload capability, when configured.
    fn direct_uploads(&self) -> Option<&dyn DirectUploadDriver> {
        None
    }

    /// Writes `content` at `path`, replacing what is there.
    async fn upload(&self, path: &Path, content: &Bytes) -> Result<(), StorageError>;

    /// Reads the file at `path`.
    async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError>;

    /// Reads the file at `path` a piece at a time, so that a big one isn't held
    /// in memory. Left alone, it is read whole by [`download`](Self::download).
    async fn download_stream(&self, path: &Path) -> Result<StorageStream, StorageError> {
        let content = self.download(path).await?;
        Ok(futures_util::stream::iter([Ok(Bytes::from(content))]).boxed())
    }

    /// Deletes the file at `path`.
    async fn delete(&self, path: &Path) -> Result<(), StorageError>;

    /// Lists what is under `path`, and under its folders too if `recursive`.
    async fn list(&self, path: &Path, recursive: bool) -> Result<Vec<StoredFile>, StorageError>;
}

/// The panel's handle to file storage. Cheap to clone.
#[derive(Clone)]
pub struct Storage(Arc<dyn StorageDriver>);

impl Storage {
    /// What kind of storage this is.
    pub fn kind(&self) -> StorageKind {
        self.0.kind()
    }

    /// The direct upload capability of this data context.
    pub fn direct_uploads(&self) -> Option<&dyn DirectUploadDriver> {
        self.0.direct_uploads()
    }

    /// Wraps a driver.
    pub fn new(driver: impl StorageDriver + 'static) -> Self {
        Self(Arc::new(driver))
    }

    /// Writes `content` at `path`, replacing what is there.
    pub async fn upload(&self, path: &Path, content: &Bytes) -> Result<(), StorageError> {
        self.0.upload(path, content).await
    }

    /// Reads the file at `path`.
    pub async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError> {
        self.0.download(path).await
    }

    /// Reads the file at `path` a piece at a time.
    pub async fn download_stream(&self, path: &Path) -> Result<StorageStream, StorageError> {
        self.0.download_stream(path).await
    }

    /// Deletes the file at `path`.
    pub async fn delete(&self, path: &Path) -> Result<(), StorageError> {
        self.0.delete(path).await
    }

    /// Lists what is under `path`, and under its folders too if `recursive`.
    pub async fn list(
        &self,
        path: &Path,
        recursive: bool,
    ) -> Result<Vec<StoredFile>, StorageError> {
        self.0.list(path, recursive).await
    }
}

impl fmt::Debug for Storage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Storage").finish_non_exhaustive()
    }
}
