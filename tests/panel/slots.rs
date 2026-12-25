//! Content the app draws beside a resource's own pages.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Resource, Slot};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories, categories_resource, context, page, products_resource, App};

const SCRIPT: &str = "activeadmin.slot('chart', { render() {} });";

fn charted() -> Resource {
    categories_resource()
        .slot(Slot::ShowAfterFields, "chart")
        .slot(Slot::IndexBefore, "chart")
        .slot(Slot::FormBeforeFields, "note")
}

#[tokio::test]
async fn a_slot_is_named_in_the_resource_and_the_script_can_register_it() {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(charted())
            .script(SCRIPT)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };

    let categories = &app.get("/admin/api/meta").await.1["resources"][0];
    assert_eq!(
        categories["slots"],
        json!([
            { "place": "show_after_fields", "key": "chart" },
            { "place": "index_before", "key": "chart" },
            { "place": "form_before_fields", "key": "note" },
        ])
    );

    let (status, script) = page(&app, "/admin/custom.js").await;
    assert_eq!(status, StatusCode::OK);
    assert!(script.contains("slot(key, slot)"), "{script}");
    assert!(script.contains(SCRIPT), "{script}");

    let (_, english) = app
        .send("GET", "/admin/api/locale", None, None, Some("en"))
        .await;
    let (_, vietnamese) = app
        .send("GET", "/admin/api/locale", None, None, Some("vi"))
        .await;
    assert_eq!(
        english["messages"]["errors.slot_failed"],
        "Couldn't draw this"
    );
    assert_eq!(
        vietnamese["messages"]["errors.slot_failed"],
        "Không vẽ được phần này"
    );
}

#[tokio::test]
async fn refuses_slots_that_cant_work() {
    let ctx = context().await;
    let cases = [
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .resource(categories_resource().slot(Slot::ShowAfterFields, "chart")),
            "has nothing to draw it",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .script(SCRIPT)
                .resource(categories_resource().slot(Slot::ShowAfterFields, "a chart")),
            "needs a key of letters, digits, `-` and `_`",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .script(SCRIPT)
                .resource(categories_resource().slot(Slot::IndexBefore, "")),
            "needs a key of letters, digits, `-` and `_`",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .script(SCRIPT)
                .resource(
                    categories_resource()
                        .slot(Slot::ShowAfterFields, "chart")
                        .slot(Slot::ShowAfterFields, "chart"),
                ),
            "slot `chart` is added twice",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .script(SCRIPT)
                .resource(
                    Resource::singleton::<categories::Entity, categories::ActiveModel>(
                        "settings", "Settings",
                    )
                    .field(activeadmin::Field::text("name"))
                    .slot(Slot::IndexAfter, "chart"),
                ),
            "is for a list, and this resource is a singleton",
        ),
    ];
    for (active_admin, expected) in cases {
        let error = active_admin
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }

    // The same script may draw on two resources, and twice on one resource
    // when the places differ.
    let shared = ActiveAdmin::new("Test")
        .open_by_default()
        .script(SCRIPT)
        .resource(categories_resource().slot(Slot::ShowBeforeFields, "chart"))
        .resource(products_resource().slot(Slot::IndexAfter, "chart"))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx);
    assert!(shared.is_ok(), "{shared:?}");
}
