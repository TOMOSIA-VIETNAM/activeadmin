//! Plain-text comments scoped to one resource record and tenant.

use sea_orm::{Condition, DatabaseConnection, DbErr, TransactionTrait};
use serde_json::{Map, Value};

use crate::{
    repo::{exactly, Filter, Holds, Query, Repo, TableSpec},
    Id, Rows,
};

pub const TABLE: TableSpec = TableSpec {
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

pub const PAGE: usize = 50;
pub const MAX_BODY: usize = 4000;

pub struct Thread<'a> {
    pub repo: &'a dyn Repo,
    pub db: &'a DatabaseConnection,
    pub tenant: &'a str,
    pub resource: &'a str,
    pub record: Id,
}

impl Thread<'_> {
    fn condition(&self) -> Condition {
        Condition::all()
            .add(self.exact("tenant_key", self.tenant))
            .add(self.exact("resource", self.resource))
            .add(self.exact("record_id", &self.record.to_string()))
    }

    fn exact(&self, name: &str, value: &str) -> Condition {
        exactly(self.db.get_database_backend(), name, value)
    }

    pub async fn list(&self, before: Option<i64>) -> Result<Vec<Value>, DbErr> {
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

    pub async fn post(&self, pid: &str, body: &str) -> Result<Option<Value>, DbErr> {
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

    pub async fn remove(&self, id: Id, pid: &str) -> Result<bool, DbErr> {
        let rows = self.condition().add(self.exact("user_pid", pid)).into();
        let transaction = self.db.begin().await?;
        let deleted = self.repo.delete(&transaction, id, &rows).await?;
        transaction.commit().await?;
        Ok(deleted)
    }
}
