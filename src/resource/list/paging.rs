//! How a resource's list starts out: its order and the size of its pages.

use crate::{id::IdKind, resource::Resource};

/// How a list is split into pages. See [`Resource::pagination`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Pagination {
    /// Numbered pages, with the number of rows and of pages.
    #[default]
    Numbered,
    /// Numbered pages, without counting the rows.
    Countless,
    /// Previous and next, each page found from the row it starts after, so the
    /// last page of millions of rows is as quick as the first. Nothing is
    /// counted, and rows added or removed meanwhile don't shift the pages.
    ///
    /// The list must be ordered by columns of its own table: `mount` refuses a
    /// `sortable` field that is computed, counted, summed, ordered by the name
    /// it shows or read through another record. A search answered by
    /// [`search_ids`](Resource::search_ids), in order of relevance, is paged
    /// as [`Countless`](Pagination::Countless). Not with `count_scopes`,
    /// `reorderable` or a custom source. Needs a
    /// [`ActiveAdmin::signing_key`](crate::ActiveAdmin::signing_key) outside a Loco
    /// app.
    Cursor,
}

/// Rows on a page unless the resource says otherwise.
pub(crate) const PER_PAGE: u64 = 20;
/// Sizes a user can switch between, besides the resource's own, unless the
/// panel says otherwise.
pub(crate) const PAGE_SIZES: [u64; 3] = [PER_PAGE, 50, 100];
/// Most columns a list is sorted by at once.
pub(crate) const MAX_SORT: usize = 3;
/// Most rows a page may hold.
pub(crate) const MAX_PER_PAGE: u64 = 100;

impl Resource {
    /// List records by this column, smallest or first in the alphabet at the
    /// top, until the user sorts by another. Without it the newest come first.
    ///
    /// ```ignore
    /// .default_sort("name")
    /// ```
    #[must_use]
    pub fn default_sort(mut self, column: &str) -> Self {
        self.sort = vec![(column.to_string(), false)];
        self
    }

    /// The same, from the largest, latest or last.
    ///
    /// ```ignore
    /// .default_sort_desc("published_at")
    /// ```
    #[must_use]
    pub fn default_sort_desc(mut self, column: &str) -> Self {
        self.sort = vec![(column.to_string(), true)];
        self
    }

    /// Where rows are equal by what was sorted on before, order them by this
    /// column, smallest first. A list sorts by three columns at most.
    ///
    /// ```ignore
    /// .default_sort("status").then_sort_desc("price")
    /// ```
    #[must_use]
    pub fn then_sort(mut self, column: &str) -> Self {
        self.sort.push((column.to_string(), false));
        self
    }

    /// The same, from the largest, latest or last.
    #[must_use]
    pub fn then_sort_desc(mut self, column: &str) -> Self {
        self.sort.push((column.to_string(), true));
        self
    }

    /// Rows on a page of the list, from 1 to 100. Otherwise it's the
    /// panel's [`per_page`](crate::ActiveAdmin::per_page), or 20. Users can still
    /// switch to the [`per_page_steps`](crate::ActiveAdmin::per_page_steps).
    #[must_use]
    pub fn per_page(mut self, rows: u64) -> Self {
        self.per_page = Some(rows);
        self
    }

    /// How the list is paged. Numbered pages, unless said otherwise.
    ///
    /// ```ignore
    /// events::resource().pagination(Pagination::Cursor)
    /// ```
    #[must_use]
    pub fn pagination(mut self, pagination: Pagination) -> Self {
        self.pagination = pagination;
        self
    }

    /// Page through the list without counting its rows, for a table so large
    /// that `COUNT(*)` is slow. The list says neither how many there are nor
    /// how many pages, only whether there's a next one. Not with
    /// [`count_scopes`](Resource::count_scopes). The same as
    /// [`pagination(Pagination::Countless)`](Resource::pagination).
    #[must_use]
    pub fn countless(self) -> Self {
        self.pagination(Pagination::Countless)
    }

    /// Load the next page as the user scrolls to the end of the table, with a
    /// **Load more** button as the fallback, instead of numbered pages. Pages
    /// are the same size as before and the address keeps the last one loaded,
    /// so going back brings the rows back. Not with
    /// [`reorderable`](Resource::reorderable).
    ///
    /// ```ignore
    /// events::resource().infinite_scroll()
    /// ```
    #[must_use]
    pub fn infinite_scroll(mut self) -> Self {
        self.infinite_scroll = true;
        self
    }

    /// Let users group the table's rows under a header for each value of one of
    /// these columns, picked in a **Group by** menu. The rows are sorted by the
    /// column first, so a group is together; a header says how many of its rows
    /// are on the page, and folds its rows away. The columns must be sortable
    /// fields of the resource.
    ///
    /// ```ignore
    /// .group_by(&["status", "category_id"])
    /// ```
    #[must_use]
    pub fn group_by(mut self, columns: &[&str]) -> Self {
        self.group_by = columns.iter().map(|c| c.to_string()).collect();
        self
    }

    /// Open the list already grouped by this column, one of
    /// [`group_by`](Resource::group_by)'s. Users can still pick another or none.
    #[must_use]
    pub fn default_group(mut self, column: &str) -> Self {
        self.default_group = Some(column.to_string());
        self
    }

    /// The columns the list is sorted by to begin with, and whether each
    /// descends.
    pub(crate) fn starting_sort(&self) -> Vec<(String, bool)> {
        if let Some(position) = &self.position {
            return vec![(position.clone(), false)];
        }
        if !self.sort.is_empty() {
            return self.sort.clone();
        }
        // Newest first. Random UUIDs and string ids don't say which that is.
        let dated = self.id_kind() != IdKind::Int && self.repo.nullable("created_at").is_some();
        let column = if dated { "created_at" } else { "id" };
        vec![(column.to_string(), true)]
    }

    pub(crate) fn page_size(&self) -> u64 {
        self.per_page.unwrap_or(self.usual_page_size)
    }

    /// Every size the user can pick, smallest first.
    pub(crate) fn page_sizes(&self) -> Vec<u64> {
        let mut sizes = self.page_steps.clone();
        sizes.push(self.page_size());
        sizes.sort_unstable();
        sizes.dedup();
        sizes
    }
}
