use std::sync::Arc;

use serde_json::Value;

use super::grid::{card_for, Grid};
use crate::{Field, GridCard, Kind, Resource};

#[derive(Clone)]
pub(crate) struct Kanban {
    pub field: String,
    card: Grid,
}

impl Resource {
    /// Group the list's current page by a static select or status field.
    /// The card callback sees the same visible list fields as the grid.
    #[must_use]
    pub fn kanban(
        mut self,
        field: &str,
        card: impl Fn(&Value) -> GridCard + Send + Sync + 'static,
    ) -> Self {
        self.kanban = Some(Kanban {
            field: field.into(),
            card: Arc::new(card),
        });
        self
    }

    pub(crate) fn check_kanban(&self, messages: &crate::i18n::Messages) -> Result<(), String> {
        let Some(board) = &self.kanban else {
            return Ok(());
        };
        if self.singleton || self.view_types.iter().any(|key| key == "kanban") {
            return Err(messages.t("kanban.invalid_resource", &[]));
        }
        if !self.kanban_field().is_some_and(|field| {
            matches!(field.kind, Kind::Select | Kind::Status)
                && field.on_index
                && field.source.is_none()
                && field.options.len() >= 2
                && field.options.iter().all(|choice| !choice.value.is_empty())
        }) {
            return Err(messages.t("kanban.invalid_field", &[("field", &board.field)]));
        }
        Ok(())
    }

    pub(crate) fn kanban_field(&self) -> Option<&Field> {
        let board = self.kanban.as_ref()?;
        self.fields.iter().find(|field| field.key == board.field)
    }

    pub(crate) fn kanban_card(&self, row: &Value) -> Option<GridCard> {
        self.kanban_field()?;
        Some(card_for(
            &self.kanban.as_ref()?.card,
            &self.list_values(row),
        ))
    }
}
