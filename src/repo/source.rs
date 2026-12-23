//! Adapter between the panel and sources whose records live outside SeaORM.

use std::{collections::HashSet, future::Future};

use async_trait::async_trait;
use sea_orm::{sea_query::sea_value_to_json_value, ColumnType, DatabaseConnection, DbErr};
use serde_json::{Map, Value};

use super::{Filter, Query, Repo, Written};
use crate::{Action, Id, Rows};

mod array;
pub(crate) use array::ArrayRepo;

/// A field supplied by a custom repository. The type describes the JSON
/// values the panel receives and validates. No SQL table is used.
#[derive(Clone, Debug)]
pub struct SourceColumn {
    pub name: String,
    pub kind: ColumnType,
    pub nullable: bool,
}

/// The search, order and filters the resource has declared.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct SourceQuery {
    pub offset: u64,
    pub limit: u64,
    pub search: Option<(String, Vec<String>)>,
    /// Column keys and whether to sort them descending. Ends with an ID
    /// tie-breaker unless the ID is already present.
    pub sort: Vec<(String, bool)>,
    pub filters: Vec<(String, SourcePredicate)>,
}

/// A predicate against a column in a custom source.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum SourcePredicate {
    Equals(Value),
    In(Vec<Value>),
    Contains(String),
    From(Value),
    To(Value),
    Present(bool),
}

/// A page and the number of matching records before paging.
#[derive(Clone, Debug)]
pub struct SourcePage {
    pub records: Vec<Value>,
    pub total: u64,
}

/// An app-owned source of records for [`Resource::custom`](crate::Resource::custom).
///
/// A source returns JSON objects with unique integer, UUID or string IDs. Apply the
/// query's search, filters and sort before slicing the page. The app configures
/// the source's endpoint and credentials, if any.
pub trait CustomRepo: Send + Sync + 'static {
    fn columns(&self) -> Vec<SourceColumn>;

    /// Check source configuration at mount, without contacting it.
    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    fn page(&self, query: SourceQuery) -> impl Future<Output = Result<SourcePage, String>> + Send;
    fn find(&self, id: Id) -> impl Future<Output = Result<Option<Value>, String>> + Send;

    /// Advertise only the write operations implemented by this source.
    fn supports(&self, action: Action) -> bool {
        action == Action::Read
    }

    fn create(
        &self,
        _values: Map<String, Value>,
    ) -> impl Future<Output = Result<Value, String>> + Send {
        async { Err("creation is unsupported".into()) }
    }

    fn update(
        &self,
        _id: Id,
        _patch: Map<String, Value>,
    ) -> impl Future<Output = Result<Option<Value>, String>> + Send {
        async { Err("updates are unsupported".into()) }
    }

    fn delete(&self, _id: Id) -> impl Future<Output = Result<bool, String>> + Send {
        async { Err("deletion is unsupported".into()) }
    }
}

pub(crate) struct SourceRepo<S> {
    name: String,
    columns: Vec<SourceColumn>,
    source: S,
}

impl<S: CustomRepo> SourceRepo<S> {
    pub(crate) fn new(name: &str, source: S) -> Self {
        let columns = source.columns();
        Self {
            name: format!("custom:{name}"),
            columns,
            source,
        }
    }

    fn column(&self, column: &str) -> Option<&SourceColumn> {
        self.columns.iter().find(|field| field.name == column)
    }

    fn record_id(&self, record: &Value) -> Result<Id, DbErr> {
        self.read_id("id", record)
            .ok_or_else(|| source_error("provider returned a record without a valid ID"))
    }

    fn check_record(&self, record: &Value, id: Id) -> Result<(), DbErr> {
        if self.record_id(record)? == id {
            Ok(())
        } else {
            Err(source_error(
                "provider returned a different ID than requested",
            ))
        }
    }

    async fn read(&self, query: &Query, offset: u64, limit: u64) -> Result<SourcePage, DbErr> {
        if matches!(query.rows, Rows::None) {
            return Ok(SourcePage {
                records: Vec::new(),
                total: 0,
            });
        }
        if !matches!(query.rows, Rows::All)
            || query.scope.is_some()
            || !query.search_also.is_empty()
            || !query.order_values.is_empty()
        {
            return unsupported();
        }
        let mut sort: Vec<_> = query
            .sort
            .iter()
            .map(|(key, desc)| (query.column(key).to_owned(), *desc))
            .collect();
        if !sort.iter().any(|(key, _)| key == "id") {
            let descending = sort.last().is_none_or(|(_, descending)| *descending);
            sort.push(("id".to_owned(), descending));
        }
        let filters = query
            .filters
            .iter()
            .map(|(key, filter)| {
                predicate(filter).map(|filter| (query.column(key).to_owned(), filter))
            })
            .collect::<Result<_, _>>()?;
        self.read_query(SourceQuery {
            offset,
            limit,
            search: query.search.clone(),
            sort,
            filters,
        })
        .await
    }

    async fn read_query(&self, request: SourceQuery) -> Result<SourcePage, DbErr> {
        let SourceQuery { offset, limit, .. } = request;
        let page = self.source.page(request).await.map_err(source_error)?;
        if page.records.len() as u64 != page.total.saturating_sub(offset).min(limit) {
            return Err(source_error(
                "provider returned an inconsistent page length or total",
            ));
        }
        let mut seen = HashSet::new();
        for record in &page.records {
            if !seen.insert(self.record_id(record)?) {
                return Err(source_error("provider returned a duplicate ID"));
            }
        }
        Ok(page)
    }
}

pub(crate) const SOURCE_UNAVAILABLE: &str = "activeadmin: source unavailable";

fn source_error(reason: impl std::fmt::Display) -> DbErr {
    tracing::warn!(target: "loco_rs::station", %reason, "custom resource request failed");
    DbErr::Custom(SOURCE_UNAVAILABLE.into())
}

