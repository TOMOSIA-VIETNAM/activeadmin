use activeadmin::{Resource, Station};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories, categories_resource, context, products_resource, App, PRODUCTS};

const SCRIPT: &str = r#"station.view('timeline', {
  render(el, rows, info) {
    el.dataset.timelinePage = String(info.page);
    for (const row of rows) {
      const link = document.createElement('a');
      link.href = info.href(row.id);
      link.textContent = row.name;
      el.append(link);
    }
    return () => {
      document.body.dataset.lastTimelineCleanup = String(info.page);
    };
  },
});"#;

pub fn station() -> Station {
    Station::new("Test")
        .locales(&["en", "vi"])
        .view_type("timeline", "Timeline")
        .view_type("missing", "Missing view")
        .script(SCRIPT)
        .resource(categories_resource())
        .resource(
            products_resource()
                .view_type("timeline")
                .view_type("missing")
                .default_view_type("timeline")
                .per_page(2),
        )
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn custom_views_are_exposed_only_on_enabled_resources() {
    let ctx = context().await;
    let app = App {
        router: station().mount(Router::new(), &ctx).unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert!(meta["resources"][0]["custom_views"].is_null());
    assert_eq!(
        meta["resources"][1]["custom_views"],
        json!({
            "items":[{"key":"timeline","label":"Timeline"},{"key":"missing","label":"Missing view"}],
            "default":"timeline",
        })
    );
    for name in ["Match First", "Unrelated", "Match Second", "Match Third"] {
        app.product(name, 7).await;
    }
    let (code, page) = app
        .get(&format!("{PRODUCTS}?view=timeline&q=Match&page=2"))
        .await;
    assert_eq!(code, StatusCode::OK, "{page}");
    assert_eq!(page["total"], 3);
    assert_eq!(page["page"], 2);
    assert_eq!(page["rows"].as_array().unwrap().len(), 1);
    assert_eq!(page["rows"][0]["name"], "Match First");
}

#[tokio::test]
async fn mount_rejects_invalid_custom_view_declarations() {
    let ctx = context().await;
    let register = || {
        Station::new("Test")
            .script(SCRIPT)
            .view_type("timeline", "Timeline")
    };
    for station in [
        Station::new("Test").view_type("timeline", "Timeline"),
        Station::new("Test")
            .script(SCRIPT)
            .view_type("table", "Table"),
        Station::new("Test")
            .script(SCRIPT)
            .view_type("bad/key", "Invalid"),
        Station::new("Test").script(SCRIPT).view_type("paid", " "),
        register().view_type("timeline", "Duplicate"),
        register().resource(products_resource().view_type("unknown")),
        register().resource(
            products_resource()
                .view_type("timeline")
                .view_type("timeline"),
        ),
        register().resource(products_resource().default_view_type("timeline")),
    ] {
        let result = station.mount(Router::new(), &ctx);
        assert!(result.unwrap_err().to_string().contains("view type"));
    }
}

#[tokio::test]
async fn split_view_is_opt_in_and_needs_no_custom_renderer() {
    let ctx = context().await;
    let app = App {
        router: Station::new("Test")
            .resource(categories_resource())
            .resource(
                products_resource()
                    .view_type("split")
                    .default_view_type("split"),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert!(meta["resources"][0].get("split_view").is_none());
    assert!(meta["resources"][1].get("custom_views").is_none());
    assert_eq!(
        meta["resources"][1]["split_view"],
        json!({ "default": true })
    );

    let app = App {
        router: Station::new("Test")
            .script(SCRIPT)
            .view_type("split", "Custom split")
            .resource(products_resource().view_type("split"))
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert!(meta["resources"][0].get("split_view").is_none());
    assert_eq!(
        meta["resources"][0]["custom_views"]["items"][0]["label"],
        "Custom split"
    );
}

#[tokio::test]
async fn mount_refuses_split_without_a_list_or_an_enabled_default() {
    let ctx = context().await;
    for (resource, message) in [
        (
            Resource::singleton::<categories::Entity, categories::ActiveModel>(
                "settings", "Settings",
            )
            .view_type("split"),
            "singleton",
        ),
        (
            products_resource().default_view_type("split"),
            "needs an enabled view",
        ),
        (
            products_resource().view_type("split").view_type("split"),
            "enabled twice",
        ),
    ] {
        let error = Station::new("Test")
            .resource(resource)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}
