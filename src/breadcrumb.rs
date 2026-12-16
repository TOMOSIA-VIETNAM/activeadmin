//! App-defined links in the panel's breadcrumb trails.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::i18n::Messages;

/// A named breadcrumb link. The key can be translated in `breadcrumb_labels`.
#[derive(Clone)]
pub struct Breadcrumb {
    key: String,
    label: String,
    href: String,
}

impl Breadcrumb {
    /// Link to a path on this site, beginning with `/`.
    pub fn new(key: &str, label: &str, href: &str) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            href: href.to_string(),
        }
    }
}

pub(crate) fn check(crumbs: &[Breadcrumb]) -> Result<(), String> {
    let mut keys = HashSet::new();
    for crumb in crumbs {
        if crumb.key.is_empty()
            || !crumb
                .key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            || !keys.insert(&crumb.key)
        {
            return Err(format!(
                "breadcrumb `{}` needs a unique key of letters, digits, `-` and `_`",
                crumb.key
            ));
        }
        if crumb.label.trim().is_empty() {
            return Err(format!("breadcrumb `{}` needs a label", crumb.key));
        }
        if !crumb.href.starts_with('/')
            || crumb.href.starts_with("//")
            || crumb
                .href
                .chars()
                .any(|c| c == '\\' || c.is_control() || c.is_whitespace())
        {
            return Err(format!(
                "breadcrumb `{}` needs a path on this site",
                crumb.key
            ));
        }
    }
    Ok(())
}

pub(crate) fn json(crumbs: &[Breadcrumb], messages: &Messages) -> Vec<Value> {
    crumbs
        .iter()
        .map(|crumb| {
            json!({
                "label": messages.breadcrumb_label(&crumb.key, &crumb.label),
                "href": crumb.href,
            })
        })
        .collect()
}
