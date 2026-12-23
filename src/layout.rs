//! The layout of the panel shell.

use serde::Serialize;

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;

const MIN_SIDEBAR: u16 = 160;
const MAX_SIDEBAR: u16 = 480;

/// The maximum width of the panel's main content.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerWidth {
    /// Limit content to 56rem.
    Sm,
    /// Limit content to 72rem.
    Md,
    /// Limit content to 96rem.
    #[default]
    Lg,
    /// Use the available width.
    Full,
}

#[derive(Serialize)]
pub(crate) struct PanelLayout {
    pub(crate) sidebar: Sidebar,
    container_width: ContainerWidth,
    pub(crate) back_to_top: Option<u32>,
}

#[derive(Serialize)]
pub(crate) struct Sidebar {
    pub(crate) width: u16,
    pub(crate) min_width: u16,
    pub(crate) max_width: u16,
    resizable: bool,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            sidebar: Sidebar {
                width: 224,
                min_width: MIN_SIDEBAR,
                max_width: MAX_SIDEBAR,
                resizable: true,
            },
            container_width: ContainerWidth::default(),
            back_to_top: Some(400),
        }
    }
}

impl ActiveAdmin {
    /// The initial width of the expanded desktop sidebar, in pixels.
    /// A saved browser preference takes precedence while resizing is enabled.
    #[must_use]
    pub fn sidebar_width(mut self, pixels: u16) -> Self {
        self.layout.sidebar.width = pixels;
        self
    }

    /// Let the user resize the expanded desktop sidebar. Enabled by default.
    #[must_use]
    pub fn sidebar_resizable(mut self, enabled: bool) -> Self {
        self.layout.sidebar.resizable = enabled;
        self
    }

    /// The maximum width of the main content across the panel.
    #[must_use]
    pub fn container_width(mut self, width: ContainerWidth) -> Self {
        self.layout.container_width = width;
        self
    }

    /// Show a button after scrolling this many pixels from the top. Pass
    /// `None` to hide it. The default threshold is 400 pixels.
    #[must_use]
    pub fn back_to_top(mut self, threshold: Option<u32>) -> Self {
        self.layout.back_to_top = threshold;
        self
    }

    pub(crate) fn check_layout(&self) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let sidebar = &self.layout.sidebar;
        if !(sidebar.min_width..=sidebar.max_width).contains(&sidebar.width) {
            let message = messages.t(
                "errors.sidebar_width",
                &[
                    ("min", &sidebar.min_width.to_string()),
                    ("max", &sidebar.max_width.to_string()),
                ],
            );
            return Err(Error::Message(format!(
                "activeadmin: `sidebar_width`: {message}"
            )));
        }
        if self.layout.back_to_top == Some(0) {
            let message = messages.t("errors.back_to_top", &[]);
            return Err(Error::Message(format!(
                "activeadmin: `back_to_top`: {message}"
            )));
        }
        Ok(())
    }
}
