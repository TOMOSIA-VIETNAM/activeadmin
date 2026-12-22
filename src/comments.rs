//! Plain-text comments scoped to one resource record and tenant.

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait},
    Condition, DatabaseBackend, DatabaseConnection, DbErr, TransactionTrait,
};
use serde_json::{Map, Value};

use crate::{
    repo::{Filter, Holds, Query, Repo, TableSpec},
    Id, Rows,
};

pub(crate) const TABLE: TableSpec = TableSpec {
    what: "record comments",
    columns: &[
        ("tenant_key", Holds::Text),
        ("resource", Holds::Text),
        ("record_id", Holds::Text),
        ("user_pid", Holds::Text),
        ("body", Holds::Text),
        ("created_at", Holds::Zoned),
    ],
};

pub(crate) const PAGE: usize = 50;
pub(crate) const MAX_BODY: usize = 4000;

pub(crate) struct Thread<'a> {
    pub(crate) repo: &'a dyn Repo,
    pub(crate) db: &'a DatabaseConnection,
    pub(crate) tenant: &'a str,
    pub(crate) resource: &'a str,
    pub(crate) record: Id,
}

impl Thread<'_> {
    fn condition(&self) -> Condition {
        Condition::all()
            .add(self.exact("tenant_key", self.tenant))
            .add(self.exact("resource", self.resource))
            .add(self.exact("record_id", &self.record.to_string()))
    }

    /// Identity strings use exact equality even under a case-insensitive
    /// column collation. Keep the ordinary predicate for the thread index.
    fn exact(&self, name: &str, value: &str) -> Condition {
        let column = Expr::col(Alias::new(name));
        let rule = match self.db.get_database_backend() {
            DatabaseBackend::MySql => "CAST(? AS BINARY)",
            DatabaseBackend::Postgres => "CAST($1 AS text) COLLATE \"C\"",
            DatabaseBackend::Sqlite => "? COLLATE BINARY",
            _ => return Condition::all().add(Expr::val(1).eq(0)),
        };
        Condition::all()
            .add(column.clone().eq(value))
            .add(Expr::cust_with_expr(rule, column).eq(value))
    }

    pub(crate) async fn list(&self, before: Option<i64>) -> Result<Vec<Value>, DbErr> {
        let filters = before
            .map(|id| ("id".to_string(), Filter::To((id - 1).into())))
            .into_iter()
            .collect();
        let limit = PAGE as u64 + 1;
        let query = Query {
            page: 1,
            per_page: limit,
            search: None,
            sort: vec![("id".into(), true)],
            order_values: Default::default(),
            search_also: Vec::new(),
            filters,
            scope: None,
            rows: self.condition().into(),
            columns: Default::default(),
        };
        self.repo.rows(self.db, &query, 0, limit).await
    }

    pub(crate) async fn post(&self, pid: &str, body: &str) -> Result<Option<Value>, DbErr> {
        let input = Map::from_iter([
            ("tenant_key".into(), self.tenant.into()),
            ("resource".into(), self.resource.into()),
            ("record_id".into(), self.record.to_string().into()),
            ("user_pid".into(), pid.into()),
            ("body".into(), body.into()),
            ("created_at".into(), chrono::Utc::now().to_rfc3339().into()),
        ]);
        self.repo.create(self.db, input, &Rows::All).await
    }

    pub(crate) async fn remove(&self, id: Id, pid: &str) -> Result<bool, DbErr> {
        let rows = self.condition().add(self.exact("user_pid", pid)).into();
        let transaction = self.db.begin().await?;
        let deleted = self.repo.delete(&transaction, id, &rows).await?;
        transaction.commit().await?;
        Ok(deleted)
    }
}
