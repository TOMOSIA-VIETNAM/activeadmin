use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Hotkeys, Menu, MenuBar, MenuTarget, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories_resource, context, products, products_resource, App};

#[tokio::test]
async fn mount_serves_defaults_and_overrides_for_the_page() {
    let ctx = context().await;
    for (hotkeys, enabled, badges, create, save, search) in [
        (
            Hotkeys::new(),
            true,
            true,
            json!("n"),
            json!("Mod+Enter"),
            json!("/"),
        ),
        (
            Hotkeys::new()
                .bind("create", Some("Shift+n"))
                .bind("search", None)
                .bind("save", Some("Alt+Enter"))
                .badges(false)
                .enabled(false),
            false,
            false,
            json!("Shift+n"),
            json!("Alt+Enter"),
            json!(null),
        ),
    ] {
        let router = ActiveAdmin::new("Shop")
            .open_by_default()
            .locales(&["en", "vi"])
            .hotkeys(hotkeys)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap();
        let app = App { router };
        let (status, meta) = app.get("/admin/api/meta").await;
        assert_eq!(status, StatusCode::OK);
        let config = &meta["hotkeys"];
        assert_eq!(config["enabled"], enabled);
        assert_eq!(config["badges"], badges);
        assert_eq!(config["bindings"]["create"], create);
        assert_eq!(config["bindings"]["save"], save);
        assert_eq!(config["bindings"]["search"], search);
        for (locale, message) in [("en", "Keyboard shortcuts"), ("vi", "Phím tắt")] {
            let (_, catalog) = app
                .send("GET", "/admin/api/locale", None, None, Some(locale))
                .await;
            assert_eq!(catalog["messages"]["hotkeys.help"], message);
        }
    }
}

#[tokio::test]
async fn bad_shortcuts_fail_at_mount() {
    let ctx = context().await;
    for (hotkeys, error) in [
        (
            Hotkeys::new().bind("unknown", None),
            "unknown shortcut action",
        ),
        (
            Hotkeys::new().bind("save", Some("Enter")),
            "invalid shortcut",
        ),
        (
            Hotkeys::new().bind("help", Some("Shift+/")),
            "invalid shortcut",
        ),
        (Hotkeys::new().bind("create", Some("e")), "is used twice"),
    ] {
        let result = ActiveAdmin::new("Shop")
            .open_by_default()
            .hotkeys(hotkeys)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(e) if e.to_string().contains(error)),
            "{result:?}"
        );
    }
    let conflicting = ActiveAdmin::new("Shop")
        .open_by_default()
        .header_menu(
            MenuBar::new()
                .link("Shop", "/admin", MenuTarget::Here)
                .hotkey("n p"),
        )
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&conflicting, Err(e) if e.to_string().contains("conflicts with a menu hotkey")),
        "{conflicting:?}"
    );
}

#[tokio::test]
async fn resource_identity_uses_the_same_permissions_and_locales_as_the_menu() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Shop")
        .open_by_default()
        .locales(&["en", "vi"])
        .authorize(|_, _| async { true })
        .resource(
            products_resource()
                .color("#16a34a")
                .hotkey("g p")
                .authorize(|_, pid, _| async move { pid == "admin" }),
        )
        .resource(categories_resource())
        .menu(Menu::new().section("Shop", |section| {
            section.resource("products").resource("categories")
        }))
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (status, admin) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    let resources = admin["resources"].as_array().unwrap();
    let product = resources.iter().find(|r| r["name"] == "products").unwrap();
    assert_eq!(product["color"], "#16a34a");
    assert_eq!(product["hotkey"], "g p");
    assert_eq!(admin["menu"][0]["items"][0]["resource"], "products");
    let (status, guest) = app
        .send("GET", "/admin/api/meta", Some("guest"), None, None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(guest["resources"].as_array().unwrap().len(), 1);
    assert_eq!(guest["resources"][0]["name"], "categories");
    assert_eq!(
        guest["menu"][0]["items"],
        json!([{"resource":"categories"}])
    );
    for (locale, message) in [("en", "Open %{resource}"), ("vi", "Mở %{resource}")] {
        let (status, catalog) = app
            .send("GET", "/admin/api/locale", None, None, Some(locale))
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(catalog["messages"]["hotkeys.open_resource"], message);
    }
}

#[tokio::test]
async fn invalid_resource_identity_and_ambiguous_sequences_fail_at_mount() {
    let ctx = context().await;
    for (panel, message) in [
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .resource(products_resource().color("#bad")),
            "color needs a six-digit hex value",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .resource(products_resource().hotkey("g  p")),
            "needs one to three letters or digits",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .resource(products_resource().hotkey("n p")),
            "conflicts with a menu hotkey",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .resource(products_resource().hotkey("g p"))
                .resource(categories_resource().hotkey("g p")),
            "is used twice",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .resource(products_resource().hotkey("g p"))
                .header_menu(
                    MenuBar::new()
                        .link("Home", "/", MenuTarget::Here)
                        .hotkey("g"),
                ),
            "share a prefix",
        ),
        (
            ActiveAdmin::new("Shop").open_by_default().resource(
                Resource::singleton::<products::Entity, products::ActiveModel>(
                    "settings", "Settings",
                )
                .hotkey("g s"),
            ),
            "a resource hotkey needs a list",
        ),
    ] {
        let result = panel.mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(e) if e.to_string().contains(message)),
            "{result:?}"
        );
    }
}
