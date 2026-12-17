use sea_orm::sea_query::SimpleExpr;
use serde::{Serialize, Serializer};

use crate::{Field, Kind, Resource};

#[derive(Clone, Debug)]
pub(crate) enum FieldOrder {
    Computed(SimpleExpr),
    Display,
}

impl Serialize for FieldOrder {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Computed(_) => "computed",
            Self::Display => "display",
        })
    }
}

impl Field {
    /// Sort this computed field by a SeaQuery expression over the resource's
    /// table. The list supplies the direction and a stable identifier tie-break.
    ///
    /// ```ignore
    /// Field::computed("total", |row| {
    ///     (row["price"].as_i64().unwrap_or(0) * row["stock"].as_i64().unwrap_or(0)).into()
    /// }).sort_by(Expr::col(Alias::new("price")).mul(Expr::col(Alias::new("stock"))))
    /// ```
    #[must_use]
    pub fn sort_by(mut self, expression: impl Into<SimpleExpr>) -> Self {
        self.field_order = Some(FieldOrder::Computed(expression.into()));
        self.sortable = true;
        self
    }

    /// Sort a belongs-to field by the target's display column, within the
    /// target rows this user may read.
    #[must_use]
    pub fn sort_by_display(mut self) -> Self {
        self.field_order = Some(FieldOrder::Display);
        self.sortable = true;
        self
    }
}

impl Resource {
    pub(crate) fn check_field_orders(&self) -> Result<(), String> {
        for field in &self.fields {
            let Some(order) = &field.field_order else {
                continue;
            };
            let right_kind = match order {
                FieldOrder::Computed(_) => {
                    field.kind == Kind::Computed
                        && field.compute.is_some()
                        && self.repo.nullable(&field.key).is_none()
                }
                FieldOrder::Display => {
                    field.kind == Kind::BelongsTo && field.target.is_some() && field.stored()
                }
            };
            if self.singleton || !field.on_index || !right_kind || field.virtual_input {
                return Err(format!("field `{}`: sort_by needs a computed list field and sort_by_display needs a belongs-to list column", field.key));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .chain(self.fields.iter().flat_map(|field| &field.look.list.fields))
            .find(|field| field.field_order.is_some())
        {
            return Err(format!(
                "field `{}` cannot use a list sort expression here",
                field.key
            ));
        }
        Ok(())
    }
}
