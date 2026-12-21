//! Small, explicitly declared details beside a record's heading.

use std::{collections::HashSet, sync::Arc};

use serde_json::Value;

use super::Resource;

pub(crate) const TIMESTAMPS: [&str; 2] = ["created_at", "updated_at"];

/// Information alongside the title on a record's Show and Edit pages.
#[derive(Clone)]
pub enum Discreet {
    Id,
    /// The record's available `created_at` and `updated_at` timestamps.
    Timestamps,
    Link(DiscreetLink),
}

type Destination = dyn Fn(&Value) -> Option<String> + Send + Sync;

#[derive(Clone)]
enum Address {
    Fixed(String),
    Record(Arc<Destination>),
}

/// A compact link in a [`Discreet`] heading. The key identifies its translation
/// under `resources.<resource>.discreet.<key>`.
#[derive(Clone)]
pub struct DiscreetLink {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) icon: Option<String>,
    address: Address,
}

impl DiscreetLink {
    /// Link to a site path or an HTTP(S) URL.
    pub fn new(key: &str, label: &str, url: &str) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            icon: None,
            address: Address::Fixed(url.to_string()),
        }
    }

    /// Build a link from the record's visible fields. Return `None` to omit it.
    pub fn for_record(
        key: &str,
        label: &str,
        url: impl Fn(&Value) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            icon: None,
            address: Address::Record(Arc::new(url)),
        }
    }

    /// Use an icon name from the panel, such as `"box"`, or an emoji.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub(crate) fn url<'a>(&self, record: impl FnOnce() -> &'a Value) -> Option<String> {
        match &self.address {
            Address::Fixed(url) => Some(url.clone()),
            Address::Record(build) => build(record()).filter(|url| linkable(url)),
        }
    }
}

fn linkable(link: &str) -> bool {
    if link.contains('\\') || link.bytes().any(|byte| byte.is_ascii_control()) {
        return false;
    }
    let Ok(uri) = link.parse::<axum::http::Uri>() else {
        return false;
    };
    if let Some(authority) = uri.authority() {
        matches!(uri.scheme_str(), Some("http" | "https"))
            && !authority.host().is_empty()
            && !authority.as_str().contains('@')
    } else {
        link.starts_with('/') && !link.starts_with("//") && uri.scheme().is_none()
    }
}

impl Resource {
    /// Choose the information to show alongside a record's title.
    #[must_use]
    pub fn discreet(mut self, items: &[Discreet]) -> Self {
        self.discreet = items.to_vec();
        self
    }

    pub(crate) fn check_discreet(&self) -> Result<(), String> {
        let mut keys = HashSet::new();
        for item in &self.discreet {
            let key = match item {
                Discreet::Id => "id",
                Discreet::Timestamps => {
                    if !TIMESTAMPS
                        .iter()
                        .any(|key| self.repo.time_zoned(key).is_some())
                    {
                        return Err("discreet timestamps need a timestamp column named `created_at` or `updated_at`".into());
                    }
                    if let Some(key) = TIMESTAMPS.iter().find(|key| {
                        self.repo.nullable(key).is_some() && self.repo.time_zoned(key).is_none()
                    }) {
                        return Err(format!(
                            "discreet timestamp `{key}` is not a timestamp column"
                        ));
                    }
                    "timestamps"
                }
                Discreet::Link(link) => {
                    if link.key.is_empty()
                        || !link
                            .key
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
                    {
                        return Err(format!("invalid discreet link key `{}`", link.key));
                    }
                    if link.label.trim().is_empty()
                        || link
                            .icon
                            .as_deref()
                            .is_some_and(|icon| icon.trim().is_empty())
                    {
                        return Err(format!(
                            "discreet link `{}` needs a label and any icon must be nonblank",
                            link.key
                        ));
                    }
                    if let Address::Fixed(url) = &link.address {
                        if !linkable(url) {
                            return Err(format!(
                                "discreet link `{}` needs a site path or an HTTP(S) URL",
                                link.key
                            ));
                        }
                    }
                    &link.key
                }
            };
            if !keys.insert(key) {
                return Err(format!("discreet item `{key}` is declared twice"));
            }
        }
        Ok(())
    }
}
