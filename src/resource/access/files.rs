//! What a user may do with the files of a field.

use std::{fmt, future::Future, pin::Pin, sync::Arc};

use crate::Context;
use serde::Serialize;

use super::permission::both;
use crate::resource::Field;

/// Something a user does with a file in a [`Field::file`] or [`Field::files`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAction {
    /// Store a new file, and put it in a record.
    Upload,
    /// Fetch a file a record holds, pictures shown as previews included.
    Download,
    /// Take a file out of a record. Replacing a file is this and an upload.
    Delete,
}

type Check =
    dyn Fn(Context, String, FileAction) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync;

#[derive(Clone)]
pub(crate) struct FileRule(Arc<Check>);

impl FileRule {
    /// What this user may not do.
    pub(crate) async fn denied(&self, ctx: &Context, pid: &str) -> Vec<FileAction> {
        let mut denied = Vec::new();
        for action in [FileAction::Upload, FileAction::Download, FileAction::Delete] {
            if !(self.0)(ctx.clone(), pid.to_string(), action).await {
                denied.push(action);
            }
        }
        denied
    }
}

impl fmt::Debug for FileRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileRule")
    }
}

impl Field {
    /// Let a user upload, download or delete this field's files only when
    /// `check` says yes, given their `pid` and which of the three. This is on
    /// top of the resource's own rules: it can't allow what those refuse.
    ///
    /// ```ignore
    /// Field::file("contract").authorize_files(|ctx, pid, action| async move {
    ///     action == FileAction::Upload || is_legal(&ctx, &pid).await
    /// })
    /// ```
    #[must_use]
    pub fn authorize_files<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String, FileAction) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let earlier = self.file_rule.take();
        self.file_rule = Some(FileRule(Arc::new(
            move |ctx: Context, pid: String, action| {
                let earlier = earlier
                    .as_ref()
                    .map(|e| (e.0)(ctx.clone(), pid.clone(), action));
                let this = check(ctx, pid, action);
                Box::pin(async move { both(earlier, this).await })
            },
        )));
        self
    }

    /// Whether the user this field was prepared for may not do `action`.
    pub(crate) fn denies(&self, action: FileAction) -> bool {
        self.denied_files.contains(&action)
    }
}
