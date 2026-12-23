use std::{future::Future, sync::Arc};

use sea_orm::DatabaseConnection;
use serde_json::Value;

use super::{Boxed, Card, Source};
use crate::{
    repo::{Query, Repo},
    resource::MAX_PER_PAGE,
    Id, Resource, View,
};

pub(super) type ResourceLoad =
    dyn Fn(ResourceCardContext) -> Boxed<Result<Value, String>> + Send + Sync;

/// The records a resource card can summarize on Index or Show.
#[derive(Clone)]
pub struct ResourceCardContext {
    selection: Selection,
}

#[derive(Clone)]
enum Selection {
    Index {
        db: DatabaseConnection,
        repo: Arc<dyn Repo>,
        query: Arc<Query>,
        total: Option<u64>,
    },
    Show(Box<Id>),
}

impl ResourceCardContext {
    pub(crate) fn index(
        db: DatabaseConnection,
        resource: &Resource,
        query: Query,
        total: Option<u64>,
    ) -> Self {
        Self {
            selection: Selection::Index {
                db,
                repo: Arc::clone(&resource.repo),
                query: Arc::new(query),
                total,
            },
        }
    }

    pub(crate) fn show(id: Id) -> Self {
        Self {
            selection: Selection::Show(Box::new(id)),
        }
    }

    /// The open record's ID on Show.
    pub fn record_id(&self) -> Option<Id> {
        match &self.selection {
            Selection::Show(id) => Some(**id),
            Selection::Index { .. } => None,
        }
    }

    /// The number of matching, readable records across all pages on Index,
    /// or one on Show.
    pub async fn count(&self) -> Result<u64, String> {
        match &self.selection {
            Selection::Index {
                total: Some(total), ..
            } => Ok(*total),
            Selection::Index {
                db, repo, query, ..
            } => repo.count(db, query).await.map_err(|err| err.to_string()),
            Selection::Show(_) => Ok(1),
        }
    }

    /// IDs of up to 100 matching records in the current sort order, starting
    /// at `offset` in the full result set. On Show the set is the open record.
    pub async fn ids(&self, offset: u64, limit: u64) -> Result<Vec<Id>, String> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        match &self.selection {
            Selection::Index {
                db, repo, query, ..
            } => {
                let rows = repo
                    .rows(db, query, offset, limit.min(MAX_PER_PAGE))
                    .await
                    .map_err(|err| err.to_string())?;
                Ok(rows
                    .iter()
                    .filter_map(|row| repo.read_id("id", row))
                    .collect())
            }
            Selection::Show(id) if offset == 0 => Ok(vec![**id]),
            Selection::Show(_) => Ok(Vec::new()),
        }
    }
}

impl Card {
    /// A value for the records that match the open resource's Index, or for
    /// its open Show record. Register with [`Resource::card`].
    pub fn resource_value<F, Fut, V>(key: &str, label: &str, load: F) -> Self
    where
        F: Fn(ResourceCardContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<V, String>> + Send + 'static,
        V: Into<Value>,
    {
        Self::new(
            key,
            label,
            Source::ResourceValue(Arc::new(move |ctx| {
                let loading = load(ctx);
                Box::pin(async move { loading.await.map(Into::into) })
            })),
        )
    }

    /// Show a resource card only on Index or only on Show. The default is both.
    #[must_use]
    pub fn visible_on(mut self, view: View) -> Self {
        self.view = Some(view);
        self
    }
}

impl Resource {
    /// Add a [`Card::resource_value`] above this resource's Index and Show pages.
    #[must_use]
    pub fn card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }
}
