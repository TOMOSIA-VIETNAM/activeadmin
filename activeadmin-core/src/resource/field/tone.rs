//! What color a choice is shown in.

use serde::Serialize;

use crate::resource::Field;

/// What a choice means, which decides the color of its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    /// Nothing in particular: gray.
    Neutral,
    /// Worth noticing: blue.
    Info,
    /// Done, or going well: green.
    Success,
    /// Wants attention: amber.
    Warning,
    /// Failed, or about to: red.
    Danger,
}

impl Field {
    /// Show this choice of a [`select`](Field::select) or
    /// [`radio`](Field::radio) in the color of `tone`, in lists and on a
    /// record's page. Once one choice has a color, those without are gray.
    ///
    /// ```ignore
    /// Field::select("status", &[("done", "Done"), ("failed", "Failed")])
    ///     .color("done", Tone::Success)
    ///     .color("failed", Tone::Danger)
    /// ```
    #[must_use]
    pub fn color(mut self, value: &str, tone: Tone) -> Self {
        self.tones.insert(value.to_string(), tone);
        self
    }
}
