//! How dates and times are written, and where the panel opens.

use activeadmin::ActiveAdmin;
use activeadmin::Mount;
use axum::Router;
use sea_orm::ConnectionTrait;

use crate::support::{categories_resource, context, csv, products_resource, App};

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().exportable())
        .resource(categories_resource())
        .authorize(|_, _| async { true })
}

async fn app_of(active_admin: ActiveAdmin) -> (App, sea_orm::DatabaseConnection) {
    let ctx = context().await;
    let db = ctx.db.clone();
    let app = App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    };
    (app, db)
}

async fn exported_with(active_admin: ActiveAdmin) -> String {
    let (app, db) = app_of(active_admin).await;
    let category = crate::support::category(&app, "Tools").await;
    app.product("Mouse", 5).await;
    db.execute_unprepared(&format!(
        "UPDATE products SET created_at = '2026-01-31 17:00:00', category_id = {category}"
    ))
    .await
    .unwrap();
    csv(&app, "").await.1
}

#[tokio::test]
async fn the_csv_keeps_the_stored_time_unless_told_otherwise() {
    let file = exported_with(active_admin()).await;
    assert!(file.contains("2026-01-31T17:00:00"), "{file}");
}

#[tokio::test]
async fn the_csv_is_written_in_the_zone_and_format_asked_for() {
    let file = exported_with(
        active_admin()
            .timezone("Asia/Ho_Chi_Minh")
            .date_time_format("%d/%m/%Y %H:%M"),
    )
    .await;
    assert!(file.contains("01/02/2026 00:00"), "{file}");
}

#[tokio::test]
async fn a_zone_alone_writes_year_first() {
    let file = exported_with(active_admin().timezone("America/New_York")).await;
    assert!(file.contains("2026-01-31 12:00:00"), "{file}");
}

#[tokio::test]
async fn the_interface_is_told_what_to_write() {
    let (app, _) = app_of(
        active_admin()
            .timezone("Asia/Ho_Chi_Minh")
            .date_format("%d/%m/%Y")
            .home("categories"),
    )
    .await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["display"]["timezone"], "Asia/Ho_Chi_Minh");
    assert_eq!(meta["display"]["date_format"], "%d/%m/%Y");
    assert_eq!(meta["display"]["date_time_format"], serde_json::Value::Null);
    assert_eq!(meta["home"], "categories");

    let (plain, _) = app_of(active_admin()).await;
    let meta = plain.get("/admin/api/meta").await.1;
    assert_eq!(meta["display"]["timezone"], serde_json::Value::Null);
    assert_eq!(meta["home"], serde_json::Value::Null);
}

async fn refused(active_admin: ActiveAdmin, word: &str) {
    let ctx = context().await;
    let error = active_admin
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(error.contains(word), "{error}");
}

#[tokio::test]
async fn refuses_what_it_cannot_write() {
    refused(active_admin().timezone("Mars/Olympus"), "timezone").await;
    refused(active_admin().date_format("%B %d"), "date_format").await;
    refused(active_admin().date_time_format(""), "date_time_format").await;
    refused(active_admin().home("nothing"), "home").await;
}
