use sea_orm::sea_query::{Alias, Expr, ExprTrait, StringLen};
use sea_orm::{ColumnType, Condition};

use super::{Resource, Rows};

#[derive(Clone)]
pub(crate) struct Discriminator {
    pub(crate) column: String,
    pub(crate) value: String,
}

impl Resource {
    /// Restrict this resource to one type in a shared table. The panel sets
    /// the discriminator when creating a record through this resource.
    #[must_use]
    pub fn discriminator(mut self, column: &str, value: &str) -> Self {
        self.discriminator = Some(Discriminator {
            column: column.to_owned(),
            value: value.to_owned(),
        });
        self
    }

    pub(crate) fn matching_type(&self, rows: Rows) -> Rows {
        match &self.discriminator {
            Some(kind) => rows.and(
                Condition::all().add(
                    Expr::col((Alias::new(self.repo.table()), Alias::new(&kind.column)))
                        .eq(kind.value.clone()),
                ),
            ),
            None => rows,
        }
    }

    pub(crate) fn shares_table(&self, other: &Self) -> bool {
        !self.repo.custom()
            && !other.repo.custom()
            && self.repo.table() == other.repo.table()
            && self.repo.schema() == other.repo.schema()
    }

    pub(crate) fn check_discriminator(&self) -> Result<(), String> {
        let Some(kind) = &self.discriminator else {
            return Ok(());
        };
        if self.repo.custom() || self.singleton {
            return Err("a discriminator needs a table-backed resource with a list".into());
        }
        let column = kind.column.as_str();
        if column == "id" || !self.repo.is_text(column) {
            return Err(format!(
                "discriminator `{column}` needs a text column other than id"
            ));
        }
        let limit = match self.repo.column_type(column) {
            Some(ColumnType::Char(Some(max)) | ColumnType::String(StringLen::N(max))) => Some(max),
            _ => None,
        };
        if kind.value.trim().is_empty()
            || kind.value.chars().any(char::is_control)
            || limit.is_some_and(|max| kind.value.chars().count() > max as usize)
        {
            return Err(format!("invalid discriminator value for `{column}`"));
        }
        if self
            .fields
            .iter()
            .any(|field| field.column_name() == column && field.writable())
            || self.lock.as_deref() == Some(column)
            || self
                .drafts
                .as_ref()
                .is_some_and(|(status, _)| status == column)
        {
            return Err(format!(
                "discriminator `{column}` is assigned by the resource"
            ));
        }
        Ok(())
    }
}
