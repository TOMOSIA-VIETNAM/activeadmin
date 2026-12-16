use serde::Serialize;

use crate::{Field, Kind};

use super::validation::is_email;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Avatar {
    size: u16,
    rounded: bool,
    fallback: Option<String>,
}

impl Default for Avatar {
    fn default() -> Self {
        Self {
            size: 32,
            rounded: true,
            fallback: None,
        }
    }
}

impl Field {
    /// Display an avatar from an HTTP or HTTPS image URL.
    pub fn avatar(key: &str) -> Self {
        let mut field = Self::external_image(key);
        field.look.avatar = Some(Avatar::default());
        field
    }

    /// Display a Gravatar looked up from this field's email address.
    pub fn gravatar(key: &str) -> Self {
        let mut field = Self::new(key, Kind::Gravatar);
        field.look.avatar = Some(Avatar::default());
        field
    }

    /// Set the avatar's size in pixels.
    #[must_use]
    pub fn avatar_size(mut self, size: u16) -> Self {
        self.look.avatar.get_or_insert_with(Avatar::default).size = size;
        self
    }

    /// Set whether the avatar is round.
    #[must_use]
    pub fn avatar_rounded(mut self, rounded: bool) -> Self {
        self.look.avatar.get_or_insert_with(Avatar::default).rounded = rounded;
        self
    }

    /// Show this image when the main avatar is missing or fails to load.
    #[must_use]
    pub fn avatar_fallback(mut self, url: &str) -> Self {
        self.look
            .avatar
            .get_or_insert_with(Avatar::default)
            .fallback = Some(url.trim().to_string());
        self
    }

    pub(crate) fn bad_avatar(&self) -> Option<&'static str> {
        let avatar = self.look.avatar.as_ref()?;
        if !matches!(self.kind, Kind::Gravatar | Kind::ExternalImage)
            || avatar.size == 0
            || self.look.image_size.is_some()
        {
            return Some("avatar settings need an avatar field and positive size");
        }
        if avatar
            .fallback
            .as_ref()
            .is_some_and(|url| Self::image_url(&url.as_str().into()).is_none())
        {
            return Some("`avatar_fallback` needs an HTTP or HTTPS image URL");
        }
        if self.kind == Kind::Gravatar
            && self.default.as_ref().is_some_and(|value| {
                !value.is_null()
                    && !value
                        .as_str()
                        .is_some_and(|text| text.trim().is_empty() || is_email(text.trim()))
            })
        {
            return Some("`gravatar` needs a valid email address as its default");
        }
        None
    }
}
