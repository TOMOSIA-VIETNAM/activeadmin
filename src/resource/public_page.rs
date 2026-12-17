//! Resource descriptions and links to the host application's public pages.

use std::sync::Arc;

use serde_json::Value;

use super::Resource;

type BuildUrl = dyn Fn(&Value) -> Option<String> + Send + Sync;

#[derive(Clone)]
pub(crate) enum PublicPage {
    Fixed(String),
    FromRecord(Arc<BuildUrl>),
}

impl Resource {
    /// Text below the resource or record title. Translate it under
    /// `resources.<name>.description`.
    #[must_use]
    pub fn description(mut self, text: &str) -> Self {
        self.description = Some(text.to_string());
        self
    }

    /// Link from each record's Show page to the same public page.
    #[must_use]
    pub fn public_path(mut self, path: &str) -> Self {
        self.public_page = Some(PublicPage::Fixed(path.to_string()));
        self
    }

    /// Link from Show using the record's visible fields. Return `None` for
    /// records without a public page.
    #[must_use]
    pub fn public_url<R>(mut self, build: impl Fn(&Value) -> R + Send + Sync + 'static) -> Self
    where
        R: Into<Option<String>>,
    {
        self.public_page = Some(PublicPage::FromRecord(Arc::new(move |record| {
            build(record).into()
        })));
        self
    }

    pub(crate) fn check_public_page(&self) -> Result<(), String> {
        if self
            .description
            .as_deref()
            .is_some_and(|text| text.trim().is_empty())
        {
            return Err("`description` must contain text".into());
        }
        if let Some(PublicPage::Fixed(path)) = &self.public_page {
            if !public_address(path) {
                return Err("`public_path` must be a site path or an HTTP(S) URL".into());
            }
        }
        Ok(())
    }

    pub(crate) fn public_destination(&self, row: &Value) -> Option<String> {
        match self.public_page.as_ref()? {
            PublicPage::Fixed(path) => Some(path.clone()),
            PublicPage::FromRecord(build) => {
                let hidden = row["_hidden"].as_array();
                let visible = row.as_object()?.iter().filter(|(key, _)| {
                    !key.starts_with('_')
                        && !hidden.is_some_and(|fields| fields.iter().any(|field| field == *key))
                });
                let record = Value::Object(
                    visible
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect(),
                );
                build(&record).filter(|url| public_address(url))
            }
        }
    }
}

pub(crate) fn public_address(address: &str) -> bool {
    if address.contains('\\')
        || address
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return false;
    }
    if address.starts_with('/') {
        return !address.starts_with("//");
    }
    (address.starts_with("https://") || address.starts_with("http://"))
        && url::Url::parse(address).is_ok_and(|url| {
            url.host().is_some() && url.username().is_empty() && url.password().is_none()
        })
}
