use serde_json::{json, Map, Value};

use crate::{Field, FileAction, Kind, Resource, View};

#[derive(Clone, Default)]
pub(super) struct RecordImages {
    avatar: Option<String>,
    cover: Option<String>,
    on_index: bool,
}

impl Resource {
    /// Draw the image from this field beside the record's heading.
    #[must_use]
    pub fn avatar(mut self, field: &str) -> Self {
        self.record_images.avatar = Some(field.to_owned());
        self
    }

    /// Draw the image from this field as a banner on the record's page.
    #[must_use]
    pub fn cover(mut self, field: &str) -> Self {
        self.record_images.cover = Some(field.to_owned());
        self
    }

    /// Show the configured record images in the list as well.
    #[must_use]
    pub fn record_images_on_index(mut self) -> Self {
        self.record_images.on_index = true;
        self
    }

    fn image_field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.key == key)
    }

    pub(crate) fn check_record_images(&self) -> Result<(), String> {
        let images = &self.record_images;
        if images.on_index
            && (self.singleton || (images.avatar.is_none() && images.cover.is_none()))
        {
            return Err("record_images_on_index requires a list and an avatar or cover".into());
        }
        for (name, key) in [("avatar", &images.avatar), ("cover", &images.cover)] {
            let Some(key) = key else { continue };
            if !self.image_field(key).is_some_and(|field| {
                matches!(field.kind, Kind::ExternalImage | Kind::Text | Kind::File)
                    && !field.virtual_input
                    && !field.as_html
                    && !field.only_on_preview()
                    && !self.expansion_only(field)
                    && (field.kind != Kind::File || field.column_name() == field.key)
            }) {
                return Err(format!(
                    "{name} needs an image URL or file field, got `{key}`"
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn add_record_images(&self, row: &mut Value, view: View) {
        let images = &self.record_images;
        if !(view == View::Show || (view == View::Index && images.on_index)) {
            return;
        }
        let mut shown = Map::new();
        for (name, key) in [("avatar", &images.avatar), ("cover", &images.cover)] {
            let Some(field) = key.as_deref().and_then(|key| self.image_field(key)) else {
                continue;
            };
            if row["_hidden"]
                .as_array()
                .is_some_and(|keys| keys.iter().any(|key| key == &field.key))
            {
                continue;
            }
            let value = &row[&field.key];
            let image = if field.kind == Kind::File {
                field
                    .files_in(value)
                    .into_iter()
                    .next()
                    .filter(|_| !field.denies(FileAction::Download))
                    .map(|path| {
                        let mut image = json!({ "field": field.key, "path": path });
                        let point = field.focal_point.as_deref().map(|column| &row[column]);
                        if let Some(point) = point.filter(|point| point.is_string()) {
                            image["position"] = point.clone();
                        }
                        image
                    })
            } else {
                Field::image_url(value)
            };
            if let Some(image) = image {
                shown.insert(name.into(), image);
            }
        }
        if !shown.is_empty() {
            row["_images"] = shown.into();
        }
    }
}
