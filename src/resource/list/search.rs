//! Search that the declared columns don't express on their own.

use std::sync::Arc;

use sea_orm::Condition;

use crate::resource::Resource;

/// A match added to the search box, built from the text the user typed.
pub(crate) type SearchWith = Arc<dyn Fn(&str) -> Condition + Send + Sync>;

impl Resource {
    /// Also match `q` when `condition` says so. It is or-ed with the
    /// searchable columns, including a [`belongs_to`](crate::Field::belongs_to)
    /// searched by its display column. Asked on every search.
    ///
    /// ```ignore
    /// orders::resource().search_with(|q| {
    ///     Condition::all().add(orders::Column::Number.eq(q))
    /// })
    /// ```
    #[must_use]
    pub fn search_with(
        mut self,
        condition: impl Fn(&str) -> Condition + Send + Sync + 'static,
    ) -> Self {
        self.search_with = Some(Arc::new(condition));
        self
    }

    /// Whether a search box has anything to ask this resource.
    pub(crate) fn searches(&self) -> bool {
        self.search_with.is_some() || self.fields.iter().any(|field| field.searchable)
    }
}
