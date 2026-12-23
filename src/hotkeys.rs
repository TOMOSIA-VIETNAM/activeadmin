use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::ActiveAdmin;

/// Built-in shortcuts and their badges. Configure with [`ActiveAdmin::hotkeys`].
#[derive(Serialize)]
pub struct Hotkeys {
    enabled: bool,
    badges: bool,
    bindings: BTreeMap<String, Option<String>>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            enabled: true,
            badges: true,
            bindings: [
                ("help", "?"),
                ("search", "/"),
                ("global_search", "Mod+k"),
                ("create", "n"),
                ("edit", "e"),
                ("next_record", "j"),
                ("previous_record", "k"),
                ("save", "Mod+Enter"),
                ("save_alternate", "Mod+s"),
                ("theme", "Shift+t"),
            ]
            .into_iter()
            .map(|(action, key)| (action.into(), Some(key.into())))
            .collect(),
        }
    }
}

impl Hotkeys {
    /// The default set of panel shortcuts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enable or disable shortcuts, including menu shortcuts.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Show key badges next to controls.
    #[must_use]
    pub fn badges(mut self, show: bool) -> Self {
        self.badges = show;
        self
    }

    /// Assign a chord to an action, or disable it with `None`.
    ///
    /// Chords use a lowercase ASCII letter, a digit, `/`, `?`, or a modified
    /// `Enter`. Optional prefixes are `Mod+`, `Alt+`, or `Shift+`.
    #[must_use]
    pub fn bind(mut self, action: &str, key: Option<&str>) -> Self {
        self.bindings.insert(action.into(), key.map(str::to_owned));
        self
    }

    pub(crate) fn check(&self, menu: &HashSet<String>) -> Result<(), String> {
        let known = Self::new().bindings;
        let mut used = HashSet::new();
        for (action, key) in &self.bindings {
            if !known.contains_key(action) {
                return Err(format!("unknown shortcut action `{action}`"));
            }
            let Some(key) = key else { continue };
            if !valid(key) {
                return Err(format!("invalid shortcut `{key}` for `{action}`"));
            }
            if !used.insert(key) {
                return Err(format!("shortcut `{key}` is used twice"));
            }
            if menu
                .iter()
                .any(|other| other.split(' ').next() == Some(key))
            {
                return Err(format!("shortcut `{key}` conflicts with a menu hotkey"));
            }
        }
        Ok(())
    }
}

fn valid(chord: &str) -> bool {
    let (modifier, key) = chord.split_once('+').unwrap_or(("", chord));
    match (modifier, key) {
        ("", "?") => true,
        ("Mod" | "Alt", "Enter") => true,
        ("Shift", key) => key.len() == 1 && key.bytes().all(|b| b.is_ascii_lowercase()),
        ("" | "Mod" | "Alt", key) => {
            key.len() == 1
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'/')
        }
        _ => false,
    }
}

impl ActiveAdmin {
    /// Configure panel shortcuts and badges.
    #[must_use]
    pub fn hotkeys(mut self, hotkeys: Hotkeys) -> Self {
        self.hotkeys = hotkeys;
        self
    }
}
