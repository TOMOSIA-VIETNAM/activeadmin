//! What the menu lists.

use axum::{http::StatusCode, Router};
use stationmaster::Station;

use crate::support::{app_with, categories_resource, context, products_resource, PRODUCTS};

#[tokio::test]
async fn a_hidden_resource_still_works() {
    let app = app_with(products_resource().hide_from_menu()).await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["in_menu"], false, "{meta}");
    assert_eq!(meta["resources"][1]["in_menu"], true, "{meta}");
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
}

#[tokio::test]
async fn refuses_a_menu_group_for_what_is_not_in_the_menu() {
    let ctx = context().await;
    let refused = Station::new("Test")
        .resource(products_resource().group("Shop").hide_from_menu())
        .resource(categories_resource())
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(refused.contains("hidden from the menu"), "{refused}");
}
