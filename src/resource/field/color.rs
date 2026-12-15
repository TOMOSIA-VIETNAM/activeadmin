//! A color, kept as text such as `#3b82f6`.

use serde_json::Value;

use super::Field;
use crate::resource::Kind;

impl Field {
    /// A color picked from a box or typed as hex (`#3b82f6`, or `#38f` for
    /// `#3388ff`), kept as `#rrggbb` in lower case in a text column. The list
    /// and the page show a swatch beside it.
    ///
    /// Named `color_picker` because [`color`](Field::color) already colors a
    /// choice of a `select`.
    ///
    /// ```ignore
    /// Field::color_picker("brand_color")
    /// ```
    pub fn color_picker(key: &str) -> Self {
        Self::new(key, Kind::Color)
    }
}

/// `text` as `#rrggbb`, if it is a hex color, with or without the `#`.
pub(crate) fn hex_of(text: &str) -> Option<String> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        6 => Some(format!("#{}", digits.to_ascii_lowercase())),
        3 => {
            let long: String = digits.chars().flat_map(|c| [c, c]).collect();
            Some(format!("#{}", long.to_ascii_lowercase()))
        }
        _ => None,
    }
}

impl Field {
    /// A submitted color, as stored.
    pub(crate) fn as_color(value: &Value) -> Option<Value> {
        value.as_str().and_then(hex_of).map(Value::from)
    }
}

#[cfg(test)]
mod tests {
    use super::hex_of;

    #[test]
    fn writes_every_color_the_same_way() {
        assert_eq!(hex_of("#3B82F6").as_deref(), Some("#3b82f6"));
        assert_eq!(hex_of("3b82f6").as_deref(), Some("#3b82f6"));
        assert_eq!(hex_of(" #38f ").as_deref(), Some("#3388ff"));
    }

    #[test]
    fn refuses_what_is_not_a_color() {
        for text in [
            "", "#", "#12", "#1234", "#12345", "#1234567", "#ggg", "red", "#12 456",
        ] {
            assert_eq!(hex_of(text), None, "{text}");
        }
    }
}
