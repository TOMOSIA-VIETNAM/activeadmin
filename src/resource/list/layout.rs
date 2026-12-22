use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;

use crate::{Field, Kind, Resource, Tone};

pub(crate) type RowTone = Arc<dyn Fn(&Value) -> Option<Tone> + Send + Sync>;

/// Placement and visibility of record controls in list tables.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct RowControls {
    placement: ControlsPlacement,
    floating: bool,
    on_hover: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum ControlsPlacement {
    Left,
    Right,
}

impl Default for RowControls {
    fn default() -> Self {
        Self::right()
    }
}

impl RowControls {
    /// Put the controls before the record's columns.
    pub fn left() -> Self {
        Self {
            placement: ControlsPlacement::Left,
            ..Self::right()
        }
    }

    /// Put the controls after the record's columns, the default.
    pub fn right() -> Self {
        Self {
            placement: ControlsPlacement::Right,
            floating: true,
            on_hover: false,
        }
    }

    /// Keep the controls at the table's edge during horizontal scrolling.
    /// Enabled by default.
    #[must_use]
    pub fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// Reveal controls on hover or keyboard focus on devices with hover.
    /// Controls stay visible on touch devices.
    #[must_use]
    pub fn on_hover(mut self) -> Self {
        self.on_hover = true;
        self
    }
}

/// The smallest viewport that shows a column in the list table.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Breakpoint {
    /// 640px with standard browser font settings.
    Sm,
    /// 768px with standard browser font settings.
    Md,
    /// 1024px with standard browser font settings.
    Lg,
    /// 1280px with standard browser font settings.
    Xl,
    /// 1536px with standard browser font settings.
    TwoXl,
}

impl Field {
    /// Show this column in the list table from this viewport size up.
    /// Card fields are chosen separately with [`Resource::mobile_card`].
    #[must_use]
    pub fn visible_from(mut self, breakpoint: Breakpoint) -> Self {
        self.visible_from = Some(breakpoint);
        self
    }
}

impl Resource {
    /// Choose a color for each row using its visible list fields and ID.
    #[must_use]
    pub fn row_tone(
        mut self,
        tone: impl Fn(&Value) -> Option<Tone> + Send + Sync + 'static,
    ) -> Self {
        self.row_tone = Some(Arc::new(tone));
        self
    }
    /// Offer an application-defined layout or the built-in `"split"` list
    /// with records on one side and a detail or edit form on the other.
    #[must_use]
    pub fn view_type(mut self, key: &str) -> Self {
        self.view_types.push(key.to_string());
        self
    }

    /// Open the list in this previously enabled application layout.
    #[must_use]
    pub fn default_view_type(mut self, key: &str) -> Self {
        self.default_view_type = Some(key.to_string());
        self
    }

    /// Override the station's row control layout for this resource.
    #[must_use]
    pub fn row_controls(mut self, controls: RowControls) -> Self {
        self.row_controls = Some(controls);
        self
    }

    /// Offer a registered action on each eligible row. The button runs on
    /// that row alone and uses the action's usual input and permission rules.
    /// The action must be available on the index and take a record.
    #[must_use]
    pub fn row_action(mut self, key: &str) -> Self {
        self.row_actions.push(key.to_string());
        self
    }

    /// Below 640px, show each record as a card with these list fields, in order.
    /// Give at least one distinct key of a field shown on the index.
    #[must_use]
    pub fn mobile_card(mut self, fields: &[&str]) -> Self {
        self.mobile_card = Some(fields.iter().map(|key| (*key).to_string()).collect());
        self
    }

    /// Use the fields left after applying this user's permissions.
    pub(crate) fn mobile_card_fields(&self) -> Option<Vec<&str>> {
        self.mobile_card.as_ref().map(|keys| {
            keys.iter()
                .filter(|key| {
                    self.fields
                        .iter()
                        .any(|f| &f.key == *key && f.on_index && f.kind != Kind::Heading)
                })
                .map(String::as_str)
                .collect()
        })
    }

    pub(crate) fn check_list_layout(&self) -> Result<(), String> {
        for (at, key) in self.row_actions.iter().enumerate() {
            let Some(action) = self.actions.iter().find(|action| &action.key == key) else {
                return Err(format!("`row_action` names an unregistered action `{key}`"));
            };
            if action.standalone
                || action.follow_up
                || !matches!(action.view, None | Some(crate::View::Index))
            {
                return Err(format!(
                    "`row_action` needs a record action on the index: `{key}`"
                ));
            }
            if self.row_actions[..at].contains(key) {
                return Err(format!("`row_action` lists action `{key}` twice"));
            }
        }
        if let Some(field) = self
            .fields
            .iter()
            .find(|f| f.visible_from.is_some() && !f.on_index)
            .or_else(|| {
                self.actions
                    .iter()
                    .flat_map(|a| &a.fields)
                    .find(|f| f.visible_from.is_some())
            })
        {
            return Err(format!(
                "field `{}` needs to be a list column to use `visible_from`",
                field.key
            ));
        }
        let Some(keys) = &self.mobile_card else {
            return Ok(());
        };
        if keys.is_empty() {
            return Err("`mobile_card` needs at least one list field".to_string());
        }
        for (at, key) in keys.iter().enumerate() {
            if !self
                .fields
                .iter()
                .any(|f| &f.key == key && f.on_index && f.kind != Kind::Heading)
            {
                return Err(format!("`mobile_card` field `{key}` is not a list column"));
            }
            if keys[..at].contains(key) {
                return Err(format!("`mobile_card` lists field `{key}` twice"));
            }
        }
        Ok(())
    }
}
