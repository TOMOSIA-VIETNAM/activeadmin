//! Cropping pictures before they're uploaded, holding them to a shape, and the
//! point of a picture to keep in view.

use std::{io::Cursor, path::Path};

use image::{metadata::Orientation, ImageDecoder, ImageReader};
use serde_json::Value;

use crate::{Context, Field, Kind, Resource};

/// Longest side a ratio may be written with.
const LARGEST: u32 = 10_000;

impl Field {
    /// Let people crop a picture in the browser before it's uploaded. For
    /// [`file`](Field::file) and [`files`](Field::files).
    ///
    /// ```ignore
    /// Field::file("photo").image_editor()
    /// ```
    #[must_use]
    pub fn image_editor(mut self) -> Self {
        self.image_editor = true;
        self
    }

    /// Take only pictures of this shape, written `width:height`. The server
    /// checks it, and the browser offers to crop to it, as with
    /// [`image_editor`](Field::image_editor).
    ///
    /// ```ignore
    /// Field::file("photo").aspect_ratio("16:9")
    /// ```
    #[must_use]
    pub fn aspect_ratio(mut self, ratio: &str) -> Self {
        self.image_editor = true;
        self.aspect_ratio = Some(ratio.to_string());
        self
    }

    /// Let people mark the part of the picture to keep in view when it's cut
    /// to another shape. It's kept in `column`, a nullable text column, as
    /// CSS `object-position` takes it: `50% 30%`.
    ///
    /// ```ignore
    /// Field::file("photo").focal_point("photo_focus")
    /// ```
    #[must_use]
    pub fn focal_point(mut self, column: &str) -> Self {
        self.focal_point = Some(column.to_string());
        self
    }

    /// The field that writes the focal point's column. Whoever may see or
    /// change the picture may see or change the point.
    pub(crate) fn focal_companion(&self) -> Option<Field> {
        let column = self.focal_point.as_deref()?;
        let mut point = Field::text(column);
        point.focal_of = Some(self.key.clone());
        point.optional = true;
        point.on_index = false;
        // As the picture is, so history, versions and webhooks carry it.
        point.on_show = self.on_show;
        point.on_form = self.on_form;
        point.readonly = self.readonly;
        point.section = self.section;
        point.card = self.card;
        point.see.clone_from(&self.see);
        point.edit.clone_from(&self.edit);
        point.show_when.clone_from(&self.show_when);
        point.lock_when.clone_from(&self.lock_when);
        point.lock_on_edit = self.lock_on_edit;
        Some(point)
    }

    /// What's wrong with how the picture settings are declared, if anything.
    pub(crate) fn bad_picture(&self) -> Option<&'static str> {
        if !self.holds_files() && (self.image_editor || self.focal_point.is_some()) {
            return Some("`image_editor`, `aspect_ratio` and `focal_point` need a file field");
        }
        if self
            .aspect_ratio
            .as_deref()
            .is_some_and(|text| ratio(text).is_none())
        {
            return Some(
                "`aspect_ratio` needs two whole numbers from 1 to 10000, such as \"16:9\"",
            );
        }
        if self.focal_point.is_some() && self.kind != Kind::File {
            return Some("`focal_point` needs a `Field::file`, which holds one picture");
        }
        None
    }

    /// Whether `content` is a picture of the shape `aspect_ratio` asks for.
    /// Anything goes without one. Only the picture's header is read.
    pub(crate) fn fits_ratio(&self, content: &[u8]) -> bool {
        let Some((across, down)) = self.aspect_ratio.as_deref().and_then(ratio) else {
            return true;
        };
        dimensions(content).is_some_and(|(width, height)| {
            // Within a pixel, as a side rounded to whole pixels is.
            (u64::from(width) * down).abs_diff(u64::from(height) * across) <= across.max(down)
        })
    }

    /// Whether the file kept at `path` is of the shape asked for.
    pub(crate) async fn stored_fits_ratio(&self, ctx: &Context, path: &str) -> bool {
        let content: Option<Vec<u8>> = ctx.storage.download(Path::new(path)).await.ok();
        content.is_some_and(|content| self.fits_ratio(&content))
    }

    /// A focal point as sent, written the way it's kept.
    pub(crate) fn coerce_focal_point(value: Option<&Value>) -> Result<Value, &'static str> {
        const WRONG: &str = "errors.focal_point";
        let text = match value {
            None | Some(Value::Null) => return Ok(Value::Null),
            Some(Value::String(text)) if text.trim().is_empty() => return Ok(Value::Null),
            Some(Value::String(text)) => text,
            Some(_) => return Err(WRONG),
        };
        let parts: Vec<f64> = text
            .split([' ', ','])
            .filter(|part| !part.is_empty())
            .map(|part| part.strip_suffix('%').unwrap_or(part).parse())
            .collect::<Result<_, _>>()
            .map_err(|_| WRONG)?;
        match parts[..] {
            [x, y] if [x, y].iter().all(|n| (0.0..=100.0).contains(n)) => {
                // One decimal is closer than anyone can point.
                let short = |n: f64| (n * 10.0).round().abs() / 10.0;
                Ok(format!("{}% {}%", short(x), short(y)).into())
            }
            _ => Err(WRONG),
        }
    }
}

