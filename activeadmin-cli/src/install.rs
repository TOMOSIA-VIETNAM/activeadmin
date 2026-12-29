use crate::project::{builder, Project};

const DEPENDENCY: &str = "activeadmin = \"0.3.1\"\n";

const ADMIN: &str = r#"//! The admin at `/admin`. One file per resource.

use activeadmin::{ActiveAdmin, Context};

use crate::models::users as user_model;

pub fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Admin")
        .authorize(is_admin)
}

/// Admins are the users whose email is listed in `ADMIN_EMAILS`
/// (comma-separated).
async fn is_admin(ctx: Context, pid: String) -> bool {
    let Ok(user) = user_model::Model::find_by_pid(&ctx.db, &pid).await else {
        return false;
    };
{VERIFIED}    std::env::var("ADMIN_EMAILS")
        .unwrap_or_default()
        .split(',')
        .any(|email| email.trim().eq_ignore_ascii_case(&user.email))
}
"#;

/// Anyone can register any address, so an unverified one proves nothing.
const VERIFIED: &str = "    // Anyone can register any address: only a verified one counts.
    if user.email_verified_at.is_none() {
        return false;
    }
";

/// `src/admin/mod.rs` for an app whose users can, or can't, verify an email.
fn admin_module(verifies: bool) -> String {
    ADMIN.replace("{VERIFIED}", if verifies { VERIFIED } else { "" })
}

const HOOK: &str =
    "    async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
        use activeadmin::Mount;
        crate::admin::active_admin().mount(router, ctx)
    }

";

pub fn run(project: &Project) -> Result<(), String> {
    if !project.has("src/models/users.rs") {
        return Err(
            "This app has no users model, which the panel needs for sign-in.\n\
             Create the app with Loco's SaaS starter."
                .to_string(),
        );
    }
    let verifies = project
        .read("src/models/_entities/users.rs")
        .is_ok_and(|users| users.contains("email_verified_at"));
    let cargo = project.read("Cargo.toml")?;
    let lib = project.read("src/lib.rs")?;
    let app = project.read("src/app.rs")?;

    // Work out every edit before writing anything.
    let cargo = if depends_on_activeadmin(&cargo) {
        None
    } else {
        Some(add_dependency(&cargo)?)
    };
    let lib = add_module(&lib);
    // An app installed before may still call it `station`.
    let builder = match project.read("src/admin/mod.rs") {
        Ok(admin) => builder(&admin),
        Err(_) => "active_admin",
    };
    let (app, manual) = if ["active_admin", "station"]
        .iter()
        .any(|name| app.contains(&format!("crate::admin::{name}()")))
    {
        (None, false)
    } else {
        match add_hook(&app) {
            Some(app) => (
                Some(app.replace("admin::active_admin()", &format!("admin::{builder}()"))),
                false,
            ),
            None => (None, true),
        }
    };

    if let Some(cargo) = cargo {
        project.update("Cargo.toml", &cargo)?;
    }
    if !project.has("src/admin/mod.rs") {
        project.create("src/admin/mod.rs", &admin_module(verifies))?;
        project.format("src/admin/mod.rs");
    }
    if let Some(lib) = lib {
        project.update("src/lib.rs", &lib)?;
    }
    if let Some(app) = app {
        project.update("src/app.rs", &app)?;
    }

    if manual {
        println!(
            "\nsrc/app.rs already has `after_routes`. Add this to it yourself:\n\n    \
             use activeadmin::Mount;\n    \
             crate::admin::{builder}().mount(router, ctx)"
        );
    }
    println!(
        "\nInstalled. Next:\n  \
         cargo activeadmin resource <name>\n  \
         ADMIN_EMAILS=you@example.com cargo loco start   # then open /admin"
    );
    println!(
        "\n{}",
        if verifies {
            "Only a verified email makes an admin: follow the link Loco emails on sign-up, \
             or set `email_verified_at` on your own row."
        } else {
            "Warning: your users have no `email_verified_at`, so anyone who registers a \
             listed address first becomes an admin. Create those accounts before listing them."
        }
    );
    Ok(())
}

/// Whether `[dependencies]` has `activeadmin` itself already.
fn depends_on_activeadmin(cargo: &str) -> bool {
    let mut section = "";
    cargo.lines().map(str::trim).any(|line| {
        if line.starts_with('[') {
            section = line
                .split(']')
                .next()
                .unwrap_or(line)
                .trim_start_matches('[');
            return section == "dependencies.activeadmin";
        }
        let key = line.split(['=', '.']).next().unwrap_or(line).trim();
        section == "dependencies" && key == "activeadmin"
    })
}

fn add_dependency(cargo: &str) -> Result<String, String> {
    let header = "\n[dependencies]\n";
    if !cargo.contains(header) {
        return Err("Cargo.toml has no [dependencies] section.".to_string());
    }
    Ok(cargo.replacen(header, &format!("{header}{DEPENDENCY}"), 1))
}

/// `lib.rs` with `pub mod admin;` below its inner docs and attributes, which
/// have to come first. `None` if the module is there already.
fn add_module(lib: &str) -> Option<String> {
    let declared = syn::parse_file(lib).is_ok_and(|file| {
        file.items
            .iter()
            .any(|item| matches!(item, syn::Item::Mod(m) if m.ident == "admin"))
    });
    if declared {
        return None;
    }
    let mut at = end_of_inner(lib);
    if at > 0 {
        // Past the rest of that line.
        at = lib[at..].find('\n').map_or(lib.len(), |n| at + n + 1);
    }
    let (head, tail) = lib.split_at(at);
    let gap = if head.is_empty() || head.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    Some(format!("{head}{gap}pub mod admin;\n{tail}"))
}

