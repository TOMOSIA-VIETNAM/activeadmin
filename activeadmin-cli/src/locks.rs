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
        keep_one_per_record(project)?;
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
            "\nAdd this to the panel in {ADMIN}, with \
             `use crate::models::_entities::admin_locks;`:\n\n{BY_HAND}"
        );
    }
    Ok(())
}

/// The unique index that keeps two people from both making a record's lock.
const INDEX: &str = r#"use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.create_index(
            Index::create()
                .name("idx-admin_locks-resource-record_id")
                .table(Alias::new("admin_locks"))
                .col(Alias::new("resource"))
                .col(Alias::new("record_id"))
                .unique()
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.drop_index(
            Index::drop()
                .name("idx-admin_locks-resource-record_id")
                .table(Alias::new("admin_locks"))
                .to_owned(),
        )
        .await
    }
}
"#;

const MIGRATOR: &str = "migration/src/lib.rs";

/// Add the index in a migration of its own, after the one Loco just wrote,
/// and run it.
fn keep_one_per_record(project: &Project) -> Result<(), String> {
    let by_hand = "\nAdd a unique index on `admin_locks (resource, record_id)` in a migration.";
    let written = std::fs::read_dir(project.root.join("migration/src"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".rs").map(str::to_string))
        .find(|name| name.starts_with('m') && name.ends_with("_admin_locks"));
    let Some(written) = written else {
        println!("{by_hand}");
        return Ok(());
    };
    let module = format!("{written}_unique");
    let Some(migrator) = register(&project.read(MIGRATOR)?, &module) else {
        println!("{by_hand}");
        return Ok(());
    };
    project.create(&format!("migration/src/{module}.rs"), INDEX)?;
    project.update(MIGRATOR, &migrator)?;
    let status = Command::new("cargo")
        .args(["loco", "db", "migrate"])
        .current_dir(&project.root)
        .status()
        .map_err(|e| format!("cargo loco: {e}"))?;
    if !status.success() {
        return Err("Couldn't add the index. Run `cargo loco db migrate`.".to_string());
    }
    Ok(())
}

/// List `module` last among Loco's migrations. `None` if the file has been
/// changed too much to tell where.
fn register(migrator: &str, module: &str) -> Option<String> {
    let line = |text: &str, marker: &str| {
        let at = text.find(marker)?;
        Some(text[..at].rfind('\n').map_or(0, |end| end + 1))
    };
    let mut migrator = migrator.to_string();
    let last = line(&migrator, "inject-above")?;
    migrator.insert_str(
        last,
        &format!("            Box::new({module}::Migration),\n"),
    );
    let declared = line(&migrator, "pub struct Migrator")?;
    migrator.insert_str(declared, &format!("mod {module};\n"));
    Some(migrator)
}

/// Add the locks to the file `install` wrote. `None` if it's been changed
/// too much to tell where.
fn wire(admin: &str) -> Option<String> {
    let gate = ".authorize(is_admin)";
    let import = "use crate::models::users";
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
    fn adds_locks_to_the_installed_panel() {
        let admin = "use activeadmin::{ActiveAdmin, Context};\n\nuse crate::models::users;\n\n\
                     pub fn active_admin() -> ActiveAdmin {\n    ActiveAdmin::new(\"Admin\")\n        \
                     .authorize(is_admin)\n}\n";
        let out = wire(admin).unwrap();
        assert!(out.contains(".locks::<admin_locks::Entity, admin_locks::ActiveModel>()"));
        assert!(out.contains("use crate::models::_entities::admin_locks;"));
        syn::parse_file(&out).unwrap();
    }

    #[test]
    fn lists_the_index_after_the_table() {
        let migrator = "mod m1_admin_locks;\npub struct Migrator;\n\n\
                        fn migrations() {\n    vec![\n            \
                        Box::new(m1_admin_locks::Migration),\n            \
                        // inject-above (do not remove this comment)\n    ]\n}\n";
        let out = register(migrator, "m1_admin_locks_unique").unwrap();
        assert!(out.contains("mod m1_admin_locks_unique;\npub struct Migrator"));
        assert!(out.contains(
            "Box::new(m1_admin_locks::Migration),\n            \
             Box::new(m1_admin_locks_unique::Migration),\n"
        ));
        assert!(register("pub struct Migrator;", "m").is_none());
        syn::parse_file(INDEX).unwrap();
    }

    #[test]
    fn leaves_a_file_it_does_not_recognize() {
        assert!(wire("fn active_admin() {}").is_none());
    }
}