impl Resource {
    /// Picture settings sit on file fields, and each focal point has a column
    /// of its own.
    pub(crate) fn check_images(&self) -> Result<(), String> {
        let asked: Vec<&Field> = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .chain(self.item_fields())
            .collect();
        if let Some(field) = asked.iter().find(|field| field.focal_point.is_some()) {
            return Err(format!(
                "action field `{}` has no record to keep a `focal_point` on",
                field.key
            ));
        }
        for field in self.fields.iter().chain(asked) {
            if let Some(wrong) = field.bad_picture() {
                return Err(format!("field `{}`: {wrong}", field.key));
            }
            let Some(column) = &field.focal_point else {
                continue;
            };
            let used = self.fields.iter().filter(|f| f.column_name() == column);
            if !self.repo.is_text(column)
                || self.repo.nullable(column) != Some(true)
                || used.count() != 1
            {
                return Err(format!(
                    "field `{}`: `focal_point` needs a nullable text column of its own, \
                     not declared as a field, got `{column}`",
                    field.key
                ));
            }
        }
        Ok(())
    }
}

/// `16:9` as its two sides.
fn ratio(text: &str) -> Option<(u64, u64)> {
    let side = |part: &str| {
        part.parse::<u32>()
            .ok()
            .filter(|n| (1..=LARGEST).contains(n) && part.bytes().all(|b| b.is_ascii_digit()))
            .map(u64::from)
    };
    let (across, down) = text.split_once(':')?;
    Some((side(across)?, side(down)?))
}

/// The width and height of a picture as it's shown, from its header.
fn dimensions(content: &[u8]) -> Option<(u32, u32)> {
    let reader = ImageReader::new(Cursor::new(content))
        .with_guessed_format()
        .ok()?;
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    // Phones store a photo sideways and say how to turn it.
    Some(match decoder.orientation() {
        Ok(
            Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH,
        ) => (height, width),
        _ => (width, height),
    })
}

#[cfg(test)]
mod tests {
    use image::{DynamicImage, ImageFormat};
    use serde_json::json;

    use super::*;

    fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, height)
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn a_ratio_allows_a_pixel_of_rounding() {
        let field = Field::file("photo").aspect_ratio("16:9");
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            assert!(field.fits_ratio(&picture(160, 90, format)));
        }
        assert!(field.fits_ratio(&picture(100, 56, ImageFormat::Gif)));
        assert!(field.fits_ratio(&picture(100, 57, ImageFormat::Png)));
        assert!(!field.fits_ratio(&picture(100, 58, ImageFormat::Png)));
        assert!(!field.fits_ratio(&picture(90, 160, ImageFormat::Png)));
        assert!(!field.fits_ratio(b"<svg viewBox='0 0 16 9'/>"));
        assert!(Field::file("photo").image_editor().fits_ratio(b"anything"));
    }

    #[test]
    fn a_turned_photo_is_measured_as_it_is_shown() {
        let jpeg = picture(90, 160, ImageFormat::Jpeg);
        // An Exif block saying to turn it a quarter.
        let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut turned = jpeg[..2].to_vec();
        turned.extend([0xff, 0xe1, 0, u8::try_from(exif.len() + 2).unwrap()]);
        turned.extend(exif);
        turned.extend(&jpeg[2..]);
        assert_eq!(dimensions(&turned), Some((160, 90)));
    }

    #[test]
    fn only_two_whole_numbers_are_a_ratio() {
        assert_eq!(ratio("16:9"), Some((16, 9)));
        for wrong in [
            "", "16", "16/9", "0:1", "1:0", "-1:1", "+1:1", "1.5:1", "1:20000",
        ] {
            assert_eq!(ratio(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_focal_point_is_two_percentages() {
        let read = |value| Field::coerce_focal_point(Some(&value));
        assert_eq!(read(json!("50% 30%")), Ok(json!("50% 30%")));
        assert_eq!(read(json!("0, 100")), Ok(json!("0% 100%")));
        assert_eq!(read(json!("33.333% -0%")), Ok(json!("33.3% 0%")));
        assert_eq!(read(json!("")), Ok(Value::Null));
        for wrong in [
            json!("101 0"),
            json!("-1 0"),
            json!("50"),
            json!("1 2 3"),
            json!("left top"),
            json!("NaN 0"),
            json!(50),
        ] {
            assert!(read(wrong.clone()).is_err(), "{wrong}");
        }
    }
}
