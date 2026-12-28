use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use activeadmin::{ActiveAdmin, Field, Panel, Resource, Rows, Tab};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{context, products, App, PRODUCTS};

fn resource(calls: Arc<AtomicUsize>) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::text("status"))
        .panel_with(
            Panel::new("Pricing")
                .description("Before tax")
                .fields([Field::number("price")]),
        )
        .tab(
            "Overview",
            [Field::computed("overview", |_| "Overview text".into())],
        )
        .tab_with(
            Tab::new("Details")
                .key("details")
                .description("Read more")
                .badge(|row| row["price"].as_u64().unwrap())
                .visible_when(|row| row["status"] == "published")
                .lazy()
                .fields([
                    Field::textarea("description"),
                    Field::computed("slow", move |row| {
                        calls.fetch_add(1, Ordering::SeqCst);
                        row["description"].clone()
                    }),
                ]),
        )
        .tab_with(
            Tab::new("Private")
                .manual()
                .visible_if(|_, pid| async move { pid == "admin" })
                .fields([Field::number("category_id")]),
        )
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(products::Column::Name.ne("Restricted"))
                    .into()
            }
        })
        .section_nav()
}

#[tokio::test]
async fn detail_tabs_fetch_their_own_fields_and_recheck_visibility() {
    let ctx = context().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let router = ActiveAdmin::new("Shop")
        .open_by_default()
        .locales(&["en", "vi"])
        .authorize(|_, _| async { true })
        .resource(resource(calls.clone()))
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };

    let make =
        |name, status| json!({"name":name,"status":status,"price":42,"description":"Long text"});
    let (status, published) = app.post(PRODUCTS, make("Guide", "published")).await;
    assert_eq!(status, StatusCode::CREATED, "{published}");
    let (status, draft) = app.post(PRODUCTS, make("Draft", "draft")).await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    let (status, restricted) = app.post(PRODUCTS, make("Restricted", "published")).await;
    assert_eq!(status, StatusCode::CREATED, "{restricted}");
    let url = |row: &serde_json::Value| format!("{PRODUCTS}/{}", row["id"]);
    let record = url(&published);

    calls.store(0, Ordering::SeqCst);
    let (status, first) = app.get(&format!("{record}?defer_tabs=1")).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["price"], 42);
    assert_eq!(first["overview"], "Overview text");
    assert_eq!(first["_sections"]["2"]["badge"], 42);
    assert!(first.get("description").is_none() && first.get("category_id").is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let (status, detail) = app.get(&format!("{record}/tabs/2")).await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(
        detail,
        json!({"id": published["id"], "description":"Long text","slow":"Long text"})
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let (status, manual) = app.get(&format!("{record}/tabs/3")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(manual, json!({"id": published["id"], "category_id":null}));

    let (status, full) = app.get(&record).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(full["description"], "Long text");
    assert_eq!(full["slow"], "Long text");
    let (_, hidden) = app.get(&format!("{}?defer_tabs=1", url(&draft))).await;
    assert_eq!(hidden["_sections"]["2"], json!({"hidden":true}));
    for (endpoint, user) in [
        (format!("{}/tabs/2", url(&draft)), "admin"),
        (format!("{}/tabs/2", url(&restricted)), "staff"),
        (format!("{record}/tabs/3"), "staff"),
        (format!("{record}/tabs/1"), "admin"),
    ] {
        assert_eq!(
            app.send("GET", &endpoint, Some(user), None, None).await.0,
            StatusCode::NOT_FOUND
        );
    }

    let (_, meta) = app.get("/admin/api/meta").await;
    let sections = &meta["resources"][0]["sections"];
    assert_eq!(sections[0]["description"], "Before tax");
    assert_eq!(sections[2]["key"], "details");
    assert_eq!(sections[2]["loading"], "lazy");
    assert_eq!(sections[3]["loading"], "manual");
    let (_, guest_meta) = app
        .send("GET", "/admin/api/meta", Some("staff"), None, None)
        .await;
    assert!(guest_meta["resources"][0]["sections"][3].is_null());
    for (locale, label) in [("en", "Load tab"), ("vi", "Tải thẻ")] {
        let (_, catalog) = app
            .send("GET", "/admin/api/locale", None, None, Some(locale))
            .await;
        assert_eq!(catalog["messages"]["record_tabs.load"], label);
    }
}

#[tokio::test]
async fn bad_configured_sections_fail_at_mount() {
    let ctx = context().await;
    for (configured, message) in [
        (
            super::support::categories_resource().tab_with(Tab::new("Empty")),
            "needs a label and at least one field",
        ),
        (
            super::support::categories_resource().tab_with(
                Tab::new("Invalid")
                    .key("3 invalid")
                    .fields([Field::computed("a", |_| "A".into())]),
            ),
            "invalid tab key",
        ),
        (
            super::support::categories_resource()
                .tab_with(
                    Tab::new("First")
                        .key("same")
                        .fields([Field::computed("a", |_| "A".into())]),
                )
                .tab_with(
                    Tab::new("Second")
                        .key("same")
                        .fields([Field::computed("b", |_| "B".into())]),
                ),
            "is used twice",
        ),
    ] {
        let result = ActiveAdmin::new("Shop")
            .open_by_default()
            .resource(configured)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(message)),
            "{result:?}"
        );
    }
}
