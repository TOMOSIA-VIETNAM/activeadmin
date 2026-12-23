//! How much of a row a field takes on a record's page and in its form.

use serde::Serialize;

use crate::resource::Field;

/// How wide a field is, as a share of the row it's in. Fields that fit side
/// by side in a row share it, as far as they add up to a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Width {
    /// The whole row, as a field is by default.
    Full,
    /// Two thirds of it.
    TwoThirds,
    /// Half of it.
    Half,
    /// A third of it.
    Third,
}

impl Width {
    /// How many of a row's six columns it takes.
    pub(crate) fn sixths(self) -> u8 {
        match self {
            Self::Full => 6,
            Self::TwoThirds => 4,
            Self::Half => 3,
            Self::Third => 2,
        }
    }
}

impl Field {
    /// How much of its row this field takes. A field narrower than a whole
    /// row has its label above it, as [`stacked`](Field::stacked) does, since
    /// there's no room beside it. On a narrow screen every field takes a whole
    /// row.
    ///
    /// ```ignore
    /// Field::text("first_name").width(Width::Half)
    /// Field::text("last_name").width(Width::Half)
    /// ```
    #[must_use]
    pub fn width(mut self, width: Width) -> Self {
        self.look.width = Some(width);
        self
    }

    /// Put the label above the field, instead of beside it.
    #[must_use]
    pub fn stacked(mut self) -> Self {
        self.look.stacked = Some(true);
        self
    }

    /// Keep the label beside the field, in a panel that puts labels above with
    /// [`ActiveAdmin::stacked_fields`](crate::ActiveAdmin::stacked_fields). The field
    /// needs a whole row, outside the sidebar.
    #[must_use]
    pub fn label_beside(mut self) -> Self {
        self.look.stacked = Some(false);
        self
    }
}
