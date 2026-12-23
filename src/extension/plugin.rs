//! Crate-provided extensions for a panel.

use std::{any::Any, collections::HashSet};

use crate::kernel::error::{Error, Result};

use crate::{i18n::Messages, ActiveAdmin, Menu, Resource};

/// A Rust crate can implement this trait and let the host install it with
/// [`ActiveAdmin::plugin`]. Registration runs as the panel is built.
pub trait Plugin {
    /// A stable, unique key such as `"catalog-tools"`.
    fn name(&self) -> &str;

    /// Add the plugin's declarations and return the panel.
    fn register(&self, active_admin: ActiveAdmin) -> ActiveAdmin;
}

#[derive(Default)]
pub(crate) struct Plugins {
    names: Vec<String>,
    /// How many plugins are being registered: one may install another.
    registering: usize,
    changes: Vec<Change>,
    /// API routes, as the HTTP adapter made them.
    pub(crate) routes: Vec<(String, Box<dyn Any + Send + Sync>)>,
    pub(crate) fields: Vec<Renderer>,
    pub(crate) views: Vec<Renderer>,
    pub(crate) styles: Vec<String>,
}

/// What a plugin or the app does to a resource declared elsewhere.
struct Change {
    resource: String,
    apply: Box<dyn FnOnce(Resource) -> Resource + Send + Sync>,
}

pub(crate) struct Renderer {
    pub(crate) key: String,
    source: String,
}

impl Renderer {
    pub(crate) fn script(&self, method: &str) -> String {
        let key = serde_json::Value::String(self.key.clone());
        format!("activeadmin.{method}({key}, (\n{}\n));", self.source)
    }
}

impl Plugins {
    pub(crate) fn has_renderers(&self) -> bool {
        !self.fields.is_empty() || !self.views.is_empty()
    }

    pub(crate) fn registering(&self) -> bool {
        self.registering > 0
    }

    fn check(&self, messages: &Messages) -> Result<()> {
        let mut names = HashSet::new();
        for name in &self.names {
            let key = if !valid_key(name) {
                "plugins.invalid_name"
            } else if !names.insert(name) {
                "plugins.duplicate_name"
            } else {
                continue;
            };
            return Err(Error::Message(messages.t(key, &[("name", name)])));
        }
        for (kind, renderers) in [("field", &self.fields), ("view", &self.views)] {
            let mut names = HashSet::new();
            for renderer in renderers {
                let name = &renderer.key;
                if !valid_key(name) || renderer.source.trim().is_empty() || !names.insert(name) {
                    let key = format!("plugins.invalid_{kind}");
                    return Err(Error::Message(messages.t(&key, &[("name", name)])));
                }
            }
        }
        let mut names = HashSet::new();
        for (name, _) in &self.routes {
            if !valid_key(name) || !names.insert(name) {
                return Err(Error::Message(
                    messages.t("plugins.invalid_routes", &[("name", name)]),
                ));
            }
        }
        Ok(())
    }
}

