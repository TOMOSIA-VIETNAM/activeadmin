use axum::{http::StatusCode, Router};
use serde_json::json;
use stationmaster::{Hotkeys, MenuBar, MenuTarget, Station};

use crate::support::{context, App};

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
        let router = Station::new("Shop")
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
        let result = Station::new("Shop")
            .hotkeys(hotkeys)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(e) if e.to_string().contains(error)),
            "{result:?}"
        );
    }
    let conflicting = Station::new("Shop")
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
