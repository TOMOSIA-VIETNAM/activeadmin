//! The Loco app being edited.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// What the app calls the function that builds its panel, `station` before.
pub fn builder(admin: &str) -> &'static str {
    if admin.contains("fn station(") {
        "station"
    } else {
        "active_admin"
    }
}

/// `code` with the names this app's admin module uses. One that has only the
/// old ones keeps them: its version of the library may not know the new.
pub fn named_as_in(admin: &str, code: &str) -> String {
    if !admin.contains("Station") || admin.contains("ActiveAdmin") {
        return code.to_string();
    }
    code.replace("ActiveAdmin", "Station")
        .replace("active_admin", "station")
        .replace("activeadmin.", "station.")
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
        std::fs::read_to_string(self.root.join(path)).map_err(|e| format!("{path}: {e}"))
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
        std::fs::write(self.root.join(path), content).map_err(|e| format!("{path}: {e}"))?;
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
    fn an_app_keeps_the_names_it_has() {
        let code = "use activeadmin::{ActiveAdmin, Page};\nfn register(active_admin: ActiveAdmin) {}\nactiveadmin.page('a');\n";
        let old = "use activeadmin::Station;\npub fn station() -> Station {}\n";
        assert_eq!(
            named_as_in(old, code),
            "use activeadmin::{Station, Page};\nfn register(station: Station) {}\nstation.page('a');\n"
        );
        assert_eq!(builder(old), "station");

        let new = "use activeadmin::ActiveAdmin;\npub fn active_admin() -> ActiveAdmin {}\n";
        assert_eq!(named_as_in(new, code), code);
        assert_eq!(builder(new), "active_admin");
        // The type renamed by hand, the function not yet.
        assert_eq!(builder("pub fn station() -> ActiveAdmin {}"), "station");
    }
}
