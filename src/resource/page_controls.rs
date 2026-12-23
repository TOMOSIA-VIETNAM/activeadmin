use std::{collections::HashSet, future::Future, pin::Pin, sync::Arc};

use crate::Context;

use crate::{Resource, View};

type Rule =
    Arc<dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

#[derive(Clone)]
pub(crate) enum Item {
    Builtin(&'static str),
    Link {
        label: String,
        href: String,
    },
    Action(String),
    Group {
        label: String,
        controls: PageControls,
    },
}

#[derive(Clone)]
pub(crate) struct Control {
    pub(crate) item: Item,
    pub(crate) visible: Option<Rule>,
}

/// An ordered set of controls that replaces a resource page's toolbar.
#[derive(Clone, Default)]
pub struct PageControls {
    pub(crate) items: Vec<Control>,
    misplaced_visibility: bool,
}

macro_rules! button {
    ($name:ident, $label:literal) => {
        #[doc = $label]
        #[must_use]
        pub fn $name(self) -> Self {
            self.push(Item::Builtin(stringify!($name)))
        }
    };
}

impl PageControls {
    button!(back, "Return to the previous record or list.");
    button!(edit, "Open the record's edit form.");
    button!(delete, "Delete the record, with the usual confirmation.");
    button!(duplicate, "Start a copy of the record.");
    button!(impersonate, "Sign in as the person this record is about.");
    button!(public_page, "Open the record's public page.");
    button!(
        trash_actions,
        "Show restore and permanent deletion on a trashed record."
    );
    button!(actions, "Offer the remaining eligible custom actions.");
    button!(create, "Create a record.");
    button!(export, "Export the current list.");
    button!(import, "Import records from CSV.");
    button!(trash, "Switch between live and trashed records.");
    button!(views, "Show the saved views menu.");
    button!(columns, "Show the column chooser.");
    button!(layouts, "Choose a list layout.");
    button!(editor, "Open the resource source in the editor.");
    button!(save, "Submit the form.");
    button!(cancel, "Leave the form.");
    button!(publish, "Publish or unpublish a draft.");
    button!(save_another, "Save and create another record.");

    fn push(mut self, item: Item) -> Self {
        self.items.push(Control {
            item,
            visible: None,
        });
        self
    }

    /// Add a link to an app path or to an HTTP(S) address.
    #[must_use]
    pub fn link(self, label: &str, href: &str) -> Self {
        self.push(Item::Link {
            label: label.into(),
            href: href.into(),
        })
    }

    /// Offer one registered action as its own control.
    #[must_use]
    pub fn action(self, key: &str) -> Self {
        self.push(Item::Action(key.into()))
    }

    /// Put links and actions under a dropdown label.
    #[must_use]
    pub fn group(self, label: &str, build: impl FnOnce(Self) -> Self) -> Self {
        self.push(Item::Group {
            label: label.into(),
            controls: build(Self::default()),
        })
    }

    /// Show the last control only when the signed-in user passes this rule.
    #[must_use]
    pub fn visible<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        if let Some(control) = self.items.last_mut() {
            control.visible = Some(Arc::new(move |ctx, pid| Box::pin(check(ctx, pid))));
        } else {
            self.misplaced_visibility = true;
        }
        self
    }

    fn check(
        &self,
        page: &str,
        actions: &[crate::CustomAction],
        seen: &mut HashSet<String>,
        grouped: bool,
    ) -> Result<(), String> {
        if self.misplaced_visibility {
            return Err("`visible` must follow a control".into());
        }
        let builtins: &[&str] = match page {
            "show" => &[
                "back",
                "edit",
                "delete",
                "duplicate",
                "impersonate",
                "public_page",
                "editor",
                "trash_actions",
                "actions",
            ],
            "index" => &[
                "create", "export", "import", "trash", "views", "columns", "layouts", "actions",
                "editor",
            ],
            _ => &["save", "cancel", "publish", "save_another"],
        };
        for control in &self.items {
            let id = match &control.item {
                Item::Builtin(key) => {
                    if grouped || !builtins.contains(key) {
                        return Err(format!("control `{key}` is unavailable here"));
                    }
                    (*key).into()
                }
                Item::Link { label, href } => {
                    if label.trim().is_empty()
                        || (!crate::authentication::local_path(href)
                            && crate::Field::absolute_image_url(href).is_none())
                    {
                        return Err(format!(
                            "link `{label}` needs a label and an app path or HTTP(S) URL"
                        ));
                    }
                    format!("link:{label}")
                }
                Item::Action(key) => {
                    let view = if page == "index" {
                        View::Index
                    } else {
                        View::Show
                    };
                    let available = actions.iter().any(|action| {
                        action.key == *key
                            && !action.follow_up
                            && action.association.is_none()
                            && (page == "index") == action.standalone
                            && action.view.is_none_or(|bound| bound == view)
                    });
                    if !available {
                        return Err(format!("action `{key}` is unavailable here"));
                    }
                    format!("action:{key}")
                }
                Item::Group { label, controls } => {
                    if grouped || label.trim().is_empty() || controls.items.is_empty() {
                        return Err(
                            "a control group needs a label and controls, without nested groups"
                                .into(),
                        );
                    }
                    controls.check(page, actions, seen, true)?;
                    format!("group:{label}")
                }
            };
            if !seen.insert(id.clone()) {
                return Err(format!("control `{id}` is listed twice"));
            }
        }
        Ok(())
    }
}

impl Resource {
    /// Replace the record's Show toolbar.
    #[must_use]
    pub fn show_controls(mut self, build: impl FnOnce(PageControls) -> PageControls) -> Self {
        self.show_controls = Some(build(PageControls::default()));
        self
    }

    /// Replace the list header's toolbar.
    #[must_use]
    pub fn index_controls(mut self, build: impl FnOnce(PageControls) -> PageControls) -> Self {
        self.index_controls = Some(build(PageControls::default()));
        self
    }

    /// Replace the Edit and New form controls.
    #[must_use]
    pub fn edit_controls(mut self, build: impl FnOnce(PageControls) -> PageControls) -> Self {
        self.edit_controls = Some(build(PageControls::default()));
        self
    }

    pub(crate) fn check_page_controls(&self) -> Result<(), String> {
        for (page, controls) in [
            ("show", &self.show_controls),
            ("index", &self.index_controls),
            ("edit", &self.edit_controls),
        ] {
            if let Some(controls) = controls {
                controls
                    .check(page, &self.actions, &mut HashSet::new(), false)
                    .map_err(|error| format!("{page}_controls: {error}"))?;
            }
        }
        Ok(())
    }
}
