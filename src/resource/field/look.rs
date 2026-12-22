//! How an input looks and a value reads, as sent to the interface. Most of it
//! changes nothing about what's accepted; `language` and `fixed_keys` do, and
//! are checked where the value is.

use serde::Serialize;

use super::bar::Bar;
use super::key_value::Pairs;
use super::layout::Width;
use super::repeater::Items;
use super::slider::Slider;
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
    pub(super) protocol: Option<Protocol>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rows: Option<u16>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    revealable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    relative: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<Language>,
    /// Set by [`Field::key_value`] and its neighbours.
    #[serde(flatten)]
    pub(crate) pairs: Pairs,
    /// Set by [`Field::repeater`] and its neighbours.
    #[serde(flatten)]
    pub(crate) list: Items,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) width: Option<Width>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stacked: Option<bool>,
    /// Set by [`Field::progress`] and its neighbours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bar: Option<Bar>,
    /// Set by [`Field::slider`] and [`Field::slider_range`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slider: Option<Slider>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image_size: Option<super::external_image::ImageSize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) avatar: Option<super::avatar::Avatar>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) country: Option<super::country::Country>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) checkbox_list: Option<super::checkbox_group::CheckboxList>,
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

    /// Say how long ago a [`datetime`](Field::datetime) was ("3 days ago")
    /// instead of when, in the language of the panel. The exact time is in the
    /// tooltip, and an export keeps it.
    ///
    /// ```ignore
    /// Field::datetime("created_at").relative()
    /// ```
    #[must_use]
    pub fn relative(mut self) -> Self {
        self.look.relative = true;
        self
    }

    /// Why a setting is on a field that doesn't take it, if one is.
    pub(crate) fn bad_look(&self) -> Option<&'static str> {
        let look = &self.look;
        if look.toggle && self.kind != Kind::Boolean {
            Some("only a `boolean` can be a `toggle`")
        } else if let Some(why) = self.bad_bar().or_else(|| self.bad_slider()) {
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
        } else if look.relative && self.kind != Kind::Datetime {
            Some("only a `datetime` can be `relative`")
        } else if look.language.is_some() && self.kind != Kind::Code {
            Some("only `code` has a `language`")
        } else if let Some(why) = self.bad_pairs() {
            Some(why)
        } else {
            None
        }
    }
}
