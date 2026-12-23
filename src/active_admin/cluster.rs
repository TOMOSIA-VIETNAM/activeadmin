use std::collections::HashSet;

use super::ActiveAdmin;
use crate::kernel::error::{Error, Result};
use crate::Resource;

pub(crate) struct Cluster {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) resources: Vec<String>,
}

impl ActiveAdmin {
    /// Register resources under one sidebar entry and a shared navigation bar.
    ///
    /// The label becomes the URL prefix after `/_clusters/`. For example,
    /// `Settings` and a resource named `taxes` use `/_clusters/settings/taxes`.
    /// Translate the label in the app's `menu` catalog to keep the URL stable.
    #[must_use]
    pub fn cluster(mut self, label: &str, resources: impl IntoIterator<Item = Resource>) -> Self {
        let key = label
            .split(|character: char| !character.is_alphanumeric())
            .filter(|part| !part.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
            .join("-");
        let mut members = Vec::new();
        for resource in resources {
            members.push(resource.name.clone());
            self.resources.push(resource);
        }
        self.clusters.push(Cluster {
            key,
            label: label.trim().into(),
            resources: members,
        });
        self
    }

    pub(super) fn check_clusters(&self) -> Result<()> {
        let mut keys = HashSet::new();
        let mut members = HashSet::new();
        for cluster in &self.clusters {
            let fail =
                |reason| Error::Message(format!("admin cluster {:?}: {reason}", cluster.label));
            if cluster.key.is_empty() || !keys.insert(&cluster.key) {
                return Err(fail("expected a unique URL prefix from the label"));
            }
            if cluster.resources.is_empty() {
                return Err(fail("expected at least one resource"));
            }
            for resource in &cluster.resources {
                if !members.insert(resource) {
                    return Err(Error::Message(format!(
                        "admin cluster {:?}: resource `{resource}` is already in a cluster",
                        cluster.label
                    )));
                }
            }
        }
        Ok(())
    }
}
