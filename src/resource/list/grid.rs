use std::sync::Arc;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::{Field, Kind, Resource};

/// Display values for one record in the grid. Text is rendered as plain text.
#[derive(Clone, Debug, Default, Serialize)]
pub struct GridCard {
    pub title: String,
    pub body: Option<String>,
    pub cover: Option<String>,
    pub badge: Option<String>,
}

pub(crate) type Grid = Arc<dyn Fn(&Value) -> GridCard + Send + Sync>;

impl Resource {
    /// Allow the list to switch between its table and a grid. The callback
    /// receives the record's ID and list fields visible to the administrator.
    #[must_use]
    pub fn grid(mut self, card: impl Fn(&Value) -> GridCard + Send + Sync + 'static) -> Self {
        self.grid = Some(Arc::new(card));
        self
    }

    /// Open the list in its grid view by default.
    #[must_use]
    pub fn default_grid(mut self) -> Self {
        self.default_grid = true;
        self
    }

    pub(crate) fn check_grid(&self) -> Result<(), String> {
        if self.default_grid && self.grid.is_none() {
            return Err("default_grid requires a grid declaration".into());
        }
        if self.grid.is_some() && self.singleton {
            return Err("a singleton has no grid list".into());
        }
        Ok(())
    }

    pub(crate) fn grid_card(&self, row: &Value) -> Option<GridCard> {
        let grid = self.grid.as_ref()?;
        Some(card_for(grid, &self.list_values(row)))
    }

    /// ID and list fields visible to the reader, for per-row display callbacks.
    pub(crate) fn list_values(&self, row: &Value) -> Value {
        let mut visible = Map::from_iter([("id".into(), row["id"].clone())]);
        let hidden = row["_hidden"].as_array();
        for field in self.fields.iter().filter(|field| {
            field.on_index
                && !matches!(field.kind, Kind::Hidden | Kind::Password)
                && !hidden.is_some_and(|keys| keys.iter().any(|key| key == field.key.as_str()))
        }) {
            if let Some(value) = row.get(&field.key) {
                visible.insert(field.key.clone(), value.clone());
            }
        }
        Value::Object(visible)
    }
}

pub(super) fn card_for(render: &Grid, row: &Value) -> GridCard {
    let mut card = render(row);
    card.cover = card.cover.and_then(|url| {
        let value = Field::image_url(&Value::String(url))?;
        value.as_str().map(str::to_owned)
    });
    card
}
