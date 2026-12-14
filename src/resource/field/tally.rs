//! Numbers worked out over the records that point back at one.

use serde::Serialize;

use crate::resource::{Field, Kind};

/// What a [`Field::count`] or [`Field::sum`] is made of.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Tally {
    /// Name of the resource whose records are counted.
    pub resource: String,
    /// Its foreign key.
    pub key: String,
    /// The column to add up; `None` counts the records.
    pub sum: Option<String>,
}

impl Field {
    /// How many records of `resource` point here through its `belongs_to`
    /// field `key`. Records the user can't reach, or in the trash, aren't
    /// counted, and a user who may not read them doesn't get the field.
    ///
    /// ```ignore
    /// Field::count("products_count", "products", "category_id").sortable()
    /// ```
    pub fn count(name: &str, resource: &str, key: &str) -> Self {
        Self::tallied(name, resource, key, None)
    }

    /// The same records' `column` added up, which holds integers or floats.
    ///
    /// ```ignore
    /// Field::sum("stock_total", "products", "category_id", "stock")
    /// ```
    pub fn sum(name: &str, resource: &str, key: &str, column: &str) -> Self {
        Self::tallied(name, resource, key, Some(column.to_string()))
    }

    fn tallied(name: &str, resource: &str, key: &str, sum: Option<String>) -> Self {
        let mut field = Self::new(name, Kind::Aggregate).readonly();
        field.on_form = false;
        field.tally = Some(Tally {
            resource: resource.to_string(),
            key: key.to_string(),
            sum,
        });
        field
    }
}