/// Where the last `//!`, `/*! */` or `#![...]` at the top of a file ends.
fn end_of_inner(source: &str) -> usize {
    let mut at = 0;
    let mut end = 0;
    loop {
        let rest = source[at..].trim_start();
        let start = source.len() - rest.len();
        let line = rest.find('\n').unwrap_or(rest.len());
        let (length, inner) = if rest.starts_with("//!") {
            (line, true)
        } else if rest.starts_with("///") && !rest.starts_with("////") {
            break;
        } else if rest.starts_with("//") {
            (line, false)
        } else if rest.starts_with("/*") {
            (comment_length(rest), rest.starts_with("/*!"))
        } else if rest.starts_with("#!") && rest[2..].trim_start().starts_with('[') {
            (attribute_length(rest), true)
        } else {
            break;
        };
        at = start + length;
        if inner {
            end = at;
        }
    }
    end
}

/// The length of the block comment `source` starts with; they nest.
fn comment_length(source: &str) -> usize {
    let bytes = source.as_bytes();
    let (mut at, mut depth) = (0, 0usize);
    while at + 1 < bytes.len() {
        match &bytes[at..at + 2] {
            b"/*" => {
                depth += 1;
                at += 2;
            }
            b"*/" => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return at;
                }
            }
            _ => at += 1,
        }
    }
    bytes.len()
}

/// The length of the `#![...]` `source` starts with, over as many lines as it
/// takes. Brackets inside strings don't count.
fn attribute_length(source: &str) -> usize {
    let bytes = source.as_bytes();
    let (mut at, mut depth, mut quoted) = (0, 0usize, false);
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if quoted => at += 1,
            b'"' => quoted = !quoted,
            b'[' if !quoted => depth += 1,
            b']' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    bytes.len()
}

/// Put `after_routes` first in `impl Hooks`. `None` if the app has its own.
fn add_hook(app: &str) -> Option<String> {
    if app.contains("fn after_routes") {
        return None;
    }
    let start = app.find("impl Hooks for ")?;
    let body = start + app[start..].find("{\n")? + 2;
    Some(format!("{}{HOOK}{}", &app[..body], &app[body..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_hook_inside_impl_hooks() {
        let app = "pub struct App;\n#[async_trait]\nimpl Hooks for App {\n    fn x() {}\n}\n";
        let out = add_hook(app).unwrap();
        assert!(out.contains("impl Hooks for App {\n    async fn after_routes"));
        assert!(out.ends_with("    fn x() {}\n}\n"));
        syn::parse_file(&out).unwrap();
    }

    #[test]
    fn leaves_an_existing_after_routes_alone() {
        assert!(add_hook("impl Hooks for App {\n    async fn after_routes() {}\n}\n").is_none());
    }

    #[test]
    fn declares_the_module_below_inner_docs_and_attributes() {
        let lib = "// Licence.\n//! The app.\n/*! More. /* nested */ */\n#![allow(\n    clippy::all,\n    unused\n)]\n#![doc = \"a ] b\"] // why\n\n/// The app.\npub mod app;\n";
        let out = add_module(lib).unwrap();
        assert!(
            out.contains("// why\npub mod admin;\n\n/// The app."),
            "{out}"
        );
        syn::parse_file(&out).unwrap();
        assert_eq!(add_module(&out), None);
        assert_eq!(add_module("pub(crate) mod admin;\n"), None);
        assert_eq!(
            add_module("pub mod app;\n").unwrap(),
            "pub mod admin;\npub mod app;\n"
        );
        assert_eq!(
            add_module("//! Docs").unwrap(),
            "//! Docs\npub mod admin;\n"
        );
    }

    #[test]
    fn the_admin_of_a_new_app_parses_and_is_not_open() {
        for verifies in [true, false] {
            let admin = admin_module(verifies);
            syn::parse_file(&admin).unwrap();
            assert_eq!(admin.contains("email_verified_at"), verifies);
            assert!(!admin.contains("{VERIFIED}"));
        }
        assert!(!ADMIN.contains("open_by_default"));
        assert!(ADMIN.contains("use crate::models::users as user_model;"));
    }

    #[test]
    fn knows_the_dependency_however_it_is_written() {
        for has in [
            "[dependencies]\nactiveadmin = \"1\"\n",
            "[dependencies]\nactiveadmin.workspace = true\n",
            "[dependencies.activeadmin]\nversion = \"1\"\n",
        ] {
            assert!(depends_on_activeadmin(has), "{has}");
        }
        for lacks in [
            "[dev-dependencies]\nactiveadmin = \"1\"\n",
            "[dependencies]\nactiveadmin-core = \"1\"\n",
        ] {
            assert!(!depends_on_activeadmin(lacks), "{lacks}");
        }
    }

    #[test]
    fn adds_the_dependency_once_under_dependencies() {
        let out = add_dependency("[package]\n\n[dependencies]\nserde = \"1\"\n").unwrap();
        assert!(out.contains("[dependencies]\nactiveadmin = "));
    }
}
