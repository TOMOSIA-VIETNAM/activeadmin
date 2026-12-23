//! Search that the declared columns don't express on their own.

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use sea_orm::{
    sea_query::{CaseStatement, Expr, SimpleExpr, Value},
    Condition, DbErr,
};

use crate::{repo::Query, resource::Resource, Context, Id};

/// A match added to the search box, built from the text the user typed.
type SearchWith = Arc<dyn Fn(&str) -> Condition + Send + Sync>;

/// The app's search engine, as given to [`Resource::search_ids`].
type SearchIds = Arc<
    dyn Fn(Context, SearchRequest) -> Pin<Box<dyn Future<Output = Result<Vec<Id>, String>> + Send>>
        + Send
        + Sync,
>;

/// The most ids taken from a search engine for one search: Meilisearch's own
/// default, and well within what a database takes in one statement.
const MAX_FOUND: usize = 1000;

/// How long a search engine has to answer, unless
/// [`search_timeout`](Resource::search_timeout) says otherwise.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The sort that means "as the search engine ranked them". A column can't be
/// called this.
pub(super) const RELEVANCE: &str = "station:relevance";

pub(crate) const SEARCH_UNAVAILABLE: &str = "activeadmin: search unavailable";

/// What a search engine has answered during one request, so that the page, its
/// counts and each facet ask it once and agree.
pub(crate) type Searched = Arc<Mutex<HashMap<(String, Option<String>, String), Arc<[Id]>>>>;

/// What a search engine is asked, in [`Resource::search_ids`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct SearchRequest {
    /// What was typed in the search box, trimmed and never empty.
    pub text: String,
    /// Who is searching.
    pub user_pid: String,
    /// The tenant selected by the route, if it has one.
    pub tenant: Option<String>,
    /// The most ids that will be used. Ask the engine for this many.
    pub limit: u64,
}

/// The app's own ways to search a resource.
#[derive(Clone, Default)]
pub(in crate::resource) struct Search {
    /// Set by [`Resource::search_with`].
    pub(super) with: Option<SearchWith>,
    /// Set by [`Resource::search_ids`].
    ids: Option<SearchIds>,
    /// Set by [`Resource::search_timeout`].
    timeout: Option<std::time::Duration>,
}

impl Search {
    /// Whether the app decides what a search finds.
    pub(in crate::resource) fn declared(&self) -> bool {
        self.with.is_some() || self.ids.is_some()
    }
}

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
        self.search.with = Some(Arc::new(condition));
        self
    }

    /// Let a search engine of the app's (Meilisearch, Elasticsearch...) answer
    /// the search box: `find` returns the ids that match, best first.
    ///
    /// The ids only narrow what the database would show: `rows`, scopes,
    /// filters, the trash and tenancy still apply, and ids that match no such
    /// record are ignored. They are shown in the order given until the user
    /// sorts by a column. An error, or no answer within
    /// [`search_timeout`](Resource::search_timeout), is logged and the user is
    /// told that search isn't available.
    ///
    /// ```ignore
    /// products::resource().search_ids(|_ctx, request| async move {
    ///     engine::products(&request.text, request.limit).await
    /// })
    /// ```
    #[must_use]
    pub fn search_ids<F, Fut, E>(mut self, find: F) -> Self
    where
        F: Fn(Context, SearchRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<Id>, E>> + Send + 'static,
        E: std::fmt::Display,
    {
        self.search.ids = Some(Arc::new(move |ctx, request| {
            let found = find(ctx, request);
            Box::pin(async move { found.await.map_err(|error| error.to_string()) })
        }));
        self
    }

    /// How long [`search_ids`](Resource::search_ids) has to answer. 5 seconds
    /// unless said otherwise.
    #[must_use]
    pub fn search_timeout(mut self, timeout: Duration) -> Self {
        self.search.timeout = Some(timeout);
        self
    }

    /// Whether a search box has anything to ask this resource.
    pub(crate) fn searches(&self) -> bool {
        self.search.declared() || self.fields.iter().any(|field| field.searchable)
    }

    /// Whether a search puts the best match first.
    pub(crate) fn ranks(&self) -> bool {
        self.search.ids.is_some()
    }

    pub(crate) fn check_search(&self) -> Result<(), String> {
        if self.search.ids.is_none() {
            return match self.search.timeout {
                Some(_) => Err("`search_timeout` needs `search_ids`".into()),
                None => Ok(()),
            };
        }
        if self.search.timeout.is_some_and(|timeout| timeout.is_zero()) {
            return Err("`search_timeout` must be more than zero".into());
        }
        if self.singleton {
            return Err("`search_ids` requires a resource list".into());
        }
        if self.search.with.is_some() {
            return Err("`search_with` can't be combined with `search_ids`, \
                        which alone answers the search box"
                .into());
        }
        if let Some(field) = self.fields.iter().find(|field| field.searchable) {
            return Err(format!(
                "field `{}` is `searchable`, which does nothing when `search_ids` \
                 answers the search box",
                field.key
            ));
        }
        Ok(())
    }

    /// Narrow `query` to what the search engine finds for its text, and order
    /// by rank if nothing else was asked. Leaves other resources as they are.
    pub(crate) async fn apply_search_ids(
        &self,
        query: &mut Query,
        ctx: &Context,
        user_pid: &str,
        tenant: Option<&str>,
        searched: &Searched,
    ) -> Result<(), DbErr> {
        let (Some(find), Some((text, _))) = (&self.search.ids, &query.search) else {
            return Ok(());
        };
        let asked = (
            self.name.clone(),
            tenant.map(str::to_owned),
            text.to_owned(),
        );
        let known = searched
            .lock()
            .ok()
            .and_then(|found| found.get(&asked).cloned());
        let ids = match known {
            Some(ids) => ids,
            None => {
                let request = SearchRequest {
                    text: text.to_owned(),
                    user_pid: user_pid.to_owned(),
                    tenant: tenant.map(str::to_owned),
                    limit: MAX_FOUND as u64,
                };
                let timeout = self.search.timeout.unwrap_or(TIMEOUT);
                let found = tokio::time::timeout(timeout, find(ctx.clone(), request))
                    .await
                    .unwrap_or_else(|_| Err(format!("no answer within {timeout:?}")))
                    .map_err(|reason| {
                        tracing::error!(
                            target: "loco_rs::station",
                            resource = %self.name,
                            %reason,
                            "admin panel search failed"
                        );
                        DbErr::Custom(SEARCH_UNAVAILABLE.into())
                    })?;
                let mut seen = HashSet::new();
                let ids: Arc<[Id]> = found
                    .into_iter()
                    .filter_map(|id| self.cast(id))
                    .filter(|id| seen.insert(*id))
                    .take(MAX_FOUND)
                    .collect();
                if let Ok(mut known) = searched.lock() {
                    known.insert(asked, ids.clone());
                }
                ids
            }
        };
        query.search_also = vec![self.repo.ids_condition(&ids)];
        if query.sort.iter().any(|(key, _)| key == RELEVANCE) {
            if ids.is_empty() {
                // Nothing to order, and a `CASE` needs at least one arm.
                query.sort.retain(|(key, _)| key != RELEVANCE);
            } else {
                let mut rank = CaseStatement::new();
                for (at, found) in (0_i64..).zip(ids.iter()) {
                    rank = rank.case(
                        self.repo.ids_condition(&[*found]),
                        Expr::Constant(Value::from(at)),
                    );
                }
                query
                    .order_values
                    .insert(RELEVANCE.to_owned(), SimpleExpr::Case(Box::new(rank)));
            }
        }
        Ok(())
    }
}