pub(crate) fn valid_key(key: &str) -> bool {
    key.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && key.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

impl ActiveAdmin {
    /// Install a plugin in declaration order. Duplicate or invalid names
    /// cause `ActiveAdmin::mount` to fail.
    #[must_use]
    pub fn plugin(mut self, plugin: impl Plugin) -> Self {
        self.plugins.registering += 1;
        let mut active_admin = plugin.register(self);
        active_admin.plugins.registering = active_admin.plugins.registering.saturating_sub(1);
        active_admin.plugins.names.push(plugin.name().to_string());
        active_admin
    }

    /// Change a resource declared elsewhere, before or after this call: how a
    /// plugin adds a field or an action to one of the app's.
    ///
    /// ```ignore
    /// .map_resource("products", |products| products.with(archivable))
    /// ```
    ///
    /// Changes are made in order when the panel is mounted, before anything is
    /// checked. `mount` refuses the name of a resource that isn't there. A rule
    /// added this way can narrow what the app allows, not widen it.
    #[must_use]
    pub fn map_resource(
        mut self,
        name: &str,
        change: impl FnOnce(Resource) -> Resource + Send + Sync + 'static,
    ) -> Self {
        self.plugins.changes.push(Change {
            resource: name.to_string(),
            apply: Box::new(change),
        });
        self
    }

    pub(crate) fn map_resources(&mut self) -> Result<()> {
        for Change { resource, apply } in std::mem::take(&mut self.plugins.changes) {
            let Some(at) = self.resources.iter().position(|r| r.name == resource) else {
                return Err(Error::Message(format!(
                    "activeadmin: `map_resource`: there is no resource `{resource}`"
                )));
            };
            let changed = apply(self.resources.remove(at));
            self.resources.insert(at, changed);
        }
        Ok(())
    }

    /// Register a reusable field renderer. `javascript` is a JavaScript
    /// object expression with `show` and/or `edit` functions from the
    /// custom field component API.
    #[must_use]
    pub fn register_field(mut self, key: &str, javascript: &str) -> Self {
        self.plugins.fields.push(Renderer {
            key: key.into(),
            source: javascript.into(),
        });
        self
    }

    /// Register a reusable list view renderer. `javascript` is a JavaScript
    /// object expression with a `render` function. Each resource opts in using
    /// [`Resource::view_type`](crate::Resource::view_type).
    #[must_use]
    pub fn register_view_type(mut self, key: &str, label: &str, javascript: &str) -> Self {
        self.plugins.views.push(Renderer {
            key: key.into(),
            source: javascript.into(),
        });
        self.view_type(key, label)
    }

    /// Append sidebar entries to the host's menu, including the automatic
    /// menu when no explicit menu was given.
    #[must_use]
    pub fn extend_menu(mut self, menu: Menu) -> Self {
        match &mut self.menu_extension {
            Some(existing) => existing.append(menu),
            None => self.menu_extension = Some(menu),
        }
        self
    }

    /// Add a plugin stylesheet. Additional styles are served in registration
    /// order, before the application's own [`ActiveAdmin::style`].
    #[must_use]
    pub fn extend_style(mut self, css: &str) -> Self {
        self.plugins.styles.push(css.into());
        self
    }

    pub(crate) fn check_plugins(&self) -> Result<()> {
        self.plugins.check(&self.translations[&self.locales[0]])
    }

    /// A field that names a component has a script to draw it.
    pub(crate) fn check_components(&self, resource: &Resource) -> Result<(), String> {
        let actions = resource.actions.iter().flat_map(|a| &a.fields);
        for field in resource.fields.iter().chain(actions) {
            self.check_field_component(field)?;
        }
        let mut offered = HashSet::new();
        for key in &resource.view_types {
            if !offered.insert(key) {
                return Err(format!("view type `{key}` is enabled twice"));
            }
            if key != "split" && !self.view_types.iter().any(|(name, _)| name == key) {
                return Err(format!(
                    "view type `{key}` is not registered with ActiveAdmin::view_type"
                ));
            }
            if resource.singleton {
                return Err("a singleton has no alternative list layout".into());
            }
        }
        if let Some(key) = &resource.default_view_type {
            let offered = offered.contains(key) || (key == "tree" && resource.tree.is_some());
            if !offered || resource.default_grid || resource.default_map {
                return Err(format!(
                    "default view type `{key}` needs an enabled view and must be the only default"
                ));
            }
        }
        Ok(())
    }

    fn check_field_component(&self, field: &crate::Field) -> Result<(), String> {
        if let Some(name) = &field.component {
            let registered = self
                .plugins
                .fields
                .iter()
                .any(|renderer| &renderer.key == name);
            if !registered && field.registered_component {
                let messages = &self.translations[&self.locales[0]];
                return Err(messages.t(
                    "plugins.missing_field",
                    &[("field", &field.key), ("name", name)],
                ));
            }
            if !registered && self.scripts.is_empty() {
                return Err(format!(
                    "field `{}` names a component, but no script is \
                     added with `ActiveAdmin::script`",
                    field.key
                ));
            }
        }
        for child in field.look.list.fields.iter().chain(&field.pivot_fields) {
            self.check_field_component(child)?;
        }
        Ok(())
    }

    pub(crate) fn check_view_types(&self) -> Result<()> {
        if self.scripts.is_empty()
            && self.view_types.iter().any(|(key, _)| {
                !self
                    .plugins
                    .views
                    .iter()
                    .any(|renderer| &renderer.key == key)
            })
        {
            return Err(Error::Message("admin view types require a script".into()));
        }
        let mut declared = HashSet::new();
        for (key, label) in &self.view_types {
            let valid = crate::extension::plugin::valid_key(key)
                && !matches!(key.as_str(), "table" | "grid" | "map");
            if !valid || label.trim().is_empty() || !declared.insert(key) {
                return Err(Error::Message(format!(
                    "admin view type `{key}`: expected a unique custom key and a label"
                )));
            }
        }
        Ok(())
    }
}
