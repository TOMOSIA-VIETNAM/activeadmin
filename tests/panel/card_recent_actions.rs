use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use activeadmin::{Action, ActiveAdmin, Card, CustomAction, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    admin_changes, categories_resource, context, products, products_resource, App, CATEGORIES,
    PRODUCTS,
};

const DASHBOARD: &str = "/admin/api/dashboard";

#[tokio::test]
async fn recent_actions_follow_viewer_record_and_resource_permissions() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let include_expensive = Arc::new(AtomicBool::new(true));
    let show_categories = Arc::new(AtomicBool::new(true));
    let allow_expensive = include_expensive.clone();
    let allow_categories = show_categories.clone();
    let products = products_resource()
        .title("name")
        .rows(move |_, pid| {
            let allowed = pid != "staff" || allow_expensive.load(Ordering::SeqCst);
            async move {
                if allowed {
                    Rows::All
                } else {
                    Condition::all().add(products::Column::Price.lt(100)).into()
                }
            }
        })
        .action(CustomAction::new("publish", "Publish", |_, _| async {
            Ok("Done".to_string())
        }));
    let categories = categories_resource().authorize(move |_, _, action| {
        let allowed = action != Action::Read || allow_categories.load(Ordering::SeqCst);
        async move { allowed }
    });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(products)
            .resource(categories)
            .card(Card::recent_actions())
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let staff_product = |name: &'static str, price| {
        app.staff(
            "POST",
            PRODUCTS,
            Some(json!({"name": name, "price": price, "status": "draft"})),
        )
    };
    let (status, mine) = staff_product("My product", 1).await;
    assert_eq!(status, StatusCode::CREATED, "{mine}");
    staff_product("Expensive", 150).await;
    let (_, removed) = staff_product("Removed", 3).await;
    app.staff("DELETE", &format!("{PRODUCTS}/{}", removed["id"]), None)
        .await;
    app.staff("POST", CATEGORIES, Some(json!({"name": "Secret category"})))
        .await;
    app.product("Another user's product", 5).await;
    let (status, result) = app
        .staff(
            "POST",
            &format!("{PRODUCTS}/actions/publish"),
            Some(json!({ "ids": [mine["id"]] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{result}");

    let (_, dashboard) = app.staff("GET", DASHBOARD, None).await;
    let items = dashboard["cards"][0]["data"]["recent_actions"]
        .as_array()
        .unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["action"], "action");
    assert_eq!(items[0]["label"], "Publish");
    assert_eq!(items[0]["record"], mine["id"]);
    assert_eq!(items[0]["title"], "My product");
    assert!(items[0]["at"].is_string());
    assert!(items[0].get("changes").is_none());
    assert!(!dashboard.to_string().contains("Removed"));
    assert!(!dashboard.to_string().contains("Another user's product"));

    include_expensive.store(false, Ordering::SeqCst);
    show_categories.store(false, Ordering::SeqCst);
    for (locale, label, empty) in [
        ("en", "My recent actions", "No recent actions."),
        (
            "vi",
            "Thao tác gần đây của tôi",
            "Chưa có thao tác gần đây.",
        ),
    ] {
        let (status, dashboard) = app
            .send("GET", DASHBOARD, Some("staff"), None, Some(locale))
            .await;
        assert_eq!(status, StatusCode::OK);
        let card = &dashboard["cards"][0];
        assert_eq!(card["label"], label);
        assert_eq!(card["data"]["empty"], empty);
        let items = card["data"]["recent_actions"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert!(items
            .iter()
            .all(|item| item["record"] == mine["id"] && item["resource"] == "products"));
    }

    for price in 2..14 {
        let (status, row) = app
            .staff(
                "PATCH",
                &format!("{PRODUCTS}/{}", mine["id"]),
                Some(json!({"price": price})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{row}");
    }
    let (_, dashboard) = app.staff("GET", DASHBOARD, None).await;
    let items = dashboard["cards"][0]["data"]["recent_actions"]
        .as_array()
        .unwrap();
    assert_eq!(items.len(), 10);
    assert!(items.iter().all(|item| item["action"] == "update"));
    assert!(items
        .windows(2)
        .all(|pair| pair[0]["key"].as_i64() > pair[1]["key"].as_i64()));

    let (_, dashboard) = app.as_user("new-user", "GET", DASHBOARD, None).await;
    assert_eq!(dashboard["cards"][0]["data"]["recent_actions"], json!([]));
    assert_eq!(
        app.send("GET", DASHBOARD, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn recent_actions_requires_history_at_mount() {
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .card(Card::recent_actions())
        .mount(Router::new(), &context().await);
    assert!(
        matches!(result, Err(error) if error.to_string().contains("needs `ActiveAdmin::history`"))
    );
}

#[tokio::test]
async fn recent_actions_cannot_cache_record_access() {
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .card(Card::recent_actions().cache_for(Duration::from_secs(30)))
        .mount(Router::new(), &context().await);
    assert!(matches!(result, Err(error) if error.to_string().contains("cannot use `cache_for`")));
}
