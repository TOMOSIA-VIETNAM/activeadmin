use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Editor};
use axum::{http::StatusCode, Router};
use loco_rs::environment::Environment;

use crate::support::{categories_resource, context, products_resource, App};

const META: &str = "/admin/api/meta";
const SOURCE: &str = "tests/panel/editor_links.rs";

#[tokio::test]
async fn editor_links_require_opt_in_development_and_resource_access() {
    let mut ctx = context().await;
    let active_admin = || {
        ActiveAdmin::new("Test")
            .open_by_default()
            .authorize(|_, _| async { true })
            .resource(
                categories_resource().authorize(|_, pid, action| async move {
                    pid == "admin" || action != Action::Read
                }),
            )
    };
    for editor in [Editor::VsCode, Editor::Cursor] {
        for environment in [
            Environment::Production,
            Environment::Test,
            Environment::Development,
        ] {
            let local = environment == Environment::Development && cfg!(debug_assertions);
            ctx.environment = environment;
            let app = App {
                router: ActiveAdmin::new("Test")
                    .open_by_default()
                    .editor(editor)
                    .authorize(|_, _| async { true })
                    .resource(categories_resource().editor_source(SOURCE).authorize(
                        |_, pid, action| async move { pid == "admin" || action != Action::Read },
                    ))
                    .resource(products_resource())
                    .mount(Router::new(), &ctx)
                    .unwrap(),
            };
            let (status, meta) = app.get(META).await;
            assert_eq!(status, StatusCode::OK);
            let link = &meta["resources"][0]["editor_url"];
            if local {
                let scheme = if editor == Editor::VsCode {
                    "vscode"
                } else {
                    "cursor"
                };
                let link = link.as_str().unwrap();
                assert!(link.starts_with(&format!("{scheme}://file/")), "{link}");
                assert!(link.ends_with(SOURCE), "{link}");
            } else {
                assert!(link.is_null(), "{meta}");
            }
            assert!(meta["resources"][1]["editor_url"].is_null());
            let (status, staff) = app.staff("GET", META, None).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(staff["resources"].as_array().unwrap().len(), 1);
            assert_eq!(staff["resources"][0]["name"], "products");
        }
    }
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    assert!(app.get(META).await.1["resources"][0]["editor_url"].is_null());
}

#[tokio::test]
async fn mount_rejects_malformed_editor_source_declarations() {
    let mut ctx = context().await;
    ctx.environment = Environment::Development;
    for source in ["../outside.rs", "src/lib.toml", ""] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .editor(Editor::Cursor)
            .resource(categories_resource().editor_source(source))
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(
            error.contains("editor_source") && error.contains("categories"),
            "{error}"
        );
    }
    assert!(ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().editor_source(SOURCE))
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string()
        .contains("ActiveAdmin::editor"));
    if cfg!(debug_assertions) {
        assert!(ActiveAdmin::new("Test")
            .open_by_default()
            .editor(Editor::Cursor)
            .resource(categories_resource().editor_source("src/admin/does_not_exist.rs"))
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string()
            .contains("existing Rust file"));
    }
}
