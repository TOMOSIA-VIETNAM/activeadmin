use std::{cmp::Ordering, collections::HashSet};

use serde_json::Value;

use super::{CustomRepo, SourceColumn, SourcePage, SourcePredicate, SourceQuery};
use crate::Id;

pub(crate) struct ArrayRepo {
    pub(crate) columns: Vec<SourceColumn>,
    pub(crate) records: Vec<Value>,
}

impl CustomRepo for ArrayRepo {
    fn columns(&self) -> Vec<SourceColumn> {
        self.columns.clone()
    }

    fn check(&self) -> Result<(), String> {
        let uuid = self
            .columns
            .iter()
            .any(|field| field.name == "id" && field.kind == sea_orm::ColumnType::Uuid);
        let mut seen = HashSet::new();
        for row in &self.records {
            let id = Id::from_json(&row["id"]).filter(|id| id.is_uuid() == uuid);
            if !id.is_some_and(|id| seen.insert(id)) {
                return Err("array source needs distinct records with a valid ID".into());
            }
        }
        Ok(())
    }

    async fn page(&self, query: SourceQuery) -> Result<SourcePage, String> {
        Ok(query.select(&self.records))
    }

    async fn find(&self, id: Id) -> Result<Option<Value>, String> {
        Ok(self
            .records
            .iter()
            .find(|row| Id::from_json(&row["id"]) == Some(id))
            .cloned())
    }
}

impl SourceQuery {
    /// Apply the list query to a complete array, including an array returned
    /// by an API that does not support sorting, filters or pagination.
    pub fn select(&self, records: &[Value]) -> SourcePage {
        let search = self
            .search
            .as_ref()
            .map(|(text, columns)| (text.to_lowercase(), columns));
        let mut selected: Vec<_> = records
            .iter()
            .filter(|row| {
                search.as_ref().is_none_or(|(text, columns)| {
                    columns.iter().any(|key| contains(&row[key], text))
                }) && self
                    .filters
                    .iter()
                    .all(|(key, filter)| filter.matches(&row[key]))
            })
            .collect();
        let total = selected.len() as u64;
        if self.limit == 0 {
            return SourcePage {
                total,
                records: Vec::new(),
            };
        }
        selected.sort_by(|left, right| {
            self.sort
                .iter()
                .map(|(key, descending)| {
                    let ordering = if key == "id" {
                        Id::from_json(&left[key]).cmp(&Id::from_json(&right[key]))
                    } else {
                        ordered(&left[key], &right[key])
                    };
                    if *descending {
                        ordering.reverse()
                    } else {
                        ordering
                    }
                })
                .find(|order| *order != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        });
        SourcePage {
            total,
            records: selected
                .into_iter()
                .skip(usize::try_from(self.offset).unwrap_or(usize::MAX))
                .take(usize::try_from(self.limit).unwrap_or(usize::MAX))
                .cloned()
                .collect(),
        }
    }
}

impl SourcePredicate {
    fn matches(&self, value: &Value) -> bool {
        match self {
            Self::Present(present) => *present != value.is_null(),
            Self::Contains(text) => contains(value, &text.to_lowercase()),
            Self::Equals(bound) => value == bound,
            Self::In(bounds) => bounds.contains(value),
            Self::From(bound) => comparable(value, bound).is_some_and(|order| order.is_ge()),
            Self::To(bound) => comparable(value, bound).is_some_and(|order| order.is_le()),
        }
    }
}

fn contains(value: &Value, text: &str) -> bool {
    value
        .as_str()
        .is_some_and(|value| value.to_lowercase().contains(text))
}

fn ordered(left: &Value, right: &Value) -> Ordering {
    comparable(left, right).unwrap_or_else(|| {
        (!left.is_null(), left.to_string()).cmp(&(!right.is_null(), right.to_string()))
    })
}

fn comparable(left: &Value, right: &Value) -> Option<Ordering> {
    let integer = |value: &Value| {
        value
            .as_i64()
            .map(i128::from)
            .or_else(|| value.as_u64().map(i128::from))
    };
    if let (Some(a), Some(b)) = (integer(left), integer(right)) {
        return Some(a.cmp(&b));
    }
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a.as_f64()?.partial_cmp(&b.as_f64()?),
        (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
        (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(b)),
        _ => None,
    }
}
