//! Saving a record as a draft, and publishing it when it's ready.

use super::{access::Gate, Resource};
use crate::Context;

/// What the status column holds.
pub(crate) const DRAFT: &str = "draft";
pub(crate) const PUBLISHED: &str = "published";

impl Resource {
    /// Keep each record as a draft until someone publishes it. `status` is a
    /// text column, `"draft"` or `"published"`, and `published_at` a nullable
    /// timestamp, set when the record is published and cleared when it's taken
    /// back. The panel writes both, so no field may edit them; show the status
    /// with a read-only field, such as a [`status`](crate::Field::status):
    ///
    /// ```ignore
    /// posts::resource()
    ///     .drafts("status", "published_at")
    ///     .field(
    ///         Field::status("status")
    ///             .neutral(&["draft"])
    ///             .success(&["published"])
    ///             .readonly(),
    ///     )
    /// ```
    ///
    /// The forms of a new record, and of a draft, have **Save draft** and
    /// **Publish**; a published record has **Save** and **Unpublish**. A new
    /// record is a draft. Over the API, `"_publish": true` or `false` in a
    /// `POST`, `PUT` or `PATCH` publishes or unpublishes, and without it the
    /// state stays.
    ///
    /// Your own pages show what has `status = 'published'`; the panel shows all.
    #[must_use]
    pub fn drafts(mut self, status: &str, published_at: &str) -> Self {
        self.drafts = Some((status.to_string(), published_at.to_string()));
        self
    }

    /// Let only users `check` says yes to publish and unpublish. Everyone who
    /// may edit can save drafts. Without it, anyone who may edit can publish.
    #[must_use]
    pub fn publish_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = bool> + Send + 'static,
    {
        self.publisher = Some(Gate::after(self.publisher.take(), check));
        self
    }

    /// What's wrong with the declared draft columns, if anything.
    pub(crate) fn bad_drafts(&self) -> Option<String> {
        let Some((status, at)) = &self.drafts else {
            return self
                .publisher
                .is_some()
                .then(|| "`publish_if` needs `drafts`".to_string());
        };
        if status == at {
            return Some("`drafts` needs two columns, not one".to_string());
        }
        for column in [status, at] {
            if self.repo.nullable(column).is_none() {
                return Some(format!("`drafts`: no column `{column}`"));
            }
        }
        if !self.repo.is_text(status) {
            return Some(format!("`drafts`: `{status}` needs a text column"));
        }
        if self.repo.time_zoned(at).is_none() || self.repo.nullable(at) != Some(true) {
            return Some(format!(
                "`drafts`: `{at}` needs a nullable timestamp column"
            ));
        }
        self.fields
            .iter()
            .find(|f| (&f.key == status || &f.key == at) && f.writable())
            .map(|f| {
                format!(
                    "`{}` is kept by `drafts`, so no field may edit it: make it `readonly`",
                    f.key
                )
            })
    }
}
