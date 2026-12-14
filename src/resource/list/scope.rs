//! Named slices of a list, shown as tabs above it.

use std::sync::Arc;

use sea_orm::Condition;

use crate::resource::Resource;

#[derive(Clone)]
pub(crate) struct Scope {
    pub(crate) key: String,
    pub(crate) label: String,
    condition: Arc<dyn Fn() -> Condition + Send + Sync>,
}

impl Resource {
    /// Add a tab that lists only the rows matching `condition`, which is
    /// worked out on each request. `key` appears in URLs, `label` on the tab.
    ///
    /// A scope is a shortcut, not a permission: the "All" tab still shows
    /// every row.
    ///
    /// ```ignore
    /// .scope("published", "Published", || {
    ///     Condition::all().add(products::Column::Status.eq("published"))
    /// })
    /// ```
    #[must_use]
    pub fn scope<F>(mut self, key: &str, label: &str, condition: F) -> Self
    where
        F: Fn() -> Condition + Send + Sync + 'static,
    {
        self.scopes.push(Scope {
            key: key.to_string(),
            label: label.to_string(),
            condition: Arc::new(condition),
        });
        self
    }

    /// Open the list on the scope called `key`, not on "All". The interface
    /// picks it; a request to the API without a scope still gets every row.
    #[must_use]
    pub fn default_scope(mut self, key: &str) -> Self {
        self.default_scope = Some(key.to_string());
        self
    }

    /// Leave out the "All" tab. It needs a
    /// [`default_scope`](Resource::default_scope). Like any scope this keeps
    /// nobody from rows: that's what [`rows`](Resource::rows) does.
    #[must_use]
    pub fn without_all(mut self) -> Self {
        self.without_all = true;
        self
    }

    /// Show on each tab how many rows it holds, given the search and filters.
    /// It costs a query per tab each time the list is loaded.
    #[must_use]
    pub fn count_scopes(mut self) -> Self {
        self.count_scopes = true;
        self
    }

    /// Why the settings for the tabs make no sense, if they don't.
    pub(crate) fn wrong_scopes(&self) -> Option<String> {
        if let Some(key) = &self.default_scope {
            if !self.scopes.iter().any(|s| &s.key == key) {
                return Some(format!("`default_scope` names `{key}`, which is no scope"));
            }
        } else if self.without_all {
            return Some("`without_all` needs a `default_scope` to open on".to_string());
        }
        (self.count_scopes && self.scopes.is_empty())
            .then(|| "`count_scopes` has no scope to count".to_string())
    }

    /// The condition of the scope called `key`.
    pub(crate) fn condition_of(&self, key: &str) -> Option<Condition> {
        let scope = self.scopes.iter().find(|s| s.key == key)?;
        Some((scope.condition)())
    }
}
