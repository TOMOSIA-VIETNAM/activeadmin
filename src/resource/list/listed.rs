//! Records kept out of the way: not forbidden, only not offered.

use std::sync::Arc;

use sea_orm::Condition;

use crate::resource::{Resource, Rows};

impl Resource {
    /// Show only records matching `condition` where they're browsed or chosen:
    /// the list, `has_many` lists, exports, the search, counts and sums, and
    /// what a `belongs_to` or many-to-many field offers and accepts. It's
    /// asked each time.
    ///
    /// ```ignore
    /// products::resource()
    ///     .list_where(|| Condition::all().add(products::Column::Archived.eq(false)))
    /// ```
    ///
    /// It keeps nobody out, which is what [`rows`](Resource::rows) does: a
    /// record left out still opens by its address, can be changed, and is named
    /// wherever something points at it. The trash shows everything.
    #[must_use]
    pub fn list_where(mut self, condition: impl Fn() -> Condition + Send + Sync + 'static) -> Self {
        self.list_where = Some(match self.list_where.take() {
            Some(earlier) => Arc::new(move || Condition::all().add(earlier()).add(condition())),
            None => Arc::new(condition),
        });
        self
    }

    /// Those of `rows` to browse and choose from.
    pub(crate) fn listed(&self, rows: Rows) -> Rows {
        match &self.list_where {
            Some(condition) => rows.and(condition()),
            None => rows,
        }
    }
}
