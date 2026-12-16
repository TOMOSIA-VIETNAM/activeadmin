//! A number picked on a slider, or a range picked with two handles.

use serde::Serialize;
use serde_json::{Number, Value};

use super::Kind;
use crate::resource::Field;

/// How the slider is drawn, sent to the interface with the field.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Slider {
    pub(crate) min: f64,
    pub(crate) max: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) step: Option<f64>,
}

impl Field {
    /// A [`number`](Field::number) picked on a slider from `min` to `max`, with
    /// the figure beside it. It is a number in every other way: stored, typed,
    /// filtered and exported. Add [`step`](Field::step) to have it move by
    /// more than 1.
    ///
    /// ```ignore
    /// Field::slider("discount", 0, 100).step(5)
    /// ```
    ///
    /// The server holds a saved value to the same `min`, `max` and `step`.
    pub fn slider(key: &str, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        let (min, max) = (min.into(), max.into());
        let mut field = Self::number(key).min(min).max(max);
        field.look.slider = Some(Slider {
            min,
            max,
            step: None,
        });
        field
    }

    /// A range picked with two handles on a slider from `min` to `max`, saved
    /// as `[lowest, highest]` in a JSON column. Both ends are held to `min`,
    /// `max` and [`step`](Field::step), and the lowest can't pass the highest.
    ///
    /// ```ignore
    /// Field::slider_range("price", 0, 1000).step(10)
    /// ```
    ///
    /// It can't be sorted, filtered or searched. The list shows `20 – 80`.
    pub fn slider_range(key: &str, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        let (min, max) = (min.into(), max.into());
        let mut field = Self::new(key, Kind::Range).min(min).max(max);
        field.look.slider = Some(Slider {
            min,
            max,
            step: None,
        });
        field
    }

    /// Why the slider can't be drawn, if so.
    pub(crate) fn bad_slider(&self) -> Option<&'static str> {
        let Some(slider) = &self.look.slider else {
            return None;
        };
        if !(slider.min.is_finite() && slider.max.is_finite() && slider.min < slider.max) {
            return Some("a slider needs a `min` below its `max`");
        }
        if slider.step.is_some_and(|step| {
            !(step.is_finite() && step > 0.0 && step <= slider.max - slider.min)
        }) {
            return Some("a slider's `step` must be above 0 and no more than `max` less `min`");
        }
        if self.look.bar.is_some() {
            return Some("a slider can't also be a bar");
        }
        None
    }

    /// A submitted range as `[lowest, highest]`, or why it isn't one.
    pub(crate) fn coerce_range(
        &self,
        value: Option<&Value>,
        nullable: bool,
    ) -> Result<Value, &'static str> {
        let blank = matches!(value, None | Some(Value::Null))
            || value
                .and_then(Value::as_str)
                .is_some_and(|s| s.trim().is_empty());
        if blank {
            return if self.required || !nullable {
                Err("errors.required")
            } else {
                Ok(Value::Null)
            };
        }
        let number = |item: &Value| -> Option<Number> {
            match item {
                Value::Number(n) if n.as_f64().is_some_and(f64::is_finite) => Some(n.clone()),
                Value::String(s) => s
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .and_then(|n| {
                        // Whole numbers stay whole.
                        if n.fract() == 0.0 && n.abs() < 9e15 {
                            Some(Number::from(n as i64))
                        } else {
                            Number::from_f64(n)
                        }
                    }),
                _ => None,
            }
        };
        let Some([low, high]) = value
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .and_then(|a| {
                let [low, high] = a else {
                    return None;
                };
                Some([number(low)?, number(high)?])
            })
        else {
            return Err("errors.invalid");
        };
        if low.as_f64() > high.as_f64() {
            return Err("errors.invalid");
        }
        Ok(Value::Array(vec![low.into(), high.into()]))
    }
}
