//! Keeping `unique` fields unique, and wording the database's own refusal.

use sea_orm::{DbErr, SqlErr};
use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{id::IdKind, Id, Resource};

impl Actor<'_> {
    /// Refuse values another record already holds. `values` is what's about to
    /// be written; `before` is the record being changed.
    pub(super) async fn check_unique(
        &self,
        resource: &Resource,
        values: &Map<String, Value>,
        before: Option<(Id, &Value)>,
        // Records the same save deletes for good: what they hold is free.
        leaving: &[Value],
    ) -> Result<(), Failure> {
        let mut errors = Map::new();
        for field in &resource.fields {
            let Some(unique) = &field.constraints.unique else {
                continue;
            };
            let columns = std::iter::once(&field.key).chain(&unique.within);
            // A record may keep what it has, even if that already clashes.
            let changed = columns.clone().any(|column| {
                values
                    .get(column)
                    .is_some_and(|new| before.is_none_or(|(_, old)| old[column] != *new))
            });
            if !changed {
                continue;
            }
            // What each column will hold once this is saved.
            let held: Map<String, Value> = columns
                .map(|column| {
                    let value = values
                        .get(column)
                        .or_else(|| before.map(|(_, old)| &old[column]))
                        .cloned()
                        .unwrap_or_default();
                    (column.clone(), value)
                })
                .collect();
            let value = &held[&field.key];
            if value.is_null() || value == "" {
                continue;
            }
            let except = before.map(|(id, _)| id);
            let freed = leaving
                .iter()
                .any(|row| held.iter().all(|(column, value)| row[column] == *value));
            if !freed && resource.repo.exists(&self.ctx.db, held, except).await? {
                errors.insert(field.key.clone(), self.taken(resource, &field.key));
            }
        }
        if before.is_none() && self.key_exists(resource, values).await? {
            return Err(self.key_errors(resource, "errors.key_taken"));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(Failure::Invalid(errors))
        }
    }

    /// Whether a record already has the composite key in `values`. Only a new
    /// record is asked about: a key never changes.
    async fn key_exists(
        &self,
        resource: &Resource,
        values: &Map<String, Value>,
    ) -> Result<bool, Failure> {
        let key = resource.repo.key_columns();
        let held: Map<String, Value> = key
            .iter()
            .filter_map(|column| {
                let value = values.get(column).filter(|value| !value.is_null())?;
                Some((column.clone(), value.clone()))
            })
            .collect();
        if key.is_empty() || held.len() != key.len() {
            return Ok(false);
        }
        Ok(resource.repo.exists(&self.ctx.db, held, None).await?)
    }

    /// A failed write, with a unique index's refusal put under its field.
    pub(super) fn write_failed(
        &self,
        resource: &Resource,
        values: &[String],
        error: DbErr,
    ) -> Failure {
        let key = resource.repo.key_columns();
        let Some(SqlErr::UniqueConstraintViolation(said)) = error.sql_err() else {
            // A part of a composite key that neither the user nor the app gave.
            let text = error.to_string();
            let unfilled = |column: &&String| missing(&text) && names_exactly(&text, column);
            if let Some(column) = key.iter().find(unfilled) {
                return self.key_error(resource, column, "errors.required");
            }
            // A string id that neither the user nor the app gave.
            if resource.id_kind() == IdKind::Text
                && key.is_empty()
                && !values.iter().any(|column| column == "id")
                && missing(&text)
                && names(&text, "id")
            {
                return self.id_error(resource, "errors.required");
            }
            return Failure::Database(error);
        };
        // Another request made the same composite key first. SQLite names its
        // columns, PostgreSQL and MySQL the primary key's index.
        if !key.is_empty()
            && (key.iter().all(|column| names(&said, column))
                || names(&said, "pkey")
                || names(&said, "PRIMARY"))
        {
            return self.key_errors(resource, "errors.key_taken");
        }
        // Which of the written columns it names: one declared unique if there
        // is such, as an index may cover its scope too.
        let mut named: Vec<_> = resource
            .fields
            .iter()
            .filter(|f| values.contains(&f.key) && names(&said, &f.key))
            .collect();
        named.sort_by_key(|f| {
            (
                f.constraints.unique.is_none(),
                std::cmp::Reverse(f.key.len()),
            )
        });
        match named.first() {
            Some(field) => {
                let mut errors = Map::new();
                errors.insert(field.key.clone(), self.taken(resource, &field.key));
                Failure::Invalid(errors)
            }
            None => Failure::Duplicate,
        }
    }

    pub(super) fn taken(&self, resource: &Resource, key: &str) -> Value {
        let label = resource
            .fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| self.messages.field_label(resource, f))
            .unwrap_or_default();
        self.messages.t("errors.taken", &[("field", &label)]).into()
    }
}

/// Whether a database refused a row for having no value in some column.
fn missing(message: &str) -> bool {
    ["NOT NULL", "not-null", "default value"]
        .iter()
        .any(|sign| message.contains(sign))
}

/// Whether a database's message mentions `column` itself, not a longer name
/// that holds it: `line_no` isn't `no`.
fn names_exactly(message: &str, column: &str) -> bool {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
    message.match_indices(column).any(|(at, _)| {
        boundary(message[..at].chars().next_back())
            && boundary(message[at + column.len()..].chars().next())
    })
}

/// Whether a database's message mentions `column`: as `table.column` in
/// SQLite, or inside the index's name in Postgres and MySQL, such as
/// `products_sku_key` or `idx-products-sku`.
fn names(message: &str, column: &str) -> bool {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    message.match_indices(column).any(|(at, _)| {
        boundary(message[..at].chars().next_back())
            && boundary(message[at + column.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::{names, names_exactly};

    #[test]
    fn a_column_is_not_one_that_only_holds_its_name() {
        let message = "NOT NULL constraint failed: order_items.line_no";
        assert!(names_exactly(message, "line_no"));
        assert!(!names_exactly(message, "no"));
        assert!(!names_exactly(message, "order"));
    }

    #[test]
    fn finds_the_column_in_a_refusal() {
        for message in [
            "UNIQUE constraint failed: products.sku",
            "duplicate key value violates unique constraint \"products_sku_key\"",
            "duplicate key value violates unique constraint \"idx-products-sku-unique\"",
        ] {
            assert!(names(message, "sku"), "{message}");
            assert!(!names(message, "name"), "{message}");
        }
        assert!(!names("UNIQUE constraint failed: products.skull", "sku"));
    }
}
