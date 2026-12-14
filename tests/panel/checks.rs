//! Rules about a record as a whole.

use axum::http::StatusCode;
use serde_json::json;
use stationmaster::Resource;

use crate::support::{app_with, item, products_resource, App, PRODUCTS};

/// Published products cost at least 10, and `Taken` is refused by the hook.
fn ruled() -> Resource {
    products_resource()
        .validate(|product, errors| {
            if product["status"] == "published" && product["price"].as_i64() < Some(10) {
                errors.add("price", "%{field} is too low to publish");
                errors.add("status", "Raise the price first");
            }
        })
        .before_save(|mut saving| async move {
            if saving.values.get("name") == Some(&json!("Taken")) {
                saving.refuse("name", "That one's taken");
            }
            Ok(saving)
        })
        .bulk_editable(&["status"])
}

async fn total(app: &App) -> serde_json::Value {
    app.get(PRODUCTS).await.1["total"].clone()
}

#[tokio::test]
async fn says_what_is_wrong_under_each_field() {
    let app = app_with(ruled()).await;
    let (status, body) = app.post(PRODUCTS, item("Mouse", "published")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"]["price"], "Price is too low to publish");
    assert_eq!(body["errors"]["status"], "Raise the price first");

    let (status, body) = app.post(PRODUCTS, item("Taken", "draft")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"]["name"], "That one's taken");
    assert_eq!(total(&app).await, 0);
}

#[tokio::test]
async fn an_edit_is_judged_with_what_the_record_already_holds() {
    let app = app_with(ruled()).await;
    let (_, made) = app.post(PRODUCTS, item("Mouse", "draft")).await;
    let url = format!("{PRODUCTS}/{}", made["id"]);

    // Only the status is sent; the price it clashes with is stored.
    let publish = json!({ "status": "published" });
    let (status, body) = app.patch(&url, publish.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (_, bulk) = app
        .post(
            &format!("{PRODUCTS}/bulk"),
            json!({ "ids": [made["id"]], "changes": publish }),
        )
        .await;
    assert_eq!(bulk["saved"], 0, "{bulk}");

    let (status, body) = app.patch(&url, json!({ "name": "Taken" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    let (status, body) = app
        .patch(&url, json!({ "price": 10, "status": "published" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["name"], "Mouse");
}
