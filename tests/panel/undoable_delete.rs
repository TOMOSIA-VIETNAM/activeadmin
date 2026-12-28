//! A delete the panel holds back for a few seconds, so it can be undone.

use activeadmin::ActiveAdmin;
use activeadmin::Mount;
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, products_resource, PRODUCTS};

#[tokio::test]
async fn the_panel_is_told_how_long_a_delete_may_be_undone() {
    for (resource, seconds) in [
        (products_resource(), json!(null)),
        (products_resource().undoable_delete(), json!(8)),
        (products_resource().undoable_delete_for(20), json!(20)),
    ] {
        let app = app_with(resource).await;
        let meta = app.get("/admin/api/meta").await.1;
        let products = meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "products")
            .unwrap();
        assert_eq!(products["undo_seconds"], seconds, "{products}");
    }
}

#[tokio::test]
async fn the_api_still_deletes_at_once() {
    let app = app_with(products_resource().undoable_delete()).await;
    let (_, product) = app
        .post(
            PRODUCTS,
            json!({ "name": "A", "price": 1, "status": "draft" }),
        )
        .await;
    let url = format!("{PRODUCTS}/{}", product["id"]);
    let (status, _) = app.delete(&url).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(app.get(&url).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_a_wait_that_makes_no_sense() {
    let ctx = context().await;
    for seconds in [0, 61, 3600] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().undoable_delete_for(seconds))
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains("undoable_delete_for"), "{seconds}: {error}");
    }
    for seconds in [1, 60] {
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().undoable_delete_for(seconds))
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx);
        assert!(mounted.is_ok(), "{seconds}");
    }
}
