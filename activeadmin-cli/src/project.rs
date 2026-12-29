//! The Loco app being edited.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// What the app calls the function that builds its panel. It may be `station`.
pub fn builder(admin: &str) -> &'static str {
    if admin.contains("fn station(") {
        "station"
    } else {
        "active_admin"
    }
}

pub struct Project {
    pub root: PathBuf,
}

impl Project {
    /// The nearest directory, from here upwards, that looks like a Loco app.
    pub fn find() -> Result<Self, String> {
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        here.ancestors()
            .find(|d| d.join("Cargo.toml").is_file() && d.join("src/app.rs").is_file())
            .map(|root| Self {
                root: root.to_path_buf(),
            })
            .ok_or_else(|| "No Loco app here (looked for Cargo.toml and src/app.rs).".to_string())
    }

    pub fn has(&self, path: &str) -> bool {
        self.root.join(path).exists()
    }

    pub fn read(&self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(self.root.join(path))
            // Edits look for `\n`; `update` puts the line endings back.
            .map(|text| text.replace("\r\n", "\n"))
            .map_err(|e| format!("{path}: {e}"))
    }

    pub fn create(&self, path: &str, content: &str) -> Result<(), String> {
        let full = self.root.join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{path}: {e}"))?;
        }
        std::fs::write(full, content).map_err(|e| format!("{path}: {e}"))?;
        println!("  create  {path}");
        Ok(())
    }

    pub fn update(&self, path: &str, content: &str) -> Result<(), String> {
        let full = self.root.join(path);
        let crlf = std::fs::read_to_string(&full).is_ok_and(|old| old.contains("\r\n"));
        let content = if crlf {
            content.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            content.to_string()
        };
        std::fs::write(full, content).map_err(|e| format!("{path}: {e}"))?;
        println!("  update  {path}");
        Ok(())
    }

    /// Tidy a generated file. Not worth failing over if rustfmt is missing.
    pub fn format(&self, path: &str) {
        let _ = Command::new("rustfmt")
            .args(["--edition", "2021"])
            .arg(Path::new(path))
            .current_dir(&self.root)
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_keeps_the_name_of_its_builder() {
        assert_eq!(builder("pub fn station() -> ActiveAdmin {}"), "station");
        assert_eq!(
            builder("pub fn active_admin() -> ActiveAdmin {}"),
            "active_admin"
        );
    }
}
