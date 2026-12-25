//! `cargo activeadmin saved-views`: let users save lists under a name.

use std::process::Command;

use crate::project::Project;

const ADMIN: &str = "src/admin/mod.rs";

/// The table, as `cargo loco generate model` takes it.
pub(crate) const MODEL: [&str; 7] = [
    "admin_view",
    "resource:string!",
    "name:string!",
    "owner_pid:string!",
    "shared:bool!",
    "query:text!",
    "columns:json",
];

const BY_HAND: &str = "    .saved_views::<admin_views::Entity, admin_views::ActiveModel>()";

pub fn run(project: &Project) -> Result<(), String> {
    if !project.has(ADMIN) {
        return Err("Run `cargo activeadmin install` first.".to_string());
    }
    let admin = project.read(ADMIN)?;

    if !project.has("src/models/admin_views.rs") {
        // Loco writes the migration, runs it, and generates the entity.
        let status = Command::new("cargo")
            .args(["loco", "generate", "model"])
            .args(MODEL)
            .current_dir(&project.root)
            .status()
            .map_err(|e| format!("cargo loco: {e}"))?;
        if !status.success() {
            return Err("Couldn't create the table. Is the database running?".to_string());
        }
    }

    if admin.contains(".saved_views::<") {
        println!("\nThe panel already saves views.");
        return Ok(());
    }
    if let Some(admin) = wire(&admin) {
        project.update(ADMIN, &admin)?;
        project.format(ADMIN);
        println!("\nDone. Restart the server: lists get a Views menu.");
    } else {
        println!(
            "\nAdd this to the panel in {ADMIN}, with \
             `use crate::models::_entities::admin_views;`:\n\n{BY_HAND}"
        );
    }
    Ok(())
}

/// Add saved views to the file `install` wrote. `None` if it's been changed
/// too much to tell where.
fn wire(admin: &str) -> Option<String> {
    let gate = ".authorize(is_admin)";
    // With or without the `as user_model` that keeps `mod users;` free.
    let import = "use crate::models::users";
    if !admin.contains(gate) || !admin.contains(import) {
        return None;
    }
    let admin = admin.replacen(gate, &format!("{}\n        {gate}", BY_HAND.trim()), 1);
    Some(admin.replacen(
        import,
        &format!("use crate::models::_entities::admin_views;\n{import}"),
        1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_saved_views_to_the_installed_panel() {
        let admin = "use activeadmin::{ActiveAdmin, Context};\n\nuse crate::models::users;\n\n\
                     pub fn active_admin() -> ActiveAdmin {\n    ActiveAdmin::new(\"Admin\")\n        \
                     .authorize(is_admin)\n}\n";
        let out = wire(admin).unwrap();
        assert!(out.contains(".saved_views::<admin_views::Entity, admin_views::ActiveModel>()"));
        assert!(out.contains("use crate::models::_entities::admin_views;"));
        syn::parse_file(&out).unwrap();
    }

    #[test]
    fn leaves_a_file_it_does_not_recognize() {
        assert!(wire("fn active_admin() {}").is_none());
    }
}
