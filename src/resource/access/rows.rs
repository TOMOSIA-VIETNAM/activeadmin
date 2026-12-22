//! Which rows of a resource a user may touch.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::Context;
use sea_orm::Condition;

use crate::resource::Resource;

/// The rows a user may see and change, as [`Resource::rows`] decides.
#[derive(Clone, Debug)]
pub enum Rows {
    /// Every row.
    All,
    /// Not a single one.
    None,
    /// Those matching a condition.
    Where(Condition),
}

impl From<Condition> for Rows {
    fn from(condition: Condition) -> Self {
        Self::Where(condition)
    }
}

type Decide<A> =
    Arc<dyn Fn(Context, String, A) -> Pin<Box<dyn Future<Output = Rows> + Send>> + Send + Sync>;

#[derive(Clone)]
pub(crate) enum RowRule {
    User(Decide<()>),
    Tenant(Decide<String>),
}

impl Resource {
    /// Limit which rows each user can reach, given their `pid`: one shop's
    /// orders, or an author's own posts. Return a [`Condition`] or [`Rows`].
    ///
    /// Rows outside it don't exist as far as that user can tell: they're left
    /// out of lists, exports and dropdowns, and can't be opened, changed,
    /// deleted or acted on. Nor can a record be saved so that it falls outside.
    ///
    /// It doesn't reach queries the app writes itself, such as dashboard cards
    /// and custom actions that look up other records.
    ///
    /// ```ignore
    /// orders::resource().rows(|ctx, pid| async move {
    ///     match shop_of(&ctx, &pid).await {
    ///         Some(shop) => Condition::all().add(orders::Column::ShopId.eq(shop)).into(),
    ///         None => Rows::None,
    ///     }
    /// })
    /// ```
    #[must_use]
    pub fn rows<F, Fut, R>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: Into<Rows>,
    {
        self.row_rule = Some(RowRule::User(Arc::new(move |ctx, pid, ()| {
            let rows = rule(ctx, pid);
            Box::pin(async move { rows.await.into() })
        })));
        self
    }

    /// Like [`Resource::rows`], with the resolved tenant key as a third
    /// argument. Requires [`crate::Station::tenants`].
    #[must_use]
    pub fn tenant_rows<F, Fut, R>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: Into<Rows>,
    {
        self.row_rule = Some(RowRule::Tenant(Arc::new(move |ctx, pid, tenant| {
            let rows = rule(ctx, pid, tenant);
            Box::pin(async move { rows.await.into() })
        })));
        self
    }

    pub(crate) fn needs_tenant(&self) -> bool {
        matches!(&self.row_rule, Some(RowRule::Tenant(_)))
    }

    /// What user `pid` may reach here.
    pub(crate) async fn rows_for(&self, ctx: &Context, pid: &str, tenant: Option<&str>) -> Rows {
        let rows = match (&self.row_rule, tenant) {
            (Some(RowRule::User(rule)), _) => rule(ctx.clone(), pid.to_string(), ()).await,
            (Some(RowRule::Tenant(rule)), Some(key)) => {
                rule(ctx.clone(), pid.to_string(), key.to_string()).await
            }
            (Some(RowRule::Tenant(_)), None) => Rows::None,
            (None, _) => Rows::All,
        };
        self.matching_type(rows)
    }
}

impl Rows {
    /// Those of these rows that also match `condition`.
    pub(crate) fn and(self, condition: Condition) -> Rows {
        match self {
            Rows::All => Rows::Where(condition),
            Rows::None => Rows::None,
            Rows::Where(mine) => Rows::Where(Condition::all().add(mine).add(condition)),
        }
    }
}
