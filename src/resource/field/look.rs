//! How an input looks and a value reads, as sent to the interface. Most of it
//! changes nothing about what's accepted; `language` and `fixed_keys` do, and
//! are checked where the value is.

use std::collections::BTreeMap;

use serde::Serialize;

use super::bar::Bar;
use super::layout::Width;
use crate::resource::{Field, Kind, Language};

/// What a value links to, for [`Field::protocol`].
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Mailto,
    Tel,
}

/// The settings, sent to the interface with the field.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Look {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    toggle: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    protocol: Option<Protocol>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rows: Option<u16>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    revealable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<Language>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) fixed_keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) value_label: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) row_hints: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) add_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) remove_label: Option<String>,
    /// Which of its fields heads an item of a [`Field::repeater`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item_title: Option<String>,
    /// The fields of each item, for [`Field::repeater`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) items: Vec<Field>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) width: Option<Width>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) stacked: bool,
    /// Set by [`Field::progress`] and its neighbours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bar: Option<Bar>,
}

impl Field {
    /// Show a [`boolean`](Field::boolean) as a switch.
    #[must_use]
    pub fn toggle(mut self) -> Self {
        self.look.toggle = true;
        self
    }

    /// Show a [`text`](Field::text) value as a link, such as a phone number to
    /// call.
    ///
    /// ```ignore
    /// Field::text("phone").protocol(Protocol::Tel)
    /// ```
    #[must_use]
    pub fn protocol(mut self, protocol: Protocol) -> Self {
        self.look.protocol = Some(protocol);
        self
    }

    /// How many lines tall a [`textarea`](Field::textarea) or [`code`](Field::code)
    /// editor is. 5 unless set.
    #[must_use]
    pub fn rows(mut self, rows: u16) -> Self {
        self.look.rows = Some(rows);
        self
    }

    /// Give a [`password`](Field::password) a button to show what's typed.
    #[must_use]
    pub fn revealable(mut self) -> Self {
        self.look.revealable = true;
        self
    }

    /// Why a setting is on a field that doesn't take it, if one is.
    pub(crate) fn bad_look(&self) -> Option<&'static str> {
        let look = &self.look;
        if look.toggle && self.kind != Kind::Boolean {
            Some("only a `boolean` can be a `toggle`")
        } else if look.item_title.is_some() && self.kind != Kind::Repeater {
            Some("only a `repeater` has an `item_title`")
        } else if let Some(why) = self.bad_bar() {
            Some(why)
        } else if look.protocol.is_some() && self.kind != Kind::Text {
            Some("only `text` takes a `protocol`")
        } else if look.rows.is_some()
            && !matches!(self.kind, Kind::Textarea | Kind::Code | Kind::Markdown)
        {
            Some("only a `textarea`, `code` or `markdown` has `rows`")
        } else if look.rows == Some(0) {
            Some("`rows` must be at least 1")
        } else if look.revealable && self.kind != Kind::Password {
            Some("only a `password` can be `revealable`")
        } else if look.language.is_some() && self.kind != Kind::Code {
            Some("only `code` has a `language`")
        } else if (!look.fixed_keys.is_empty()
            || look.key_label.is_some()
            || look.value_label.is_some()
            || look.add_label.is_some()
            || look.remove_label.is_some())
            && self.kind != Kind::KeyValue
        {
            Some("only `key_value` has `fixed_keys` and its labels")
        } else if !look.row_hints.is_empty() && self.kind != Kind::KeyValue {
            Some("only `key_value` has `row_hint`s")
        } else if look
            .row_hints
            .keys()
            .any(|key| !look.fixed_keys.contains(key))
        {
            Some("a `row_hint` is for one of the `fixed_keys`")
        } else if look.fixed_keys.iter().any(|key| key.trim().is_empty()) {
            Some("a fixed key can't be blank")
        } else if look
            .fixed_keys
            .iter()
            .enumerate()
            .any(|(at, key)| look.fixed_keys[..at].contains(key))
        {
            Some("a fixed key is listed twice")
        } else {
            None
        }
    }
}
