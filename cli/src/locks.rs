//! `cargo activeadmin locks`: tell who is editing a record.

use std::process::Command;

use crate::project::Project;

const ADMIN: &str = "src/admin/mod.rs";

/// The table, as `cargo loco generate model` takes it.
pub(crate) const MODEL: [&str; 5] = [
    "admin_lock",
    "resource:string!",
    "record_id:string!",
    "owner_pid:string!",
    "expires_at:tstz!",
];

const BY_HAND: &str = "    .locks::<admin_locks::Entity, admin_locks::ActiveModel>()";

pub fn run(project: &Project) -> Result<(), String> {
    if !project.has(ADMIN) {
        return Err("Run `cargo activeadmin install` first.".to_string());
    }
    let admin = project.read(ADMIN)?;

    if !project.has("src/models/admin_locks.rs") {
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

    if admin.contains(".locks::<") {
        println!("\nThe panel already keeps locks.");
        return Ok(());
    }
    if let Some(admin) = wire(&admin) {
        project.update(ADMIN, &admin)?;
        project.format(ADMIN);
        println!("\nDone. Restart the server, then give a resource `.lockable(Duration::from_secs(300))`.");
    } else {
        println!(
            "\nAdd this to your `Station` in {ADMIN}, with \
             `use crate::models::_entities::admin_locks;`:\n\n{BY_HAND}"
        );
    }
    Ok(())
}

/// Add the locks to the file `install` wrote. `None` if it's been changed
/// too much to tell where.
fn wire(admin: &str) -> Option<String> {
    let gate = ".authorize(is_admin)";
    let import = "use crate::models::users;\n";
    if !admin.contains(gate) || !admin.contains(import) {
        return None;
    }
    let admin = admin.replacen(gate, &format!("{}\n        {gate}", BY_HAND.trim()), 1);
    Some(admin.replacen(
        import,
        &format!("use crate::models::_entities::admin_locks;\n{import}"),
        1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_locks_to_the_installed_station() {
        let admin = "use activeadmin::{Context, Station};\n\nuse crate::models::users;\n\n\
                     pub fn station() -> Station {\n    Station::new(\"Admin\")\n        \
                     .authorize(is_admin)\n}\n";
        let out = wire(admin).unwrap();
        assert!(out.contains(".locks::<admin_locks::Entity, admin_locks::ActiveModel>()"));
        assert!(out.contains("use crate::models::_entities::admin_locks;"));
        syn::parse_file(&out).unwrap();
    }

    #[test]
    fn leaves_a_file_it_does_not_recognize() {
        assert!(wire("fn station() {}").is_none());
    }
}
