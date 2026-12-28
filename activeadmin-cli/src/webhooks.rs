//! `cargo activeadmin webhooks`: the table webhook deliveries are written to.

use std::process::Command;

use crate::project::{builder, Project};

const ADMIN: &str = "src/admin/mod.rs";

/// The table, as `cargo loco generate model` takes it.
pub(crate) const MODEL: [&str; 10] = [
    "admin_webhook_delivery",
    "delivery_id:string!",
    "url:string!",
    "event:string!",
    "resource:string!",
    "record_id:string!",
    "attempt:int!",
    "status:int",
    "delivered:bool!",
    "response:text",
];

/// What Loco calls the table it makes for [`MODEL`].
pub(crate) const TABLE: &str = "admin_webhook_deliveries";

const BY_HAND: &str = "    .webhook_deliveries::<admin_webhook_deliveries::Entity, admin_webhook_deliveries::ActiveModel>()";

/// What only the app can decide: where to send, and who reads the log.
const NEXT: &str = r#"
Now declare a webhook on the panel, and who may read the log:

    .webhook(
        activeadmin::Webhook::new("https://example.com/hooks/admin")
            .on([activeadmin::Event::Created, activeadmin::Event::Updated])
            .secret(std::env::var("WEBHOOK_SECRET").unwrap_or_default()),
    )
    .webhook_log(|ctx, pid| async move { /* may this user read it? */ false })

`openssl rand -base64 32` makes a secret. If the app's workers run in
`BackgroundQueue` mode, register the sender in `connect_workers` in src/app.rs:

    use activeadmin::Mount;
    crate::admin::active_admin().connect_webhooks(ctx, queue).await?;
"#;

pub fn run(project: &Project) -> Result<(), String> {
    if !project.has(ADMIN) {
        return Err("Run `cargo activeadmin install` first.".to_string());
    }
    let admin = project.read(ADMIN)?;
    let next = NEXT.replace("active_admin", builder(&admin));

    if !project.has(&format!("src/models/{TABLE}.rs")) {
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

    if admin.contains(".webhook_deliveries::<") {
        println!("\nThe panel already has a webhook delivery log.");
    } else if let Some(admin) = wire(&admin) {
        project.update(ADMIN, &admin)?;
        project.format(ADMIN);
        println!("{next}");
    } else {
        println!(
            "\nAdd this to the panel in {ADMIN}, with \
             `use crate::models::_entities::{TABLE};`:\n\n{BY_HAND}\n{next}"
        );
    }
    Ok(())
}

/// Add the log to the file `install` wrote. `None` if it's been changed too
/// much to tell where.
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
        &format!("use crate::models::_entities::{TABLE};\n{import}"),
        1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_log_to_the_installed_panel() {
        let admin = "use activeadmin::{ActiveAdmin, Context};\n\nuse crate::models::users;\n\n\
                     pub fn active_admin() -> ActiveAdmin {\n    ActiveAdmin::new(\"Admin\")\n        \
                     .authorize(is_admin)\n}\n";
        let out = wire(admin).unwrap();
        assert!(out.contains(
            ".webhook_deliveries::<admin_webhook_deliveries::Entity, admin_webhook_deliveries::ActiveModel>()"
        ));
        assert!(out.contains("use crate::models::_entities::admin_webhook_deliveries;"));
        syn::parse_file(&out).unwrap();
    }

    #[test]
    fn leaves_a_file_it_does_not_recognize() {
        assert!(wire("fn active_admin() {}").is_none());
    }
}
