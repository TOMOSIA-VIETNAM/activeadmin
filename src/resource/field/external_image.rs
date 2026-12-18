use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::{Field, Kind};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImageSize {
    width: u16,
    height: u16,
    radius: u16,
}

impl Field {
    /// Show an image from an absolute HTTP or HTTPS URL stored as text.
    pub fn external_image(key: &str) -> Self {
        Self::new(key, Kind::ExternalImage)
    }

    /// Size and corner radius in pixels for an external image.
    #[must_use]
    pub fn image_size(mut self, width: u16, height: u16, radius: u16) -> Self {
        self.look.image_size = Some(ImageSize {
            width,
            height,
            radius,
        });
        self
    }

    pub(crate) fn image_url(value: &Value) -> Option<Value> {
        Self::absolute_image_url(value.as_str()?).map(Value::from)
    }

    pub(crate) fn absolute_image_url(text: &str) -> Option<&str> {
        let text = text.trim();
        let (scheme, _) = text.split_once("://")?;
        if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
            || text.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return None;
        }
        let url = Url::parse(text).ok()?;
        (url.host().is_some() && url.username().is_empty() && url.password().is_none())
            .then_some(text)
    }

    pub(crate) fn bad_image(&self) -> Option<&'static str> {
        if let Some(size) = &self.look.image_size {
            if self.kind != Kind::ExternalImage || size.width == 0 || size.height == 0 {
                return Some("`image_size` requires an external image and positive dimensions");
            }
        }
        if self.kind == Kind::ExternalImage
            && self.default.as_ref().is_some_and(|value| {
                !value.is_null()
                    && !value.as_str().is_some_and(|text| text.trim().is_empty())
                    && Self::image_url(value).is_none()
            })
        {
            return Some("`external_image` needs an HTTP or HTTPS URL as its default");
        }
        None
    }
}
