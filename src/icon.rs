//! Icons that the panel ships with.

const PREFIX: &str = "heroicon:";
const HEROICONS: &str = include_str!("../frontend/public/static/icons/heroicons.svg");

/// A built-in SVG for a builder's `.icon()` option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon(String);

impl Icon {
    /// A Heroicons 24px Outline icon, such as `"cube"`. The station checks
    /// the name when it mounts.
    #[must_use]
    pub fn heroicon(name: &str) -> Self {
        Self(format!("{PREFIX}{name}"))
    }
}

impl From<Icon> for String {
    fn from(icon: Icon) -> Self {
        icon.0
    }
}

pub(crate) fn is_blank_or_control(icon: &str) -> bool {
    icon.trim().is_empty() || icon.chars().any(char::is_control)
}

/// Bare icon names, emoji, and app-served paths keep their existing behavior.
pub(crate) fn unknown(icon: &str) -> Option<&str> {
    let name = icon.strip_prefix(PREFIX)?;
    let known = !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && HEROICONS.contains(&format!("<symbol id=\"{name}\""));
    (!known).then_some(name)
}
