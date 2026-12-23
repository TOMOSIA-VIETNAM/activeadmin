//! Fields worked out from a record instead of read from a column, and the
//! shaping of rows on their way out.

use std::{fmt, sync::Arc};

use serde_json::{Map, Value};

use crate::resource::{rich_text, Field, Kind, Resource};

type Compute = dyn Fn(&Value) -> Value + Send + Sync;

/// How a computed field gets its value.
#[derive(Clone)]
pub(crate) struct Computer(Arc<Compute>);

impl Computer {
    pub(crate) fn read(&self, record: &Value) -> Value {
        (self.0)(record)
    }
}

impl fmt::Debug for Computer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Computer")
    }
}

impl Field {
    /// A read-only value made from the record. The function gets every column
    /// as JSON, declared or not.
    ///
    /// ```ignore
    /// Field::computed("total", |record| {
    ///     let price = record["price"].as_i64().unwrap_or(0);
    ///     (price * record["stock"].as_i64().unwrap_or(0)).into()
    /// })
    /// ```
    pub fn computed<F>(key: &str, compute: F) -> Self
    where
        F: Fn(&Value) -> Value + Send + Sync + 'static,
    {
        let mut field = Self::new(key, Kind::Computed).readonly();
        field.compute = Some(Computer(Arc::new(compute)));
        field
    }
}

impl Resource {
    /// What leaves the server for a record: its `id`, the declared columns and
    /// the computed fields. Nothing else, so undeclared columns stay private,
    /// and so do passwords.
    pub(crate) fn present(&self, record: Value) -> Value {
        self.present_fields(record, false)
    }

    pub(crate) fn present_preview(&self, record: Value) -> Value {
        self.present_fields(record, true)
    }

    fn present_fields(&self, record: Value, preview: bool) -> Value {
        let mut shown = Map::new();
        shown.insert("id".to_string(), record["id"].clone());
        let kept = |f: &&Field| {
            !matches!(f.kind, Kind::Password | Kind::Preview | Kind::Heading)
                && !f.virtual_input
                && if preview {
                    f.on_preview
                } else {
                    !f.only_on_preview() && !self.expansion_only(f)
                }
        };
        for field in self.fields.iter().filter(kept) {
            let value = match &field.compute {
                _ if field.kind == Kind::Location => field.location_at(&record),
                _ if field.kind == Kind::BelongsToAny => record["_references"][&field.key].clone(),
                // Authorization and the target lookup already resolved these ids.
                _ if field.kind == Kind::RecordLink => record[&field.key].clone(),
                Some(compute) if field.kind == Kind::Array => {
                    field.present_array(compute.read(&record))
                }
                Some(compute) => compute.read(&record),
                None => match &record[field.column_name()] {
                    Value::String(html) if field.as_html => rich_text::clean(html).into(),
                    _ if field.as_html => Value::Null,
                    // Not only the panel writes to the column.
                    Value::String(html) if field.kind == Kind::RichText => {
                        field.clean_html(html).into()
                    }
                    // It's shown as HTML, so what can't be cleaned doesn't go.
                    _ if field.kind == Kind::RichText => Value::Null,
                    stored => field.option_value(stored).into_owned(),
                },
            };
            let mut value = value;
            if field.is_list() {
                field.keep_declared(&mut value);
            }
            shown.insert(field.key.clone(), value);
        }
        self.mark_conditions(&record, &mut shown);
        if let Some(title) = &self.title {
            let told = if self.shows(title, &record) {
                record[title].clone()
            } else {
                Value::Null
            };
            shown.insert("_title".to_string(), told);
        }
        if self.trashed(&record) {
            shown.insert("_trashed".to_string(), Value::Bool(true));
        }
        if let Some(column) = &self.lock {
            shown.insert("_version".to_string(), record[column].clone());
        }
        Value::Object(shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    mod pages {
        use sea_orm::entity::prelude::*;
        use serde::{Deserialize, Serialize};

        #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
        #[sea_orm(table_name = "pages")]
        pub struct Model {
            #[sea_orm(primary_key)]
            pub id: i64,
            pub body: Json,
        }

        #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
        pub enum Relation {}

        impl ActiveModelBehavior for ActiveModel {}
    }

    /// A list of strings would be joined into HTML by the browser.
    #[test]
    fn formatted_text_that_is_not_text_is_left_out() {
        let resource = Resource::new::<pages::Entity, pages::ActiveModel>("pages", "Pages")
            .field(Field::rich_text("body"));
        let shown = resource.present(json!({ "id": 1, "body": ["<img src=x onerror=alert(1)>"] }));
        assert_eq!(shown["body"], Value::Null);
    }
}
