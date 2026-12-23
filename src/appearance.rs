use std::fmt::Write;

use crate::ActiveAdmin;

pub(crate) fn valid_hex_color(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[derive(Clone, Copy, Default)]
enum Scheme {
    #[default]
    Auto,
    Light,
    Dark,
}

impl Scheme {
    fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// The panel's initial color scheme, palette and branding.
#[derive(Default)]
pub struct Appearance {
    scheme: Scheme,
    locked: bool,
    accent: Option<String>,
    neutral: Option<String>,
    chart_colors: Option<[String; 6]>,
    logo: Option<String>,
    logo_dark: Option<String>,
    logo_mobile: Option<String>,
    pub(crate) favicon: Option<String>,
}

impl Appearance {
    pub fn auto() -> Self {
        Self::default()
    }

    pub fn light() -> Self {
        Self {
            scheme: Scheme::Light,
            ..Self::default()
        }
    }

    pub fn dark() -> Self {
        Self {
            scheme: Scheme::Dark,
            ..Self::default()
        }
    }

    /// Enforce this scheme in the panel. A locked `auto` follows the OS.
    #[must_use]
    pub fn lock(mut self) -> Self {
        self.locked = true;
        self
    }

    /// A six-digit hex color used to generate the accent shades.
    #[must_use]
    pub fn accent(mut self, color: &str) -> Self {
        self.accent = Some(color.into());
        self
    }

    /// A six-digit hex color used to tint the surfaces and text.
    #[must_use]
    pub fn neutral(mut self, color: &str) -> Self {
        self.neutral = Some(color.into());
        self
    }

    /// The dashboard's six series colors in order. Each uses six-digit hex.
    #[must_use]
    pub fn chart_colors(mut self, colors: [&str; 6]) -> Self {
        self.chart_colors = Some(colors.map(str::to_owned));
        self
    }

    /// A same-origin absolute path to the panel logo.
    #[must_use]
    pub fn logo(mut self, path: &str) -> Self {
        self.logo = Some(path.into());
        self
    }

    /// A logo for the dark scheme.
    #[must_use]
    pub fn logo_dark(mut self, path: &str) -> Self {
        self.logo_dark = Some(path.into());
        self
    }

    /// A logo for compact screens.
    #[must_use]
    pub fn logo_mobile(mut self, path: &str) -> Self {
        self.logo_mobile = Some(path.into());
        self
    }

    /// A same-origin absolute path to the browser tab icon.
    #[must_use]
    pub fn favicon(mut self, path: &str) -> Self {
        self.favicon = Some(path.into());
        self
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        for (name, color) in [("accent", &self.accent), ("neutral", &self.neutral)] {
            if color
                .as_deref()
                .is_some_and(|color| !valid_hex_color(color))
            {
                return Err(format!("appearance `{name}` needs a six-digit hex color"));
            }
        }
        if self
            .chart_colors
            .as_ref()
            .is_some_and(|colors| colors.iter().any(|color| !valid_hex_color(color)))
        {
            return Err("appearance `chart_colors` needs six-digit hex colors".into());
        }
        for (name, path) in [
            ("logo", &self.logo),
            ("logo_dark", &self.logo_dark),
            ("logo_mobile", &self.logo_mobile),
            ("favicon", &self.favicon),
        ] {
            if path.as_deref().is_some_and(|path| {
                !crate::authentication::local_path(path) || path.contains(['"', '<', '>', '\''])
            }) {
                return Err(format!(
                    "appearance `{name}` needs a same-origin absolute path"
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn data(&self) -> serde_json::Value {
        serde_json::json!({
            "scheme": self.scheme.as_str(),
            "locked": self.locked,
            "logo": self.logo,
            "logo_dark": self.logo_dark,
            "logo_mobile": self.logo_mobile,
        })
    }

    pub(crate) fn attributes(&self) -> String {
        let scheme = self.scheme.as_str();
        let lock = if self.locked {
            " data-theme-locked"
        } else {
            ""
        };
        format!("data-theme-default=\"{scheme}\" data-theme=\"{scheme}\"{lock}")
    }

    pub(crate) fn css(&self) -> String {
        let mut declarations = String::new();
        for (name, color) in [("accent", &self.accent), ("neutral", &self.neutral)] {
            if let Some(color) = color {
                let _ = write!(declarations, "--panel-{name}:{color};");
            }
        }
        if let Some(colors) = &self.chart_colors {
            for (i, color) in colors.iter().enumerate() {
                let _ = write!(declarations, "--panel-chart-{}:{color};", i + 1);
            }
        }
        if declarations.is_empty() {
            declarations
        } else {
            format!(":root{{{declarations}}}")
        }
    }
}

impl ActiveAdmin {
    /// Set the panel's appearance. Without a declaration the panel starts
    /// in light mode and lets each browser choose a scheme.
    #[must_use]
    pub fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = appearance;
        self
    }
}

impl Appearance {
    pub(crate) fn has_palette(&self) -> bool {
        self.accent.is_some() || self.neutral.is_some() || self.chart_colors.is_some()
    }
}
