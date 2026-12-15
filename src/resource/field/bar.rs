//! A number shown as a bar that fills up, such as how far along something is.
//!
//! It is a [`number`](Field::number) in every other way (stored, typed,
//! filtered, exported), so nothing outside the look has to know about it.

use serde::Serialize;

use super::tone::Tone;
use crate::resource::{Field, Kind};

/// A mark along the bar, such as "Seed" at 20,000.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Step {
    pub(crate) at: f64,
    pub(crate) label: String,
}

/// How the bar is drawn, sent to the interface with the field.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Bar {
    /// Where the bar is full.
    pub(crate) full: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) steps: Vec<Step>,
    /// Text after the figure, such as `%`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) suffix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tone: Option<Tone>,
    /// What the field's [`step`](Field::step) is, so a slider moves by it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) step: Option<f64>,
}

impl Bar {
    /// Why this bar can't be drawn, if so.
    fn bad(&self) -> Option<&'static str> {
        if !(self.full > 0.0 && self.full.is_finite()) {
            return Some("`full_at` must be above 0");
        }
        if self.steps.iter().any(|s| s.label.trim().is_empty()) {
            return Some("a step of `steps` needs a label");
        }
        if self
            .steps
            .iter()
            .any(|s| !(s.at > 0.0 && s.at <= self.full))
        {
            return Some("a step of `steps` must be above 0 and no further than `full_at`");
        }
        if self.steps.windows(2).any(|pair| pair[0].at == pair[1].at) {
            return Some("two of the `steps` are at the same number");
        }
        if self.suffix.as_deref().is_some_and(str::is_empty) {
            return Some("a `suffix` can't be empty");
        }
        None
    }
}

impl Field {
    /// A number shown as a bar that fills up to 100, such as how far along
    /// something is. It is a [`number`](Field::number) from 0 to 100 in every
    /// other way: stored, filtered and typed as one. The form adds a slider.
    ///
    /// ```ignore
    /// Field::progress("completion").suffix("%")
    /// Field::progress("raised").full_at(50_000)
    /// ```
    pub fn progress(key: &str) -> Self {
        Self::number(key).min(0).full_at(100)
    }

    /// Show a [`number`](Field::number) as a bar that is full at this, which
    /// is also the most it can be. [`progress`](Field::progress) is this at
    /// 100, from 0.
    #[must_use]
    pub fn full_at(mut self, full: impl Into<f64>) -> Self {
        let full = full.into();
        self.bar().full = full;
        self.max(full)
    }

    /// Marks along the bar, each a number and a label. The bar is full at the
    /// last one unless [`full_at`](Field::full_at) says otherwise. Translate
    /// the labels with `resources.{resource}.steps.{field}.{number}`.
    ///
    /// ```ignore
    /// Field::number("raised").steps(&[(5000, "Start"), (20000, "Seed"), (50000, "Goal")])
    /// ```
    #[must_use]
    pub fn steps<N: Into<f64> + Copy>(mut self, steps: &[(N, &str)]) -> Self {
        let mut steps: Vec<Step> = steps
            .iter()
            .map(|(at, label)| Step {
                at: (*at).into(),
                label: (*label).to_string(),
            })
            .collect();
        steps.sort_by(|a, b| a.at.total_cmp(&b.at));
        let top = steps.last().map(|s| s.at);
        let open = self.bar().full == 0.0;
        self.bar().steps = steps;
        match top {
            Some(top) if open => self.full_at(top),
            _ => self,
        }
    }

    /// Text after the figure, such as `"%"`. Translate it with
    /// `resources.{resource}.suffixes.{field}`.
    #[must_use]
    pub fn suffix(mut self, text: &str) -> Self {
        self.bar().suffix = Some(text.to_string());
        self
    }

    /// Draw the bar in the color of `tone`, instead of the panel's own.
    #[must_use]
    pub fn bar_color(mut self, tone: Tone) -> Self {
        self.bar().tone = Some(tone);
        self
    }

    fn bar(&mut self) -> &mut Bar {
        let step = self.constraints.step();
        self.look.bar.get_or_insert_with(|| Bar {
            step,
            ..Bar::default()
        })
    }

    /// Why the bar can't work on this field, if it can't.
    pub(crate) fn bad_bar(&self) -> Option<&'static str> {
        let bar = self.look.bar.as_ref()?;
        if self.kind != Kind::Number {
            return Some("only a `number` or `progress` can be a bar");
        }
        bar.bad()
    }
}
