//! Where a resource's forms go after a successful save.

use super::{Resource, View};

/// A page to open after saving a record form.
#[derive(Clone, Debug)]
pub enum SaveDestination {
    /// The resource's index or the saved record's Show page.
    View(View),
    /// The saved record's Edit page.
    Edit,
    /// A root-relative page in the host application.
    Path(String),
}

impl SaveDestination {
    /// Open a host application page, such as `/moderation?tab=recent`.
    pub fn path(path: &str) -> Self {
        Self::Path(path.to_string())
    }

    pub(crate) fn check(&self) -> Result<(), &'static str> {
        match self {
            Self::View(View::Export) => Err("the CSV export is not a form destination"),
            Self::Path(path)
                if !path.starts_with('/')
                    || path.starts_with("//")
                    || path.contains('\\')
                    || path.chars().any(|ch| ch.is_control() || ch.is_whitespace()) =>
            {
                Err("the destination must be a root-relative path on this site")
            }
            _ => Ok(()),
        }
    }
}

impl From<View> for SaveDestination {
    fn from(view: View) -> Self {
        Self::View(view)
    }
}

impl Resource {
    /// Open the same destination after creating or updating a record.
    #[must_use]
    pub fn after_save_go_to(mut self, destination: impl Into<SaveDestination>) -> Self {
        let destination = destination.into();
        self.after_create = Some(destination.clone());
        self.after_update = Some(destination);
        self
    }

    /// Open this destination after the new record form saves, including copies.
    #[must_use]
    pub fn after_create_go_to(mut self, destination: impl Into<SaveDestination>) -> Self {
        self.after_create = Some(destination.into());
        self
    }

    /// Open this destination after the edit form saves.
    #[must_use]
    pub fn after_update_go_to(mut self, destination: impl Into<SaveDestination>) -> Self {
        self.after_update = Some(destination.into());
        self
    }

    pub(crate) fn check_save_destinations(&self) -> Result<(), String> {
        for (method, destination) in [
            ("after_create_go_to", &self.after_create),
            ("after_update_go_to", &self.after_update),
        ] {
            if let Some(destination) = destination {
                destination
                    .check()
                    .map_err(|why| format!("`{method}`: {why}"))?;
            }
        }
        Ok(())
    }
}
