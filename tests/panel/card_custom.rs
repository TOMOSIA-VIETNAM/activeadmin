use activeadmin::Mount;
use std::time::Duration;

use activeadmin::{ActiveAdmin, Card, Dashboard};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories_resource, context, page, App};

const SCRIPT: &str = r#"
activeadmin.card("map-card", {
  render(el, data, { locale, range }) {
    const address = document.createElement("p");
    address.textContent = locale === "vi" ? "Địa chỉ" : "Address";
    address.append(": " + data.address + " (" + range + ")");
    el.append(address);
    return () => {
      document.body.dataset.cardCleanups = +(document.body.dataset.cardCleanups || 0) + 1;
    };
  },
});
activeadmin.card("broken", {
  render(el) {
    el.textContent = "Partial output";
    throw new Error("Renderer failed");
  },
});
"#;
const FRONT: &str = "/admin/api/dashboard";
const NAMED: &str = "/admin/api/dashboards/stores";
static PERIODS: &[(&str, &str)] = &[("week", "Week"), ("month", "Month")];

fn custom(key: &str, label: &str) -> Card {
    Card::custom(key, label, |ctx| async move {
        Ok(json!({
            "address": "18 Market Street",
            "viewer": ctx.user_pid,
            "locale": ctx.locale,
            "range": ctx.range,
        }))
    })
}

pub(super) fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Shop")
        .open_by_default()
        .locales(&["en", "vi"])
        .script(SCRIPT)
        .card_ranges(PERIODS)
        .card(
            custom("map", "Store map")
                .component("map-card")
                .authorize(|_, pid| async move { pid == "admin" })
                .cache_for(Duration::from_secs(60))
                .refresh_button()
                .lazy(),
        )
        .card(custom("missing", "Missing map").component("missing"))
        .card(custom("broken", "Broken map").component("broken"))
        .dashboard(
            Dashboard::new("stores", "Stores")
                .ranges(PERIODS)
                .card(
                    Card::dashboard_value("map", "Store count", |_| async { Ok(42) })
                        .cache_for(Duration::from_secs(60)),
                )
                .card(custom("location", "Store map").component("map-card")),
        )
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn custom_cards_use_the_script_and_dashboard_loader() {
    let app = App {
        router: active_admin()
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, script) = page(&app, "/admin/custom.js").await;
    assert_eq!(status, StatusCode::OK);
    assert!(script.contains("card(key, component)"));
    assert!(script.contains(SCRIPT));

    let (status, dashboard) = app.get(FRONT).await;
    assert_eq!(status, StatusCode::OK);
    let pending = &dashboard["cards"][0];
    assert_eq!(pending["pending"], true);
    assert_eq!(pending["wide"], true);
    assert_eq!(pending["range"], "week");
    assert!(pending.get("data").is_none());

    for method in ["GET", "POST"] {
        let (status, loaded) = app
            .send(
                method,
                &format!("{FRONT}/map?range=month"),
                Some("admin"),
                None,
                Some("vi"),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            loaded["data"],
            json!({"custom": {"component": "map-card", "value": {
                "address": "18 Market Street", "viewer": "admin", "locale": "vi", "range": "month"
            }}})
        );
    }

    let (status, named) = app
        .send(
            "GET",
            &format!("{NAMED}?range=month"),
            Some("admin"),
            None,
            Some("vi"),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(named["cards"][0]["data"]["value"], 42);
    assert_eq!(
        named["cards"][1]["data"]["custom"]["value"]["range"],
        "month"
    );

    let (status, denied) = app.send("GET", FRONT, Some("other"), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(denied["cards"].as_array().unwrap().len(), 2);
    assert_eq!(
        app.send("GET", &format!("{FRONT}/map"), Some("other"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    for (locale, message) in [
        ("en", "This custom card could not be displayed."),
        ("vi", "Không thể hiển thị thẻ tùy chỉnh này."),
    ] {
        let (status, catalog) = app
            .send(
                "GET",
                "/admin/api/locale",
                Some("admin"),
                None,
                Some(locale),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            catalog["messages"]["dashboard.custom_card_unavailable"],
            message
        );
    }
}

#[tokio::test]
async fn invalid_custom_card_declarations_fail_at_mount() {
    let ctx = context().await;
    for (active_admin, reason) in [
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .card(custom("map", "Map")),
            "`component` key",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script(SCRIPT)
                .card(custom("map", "Map").component("maps/one")),
            "`component` key",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script(SCRIPT)
                .card(custom("maps/one", "Map").component("map-card")),
            "a custom card needs a key",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script(SCRIPT)
                .card(custom("map", " ").component("map-card")),
            "and a label",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script(" ")
                .dashboard(
                    Dashboard::new("stores", "Stores")
                        .card(custom("map", "Map").component("map-card")),
                ),
            "ActiveAdmin::script",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script(SCRIPT)
                .card(Card::value("map", "Map", |_| async { Ok(1) }).component("map-card")),
            "only a custom card uses",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script(SCRIPT)
                .resource(categories_resource().card(custom("map", "Map").component("map-card"))),
            "a resource card needs",
        ),
    ] {
        let result = active_admin.mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}
