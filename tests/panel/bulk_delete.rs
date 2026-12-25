//! Deleting many records at once.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, Schema};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, app_with, categories_resource, context, item, products_resource, App,
    CATEGORIES, PRODUCTS,
};

fn url(resource: &str) -> String {
    format!("{resource}/bulk-delete")
}

/// Create products with these names and return their ids.
async fn made(app: &App, names: &[&str]) -> Vec<Value> {
    let mut ids = Vec::new();
    for name in names {
        let (status, row) = app.post(PRODUCTS, item(name, "draft")).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        ids.push(row["id"].clone());
    }
    ids
}

async fn left(app: &App) -> Value {
    app.get(PRODUCTS).await.1["total"].clone()
}

#[tokio::test]
async fn deletes_the_selected_records_and_no_others() {
    let ctx = context().await;
    let history = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity);
    ctx.db.execute(&history).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let ids = made(&app, &["Mouse", "Keyboard", "Cable"]).await;

    let (status, body) = app
        .post(&url(PRODUCTS), json!({ "ids": [ids[0], ids[1], ids[1]] }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "deleted": 2, "failed": [] }));
    assert_eq!(left(&app).await, 1);
    // Each is noted as if deleted by itself.
    let noted = admin_changes::Entity::find().all(&ctx.db).await.unwrap();
    assert_eq!(noted.iter().filter(|c| c.action == "delete").count(), 2);
}

#[tokio::test]
async fn keeps_what_it_cannot_delete_and_says_why() {
    let resource =
        products_resource().authorize_record(|_, _, _, p| async move { p["name"] != "Kept" });
    let app = app_with(resource).await;
    let ids = made(&app, &["Mouse", "Kept"]).await;

    let (status, body) = app
        .post(&url(PRODUCTS), json!({ "ids": [ids[0], ids[1], 999] }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["deleted"], 1);
    let failed: Vec<&Value> = body["failed"].as_array().unwrap().iter().collect();
    assert_eq!(failed.len(), 2, "{body}");
    assert!(failed.iter().all(|f| f["message"].is_string()), "{body}");
    assert_eq!(left(&app).await, 1);

    // A category still in use stays too.
    let (_, category) = app.post(CATEGORIES, json!({ "name": "Mice" })).await;
    let mut product = item("Held", "draft");
    product["category_id"] = category["id"].clone();
    app.post(PRODUCTS, product).await;
    let (_, body) = app
        .post(&url(CATEGORIES), json!({ "ids": [category["id"]] }))
        .await;
    assert_eq!(body["deleted"], 0, "{body}");
    assert_eq!(body["failed"].as_array().unwrap().len(), 1, "{body}");
}

#[tokio::test]
async fn needs_the_delete_permission_and_a_selection() {
    let ctx = context().await;
    let resource = products_resource()
        .authorize(|_, pid, action| async move { pid == "admin" || action != Action::Delete });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let ids = made(&app, &["Mouse"]).await;

    let (status, _) = app
        .staff("POST", &url(PRODUCTS), Some(json!({ "ids": [ids[0]] })))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = app.post(&url(PRODUCTS), json!({ "ids": [] })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let too_many: Vec<u32> = (1..=501).collect();
    let (status, _) = app.post(&url(PRODUCTS), json!({ "ids": too_many })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(left(&app).await, 1);
}
