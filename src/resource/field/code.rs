//! Text in a programming or markup language, edited with colors and
//! indentation and kept as it was typed.

use serde::Serialize;

use crate::resource::{Field, Kind};

/// What a [`Field::code`] is written in: the interface colors it so, and the
/// server refuses text that isn't valid where it can tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// No colors, and anything goes.
    #[default]
    Plain,
    Json,
    Yaml,
    Html,
    Css,
    #[serde(rename = "javascript")]
    JavaScript,
    Sql,
    Markdown,
    Rust,
}

impl Language {
    /// Whether `text` is valid in this language, for those that can say.
    pub(crate) fn accepts(self, text: &str) -> bool {
        match self {
            Self::Json => serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok(),
            Self::Yaml => serde_yaml_ng::from_str::<serde::de::IgnoredAny>(text).is_ok(),
            _ => true,
        }
    }
}

impl Field {
    /// Code or configuration, typed into an editor with colors and indentation.
    /// Stored as text, hidden from the table. Set what it's written in with
    /// [`language`](Field::language).
    ///
    /// ```ignore
    /// Field::code("config").language(Language::Yaml)
    /// ```
    pub fn code(key: &str) -> Self {
        Self::new(key, Kind::Code).hide_on_index()
    }

    /// What a [`code`](Field::code) field is written in. A `Json` or `Yaml`
    /// value that doesn't parse is refused. [`Plain`](Language::Plain) unless
    /// set.
    #[must_use]
    pub fn language(mut self, language: Language) -> Self {
        self.look.language = Some(language);
        self
    }
}
