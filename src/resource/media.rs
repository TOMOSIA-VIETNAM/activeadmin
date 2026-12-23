//! A library of reusable assets built on the panel's resource and file APIs.

use crate::{i18n::Messages, ActiveAdmin, Kind};

use super::Resource;

impl ActiveAdmin {
    /// Register an app-owned resource as a media library. Declare one visible,
    /// single-file field as its asset. Set the resource's read and write rules
    /// through `Resource::authorize` or panel roles.
    ///
    /// Pass an empty resource label or asset-field label to use the library's
    /// localized title or file label.
    #[must_use]
    pub fn media_library(mut self, mut resource: Resource, file: &str) -> Self {
        resource.media_file = Some(file.into());
        if resource.icon.is_none() {
            resource.icon = Some("heroicon:photo".into());
        }
        self.resources.push(resource);
        self
    }
}

impl Resource {
    pub(crate) fn check_media(&self, roles: bool, messages: &Messages) -> Result<(), String> {
        let Some(key) = &self.media_file else {
            return Ok(());
        };
        if self.singleton || self.repo.custom() {
            return Err(messages.t("media_library.invalid_resource", &[]));
        }
        if !roles && self.access.resource.is_none() {
            return Err(messages.t("media_library.missing_permission", &[]));
        }
        if !self.fields.iter().any(|field| {
            field.key == *key
                && field.kind == Kind::File
                && field.on_index
                && field.on_show
                && field.show_when.is_none()
        }) {
            return Err(messages.t("media_library.invalid_file", &[("field", key)]));
        }
        Ok(())
    }
}
