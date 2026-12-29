use std::{cmp::Ordering, collections::HashSet};

use serde_json::Value;

use super::{CustomRepo, SourceColumn, SourcePage, SourcePredicate, SourceQuery};
use crate::{id::IdKind, Id};

pub struct ArrayRepo {
    pub columns: Vec<SourceColumn>,
    pub records: Vec<Value>,
}

impl ArrayRepo {
    fn kind(&self) -> Option<IdKind> {
        let column = self.columns.iter().find(|field| field.name == "id")?;
        IdKind::of(&column.kind)
    }

    fn row_id(&self, row: &Value) -> Option<Id> {
        self.kind()?.read(&row["id"])
    }
}

impl CustomRepo for ArrayRepo {
    fn columns(&self) -> Vec<SourceColumn> {
        self.columns.clone()
    }

    fn check(&self) -> Result<(), String> {
        let mut seen = HashSet::new();
        for row in &self.records {
            if !self.row_id(row).is_some_and(|id| seen.insert(id)) {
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
            .find(|row| self.row_id(row) == Some(id))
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
                    let ordering = ordered(&left[key], &right[key]);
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
    match value {
        Value::String(value) => value.to_lowercase().contains(text),
        Value::Number(value) => value.to_string().contains(text),
        // A tags filter asks for an item as the column would write it, quotes
        // and all; a search asks for the words alone.
        Value::Array(items) => items
            .iter()
            .any(|item| contains(item, text) || item.to_string().to_lowercase() == text),
        _ => false,
    }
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::contains;

    #[test]
    fn a_tag_or_a_number_can_be_found() {
        let tags = json!(["rust", "rustic"]);
        // As a tags filter asks, with quotes: the whole item.
        assert!(contains(&tags, "\"rust\""));
        assert!(!contains(&json!(["rustic"]), "\"rust\""));
        // As a search asks: any part.
        assert!(contains(&tags, "rus"));
        assert!(contains(&json!(1204), "20"));
    }
}
