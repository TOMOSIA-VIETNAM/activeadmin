use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Csp, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use loco_rs::config::{LocalStorageConfig, StorageConfig};
use serde_json::json;

use crate::support::{admin_changes, categories, categories_resource, context, products, App};

const STATUS: &str = "/admin/api/status";
const META: &str = "/admin/api/meta";

#[tokio::test]
async fn status_page_and_menu_require_the_maintainer_rule() {
    let products = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::file("description"));
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(products)
            .resource(categories_resource().rows(|_, _| async { Rows::None }))
            .resource(
                Resource::new::<categories::Entity, categories::ActiveModel>("private", "Private")
                    .field(Field::rich_text("name").pictures())
                    .authorize(|_, _, action| async move { action != Action::Read }),
            )
            .authorize(|_, pid| async move { pid != "banned" })
            .status_page(|_, pid| async move { matches!(pid.as_str(), "admin" | "banned") })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (_, meta) = app.get(META).await;
    assert_eq!(meta["status_page"], true);
    let (_, meta) = app.staff("GET", META, None).await;
    assert_eq!(meta["status_page"], false);
    assert_eq!(
        app.staff("GET", STATUS, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.as_user("banned", "GET", STATUS, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("GET", STATUS, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );

    for lang in ["en", "vi"] {
        let (_, catalog) = app
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        let (status, config) = app
            .send("GET", STATUS, Some("admin"), None, Some(lang))
            .await;
        assert_eq!(status, StatusCode::OK, "{config}");
        assert_eq!(config["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(
            config["resources"],
            json!([{"key": "products", "label": "Products"}])
        );
        assert_eq!(config["storage"], "default");
        assert_eq!(config["history"], false);
        assert_eq!(
            config["security"],
            json!({
                "explicit_authorization": false,
                "panel_csp": false,
                "public_pictures": false
            })
        );
        let messages = &catalog["messages"];
        assert!(messages["configuration.title"].is_string());
        assert_eq!(
            config["warnings"],
            json!([
                messages["configuration.storage_default_warning"],
                messages["configuration.history_warning"],
                // Only the one without a rule, and none this viewer can't read.
                messages["configuration.open_resources_warning"]
                    .as_str()
                    .unwrap()
                    .replace("%{resources}", "Products")
            ])
        );
    }
    let (_, headers, _) = app.raw("GET", STATUS, "admin", Vec::new()).await;
    assert_eq!(headers["cache-control"], "private, no-store");
}

#[tokio::test]
async fn security_overview_respects_picture_field_visibility() {
    let products = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .authorize(|_, _, _| async { true })
        .field(
            Field::rich_text("description")
                .pictures()
                .visible_if(|_, pid| async move { pid == "admin" }),
        );
    let app = App {
        router: ActiveAdmin::new("Test")
            .authorize(|_, _| async { true })
            .status_page(|_, _| async { true })
            .csp(Csp::strict())
            .resource(products)
            .mount(Router::new(), &context().await)
            .unwrap(),
    };

    for (pid, public_pictures) in [("admin", true), ("staff", false)] {
        let (status, config) = app.as_user(pid, "GET", STATUS, None).await;
        assert_eq!(status, StatusCode::OK, "{config}");
        assert_eq!(config["resources"][0]["key"], "products");
        assert_eq!(
            config["security"],
            json!({
                "explicit_authorization": true,
                "panel_csp": true,
                "public_pictures": public_pictures,
            })
        );
    }
}

#[tokio::test]
async fn configuration_snapshot_omits_storage_paths_and_needs_no_history_reads() {
    let mut ctx = context().await;
    ctx.config.storage = StorageConfig::Local(LocalStorageConfig {
        path: Some("/private/path".into()),
    });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .authorize(|_, _| async { true })
            .status_page(|_, _| async { true })
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            // The test does not create the history table: the status page reports setup.
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, config) = app.get(STATUS).await;
    assert_eq!(status, StatusCode::OK, "{config}");
    assert_eq!(config["storage"], "local");
    assert_eq!(config["history"], true);
    assert_eq!(config["warnings"], json!([]));
    assert!(!config.to_string().contains("/private/path"));
}

#[tokio::test]
async fn status_page_rejects_a_conflicting_resource_only_when_enabled() {
    let resource = Resource::new::<categories::Entity, categories::ActiveModel>("status", "Orders")
        .field(Field::text("name"));
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource.clone())
        .status_page(|_, _| async { true });
    let found = active_admin.mount(Router::new(), &ctx);
    assert!(
        matches!(found, Err(error) if error.to_string().contains("conflicts with `ActiveAdmin::status_page`"))
    );

    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    assert_eq!(app.get(STATUS).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.get("/admin/api/resources/status").await.0,
        StatusCode::OK
    );
}