fn unsupported<T>() -> Result<T, DbErr> {
    Err(source_error(
        "custom resource cannot run this SQL operation",
    ))
}

fn predicate(filter: &Filter) -> Result<SourcePredicate, DbErr> {
    use SourcePredicate as P;
    Ok(match filter {
        Filter::Equals(value) => P::Equals(sea_value_to_json_value(value)),
        Filter::In(values) => P::In(values.iter().map(sea_value_to_json_value).collect()),
        Filter::Contains(value) => P::Contains(value.clone()),
        Filter::From(value) => P::From(value.clone()),
        Filter::To(value) => P::To(value.clone()),
        Filter::Present(value) => P::Present(*value),
        Filter::Matches(_) | Filter::Calendar { .. } => return unsupported(),
    })
}

#[async_trait]
impl<S: CustomRepo> Repo for SourceRepo<S> {
    fn nullable(&self, column: &str) -> Option<bool> {
        self.column(column).map(|field| field.nullable)
    }

    fn column_type(&self, column: &str) -> Option<ColumnType> {
        self.column(column).map(|field| field.kind.clone())
    }

    fn columns(&self) -> Vec<(String, ColumnType)> {
        self.columns
            .iter()
            .map(|field| (field.name.clone(), field.kind.clone()))
            .collect()
    }

    fn table(&self) -> String {
        self.name.clone()
    }

    fn custom(&self) -> bool {
        true
    }

    fn supports(&self, action: Action) -> bool {
        self.source.supports(action)
    }

    fn check_source(&self) -> Result<(), String> {
        let mut names = HashSet::new();
        for column in &self.columns {
            if column.name.trim().is_empty() || !names.insert(&column.name) {
                return Err(format!(
                    "custom source field `{}` is empty or repeated",
                    column.name
                ));
            }
        }
        if self.nullable("id") != Some(false) {
            return Err("custom source needs a non-null `id`".into());
        }
        self.source.check()
    }

    async fn count(&self, _: &DatabaseConnection, query: &Query) -> Result<u64, DbErr> {
        Ok(self.read(query, 0, 0).await?.total)
    }

    async fn rows(
        &self,
        _: &DatabaseConnection,
        query: &Query,
        offset: u64,
        limit: u64,
    ) -> Result<Vec<Value>, DbErr> {
        Ok(self.read(query, offset, limit).await?.records)
    }

    async fn list(
        &self,
        _: &DatabaseConnection,
        query: &Query,
    ) -> Result<(Vec<Value>, u64), DbErr> {
        let offset = (query.page - 1).saturating_mul(query.per_page);
        let page = self.read(query, offset, query.per_page).await?;
        Ok((page.records, page.total))
    }

    async fn find(
        &self,
        _: &DatabaseConnection,
        id: Id,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        match rows {
            Rows::None => return Ok(None),
            Rows::Where(_) => return unsupported(),
            Rows::All => {}
        }
        let record = self.source.find(id).await.map_err(source_error)?;
        if let Some(record) = &record {
            self.check_record(record, id)?;
        }
        Ok(record)
    }

    async fn pick(
        &self,
        db: &DatabaseConnection,
        ids: Option<Vec<Id>>,
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        match rows {
            Rows::None => return Ok(Vec::new()),
            Rows::Where(_) => return unsupported(),
            Rows::All => {}
        }
        if let Some(ids) = ids {
            let mut records = Vec::new();
            for id in ids {
                if let Some(record) = self.find(db, id, rows).await? {
                    records.push(record);
                }
            }
            return Ok(records);
        }
        Ok(self
            .read_query(SourceQuery {
                limit,
                sort: vec![("id".into(), true)],
                ..SourceQuery::default()
            })
            .await?
            .records)
    }

    async fn matching(
        &self,
        _: &DatabaseConnection,
        column: &str,
        text: &str,
        _: &[Id],
        limit: u64,
        rows: &Rows,
    ) -> Result<Vec<Value>, DbErr> {
        match rows {
            Rows::None => return Ok(Vec::new()),
            Rows::Where(_) => return unsupported(),
            Rows::All => {}
        }
        Ok(self
            .read_query(SourceQuery {
                limit,
                search: Some((text.to_owned(), vec![column.to_owned()])),
                sort: vec![("id".into(), true)],
                ..SourceQuery::default()
            })
            .await?
            .records)
    }

    async fn create(
        &self,
        _: &DatabaseConnection,
        input: Map<String, Value>,
        rows: &Rows,
    ) -> Result<Option<Value>, DbErr> {
        match rows {
            Rows::None => return Ok(None),
            Rows::Where(_) => return unsupported(),
            Rows::All => {}
        }
        let row = self.source.create(input).await.map_err(source_error)?;
        self.record_id(&row)?;
        Ok(Some(row))
    }

    async fn update(
        &self,
        _: &DatabaseConnection,
        id: Id,
        input: Map<String, Value>,
        rows: &Rows,
        expected: &[(String, Value)],
    ) -> Result<Written, DbErr> {
        if matches!(rows, Rows::None) {
            return Ok(Written::NotFound);
        }
        if !matches!(rows, Rows::All) || !expected.is_empty() {
            return unsupported();
        }
        match self.source.update(id, input).await.map_err(source_error)? {
            Some(row) => {
                self.check_record(&row, id)?;
                Ok(Written::Saved(row))
            }
            None => Ok(Written::NotFound),
        }
    }

    async fn delete_source(&self, id: Id, rows: &Rows) -> Result<bool, DbErr> {
        match rows {
            Rows::All => self.source.delete(id).await.map_err(source_error),
            Rows::None => Ok(false),
            Rows::Where(_) => unsupported(),
        }
    }
}
