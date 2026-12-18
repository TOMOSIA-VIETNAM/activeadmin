//! The buttons and links beside a dashboard's heading.

use std::collections::HashSet;

use crate::{resource::public_address, Resource};

/// What a dashboard shows beside its heading, in the order added. Built in
/// [`Dashboard::controls`](crate::Dashboard::controls).
#[derive(Clone, Default)]
pub struct DashboardControls {
    pub(crate) items: Vec<Control>,
}

#[derive(Clone)]
pub(crate) enum Control {
    Refresh,
    Action { resource: String, key: String },
    Link { label: String, to: String },
}

impl DashboardControls {
    /// A button that loads every card again, past their caches.
    #[must_use]
    pub fn refresh(mut self) -> Self {
        self.items.push(Control::Refresh);
        self
    }

    /// A button that runs a [standalone](crate::CustomAction::standalone)
    /// action of a resource. Only those who may run it there get the button.
    #[must_use]
    pub fn action(mut self, resource: &str, key: &str) -> Self {
        self.items.push(Control::Action {
            resource: resource.to_string(),
            key: key.to_string(),
        });
        self
    }

    /// A link to a path on your site, or to an HTTP(S) address. Translate the
    /// label under `dashboards.<key>.links.<label>`.
    #[must_use]
    pub fn link(mut self, label: &str, to: &str) -> Self {
        self.items.push(Control::Link {
            label: label.to_string(),
            to: to.to_string(),
        });
        self
    }

    /// Whether something here has the cards load again: the refresh button, or
    /// an action that may have changed what they count.
    pub(crate) fn reloads(&self) -> bool {
        self.items
            .iter()
            .any(|item| !matches!(item, Control::Link { .. }))
    }

    pub(crate) fn check(&self, resources: &[Resource]) -> Result<(), String> {
        if self.items.is_empty() {
            return Err("`controls` needs a refresh, an action or a link".into());
        }
        let mut refresh = false;
        let mut actions = HashSet::new();
        for item in &self.items {
            match item {
                Control::Refresh if refresh => return Err("`refresh` is added twice".into()),
                Control::Refresh => refresh = true,
                Control::Action { resource, key } => {
                    let Some(owner) = resources.iter().find(|r| &r.name == resource) else {
                        return Err(format!(
                            "control runs an action of `{resource}`, which is not a resource"
                        ));
                    };
                    let Some(action) = owner.actions.iter().find(|a| &a.key == key) else {
                        return Err(format!(
                            "control runs `{key}`, which `{resource}` doesn't have"
                        ));
                    };
                    if !action.standalone || action.follow_up || action.association.is_some() {
                        return Err(format!(
                            "control runs `{key}` of `{resource}`, which is not standalone"
                        ));
                    }
                    if !actions.insert((resource, key)) {
                        return Err(format!("action `{key}` of `{resource}` is added twice"));
                    }
                }
                Control::Link { label, to } => {
                    if label.trim().is_empty() {
                        return Err(format!("link to `{to}` needs a label"));
                    }
                    if !public_address(to) {
                        return Err(format!(
                            "link {label:?} must go to a site path or an HTTP(S) URL"
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}
