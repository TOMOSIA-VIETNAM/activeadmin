//! Fields locked or left out depending on the record.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{app_with, category, context, item, page, products, App, PRODUCTS};

/// `name` is set once, a published product's `price` stays, and `status` is
/// only worth showing when published.
fn guarded() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").readonly_on_edit())
        .field(
            Field::number("price")
                .readonly_when(|p| p["status"] == "published")
                .inline_editable(),
        )
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                .visible_when(|p| p["status"] == "published"),
        )
        .field(Field::text("description").hide_if_blank())
        .bulk_editable(&["price"])
}

async fn made(app: &App, status: &str) -> (Value, String) {
    let (code, row) = app.post(PRODUCTS, item("Mouse", status)).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    let url = format!("{PRODUCTS}/{}", row["id"]);
    (row, url)
}

#[tokio::test]
async fn each_record_says_what_is_locked_and_left_out() {
    let app = app_with(guarded()).await;
    let (_, draft) = made(&app, "draft").await;
    let (_, published) = made(&app, "published").await;

    let row = app.get(&draft).await.1;
    assert_eq!(row["_locked"], json!(["name"]), "{row}");
    assert_eq!(row["_hidden"], json!(["status"]), "{row}");
    assert_eq!(row["_blank"], json!(["description"]), "{row}");
    // Leaving it off the page keeps nothing secret.
    assert_eq!(row["status"], "draft");
    let row = app.get(&published).await.1;
    assert_eq!(row["_locked"], json!(["name", "price"]), "{row}");
    assert_eq!(row["_hidden"], Value::Null, "{row}");

    let rows = app.get(PRODUCTS).await.1;
    assert_eq!(
        rows["rows"][0]["_locked"],
        json!(["name", "price"]),
        "{rows}"
    );
}

#[tokio::test]
async fn a_locked_field_cannot_be_changed() {
    let app = app_with(guarded()).await;
    let (_, url) = made(&app, "draft").await;

    let (status, body) = app.patch(&url, json!({ "name": "Rat" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(
        body["errors"]["name"],
        "Name can't be changed on this record"
    );

    // Judged by what's stored: this save may both change the price and publish.
    let (status, body) = app
        .patch(&url, json!({ "price": 5, "status": "published" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = app.patch(&url, json!({ "price": 6 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    // Sending back what's there does no harm, and leaving it out keeps it.
    for input in [
        json!({ "name": "Mouse", "price": "5", "status": "published", "description": "a" }),
        json!({ "status": "published" }),
    ] {
        let (status, body) = app
            .send("PUT", &url, Some("admin"), Some(input), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let row = app.get(&url).await.1;
    assert_eq!((&row["name"], &row["price"]), (&json!("Mouse"), &json!(5)));
}

#[tokio::test]
async fn a_bulk_edit_says_which_records_are_locked() {
    let app = app_with(guarded()).await;
    let (draft, _) = made(&app, "draft").await;
    let (published, url) = made(&app, "published").await;

    let (_, body) = app
        .post(
            &format!("{PRODUCTS}/bulk"),
            json!({ "ids": [draft["id"], published["id"]], "changes": { "price": 9 } }),
        )
        .await;
    assert_eq!(body["saved"], 1, "{body}");
    assert_eq!(body["failed"][0]["id"], published["id"], "{body}");
    assert_eq!(app.get(&url).await.1["price"], 1);
}

#[tokio::test]
async fn refuses_a_condition_that_cannot_work() {
    let ctx = context().await;
    let name = || Field::text("name");
    for field in [
        name().readonly().readonly_on_edit(),
        name().hide_on_form().readonly_when(|_| true),
        name().inline_editable().readonly_on_edit(),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "P").field(field);
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains("field `name`"), "{refused}");
    }
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "P")
        .field(name().readonly_on_edit())
        .bulk_editable(&["name"]);
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(refused.contains("`name`"), "{refused}");
}

#[tokio::test]
async fn a_field_hidden_on_a_record_does_not_name_what_it_points_to() {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status"))
        .field(
            Field::belongs_to("category_id", "categories", "name")
                .visible_when(|p| p["status"] == "published"),
        )
        .exportable();
    let app = app_with(resource).await;
    let category = category(&app, "Apples").await;
    let body = json!({ "name": "A", "price": 1, "status": "published", "category_id": category });
    let (status, row) = app.post(PRODUCTS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{PRODUCTS}/{}", row["id"]);
    assert_eq!(app.get(&url).await.1["_labels"]["category_id"], "Apples");

    app.patch(&url, json!({ "status": "draft" })).await;
    for url in [url.as_str(), PRODUCTS] {
        let (_, body) = app.get(url).await;
        assert!(!body.to_string().contains("Apples"), "{url}: {body}");
    }
    let (_, csv) = page(&app, &format!("{PRODUCTS}/export")).await;
    assert_eq!(csv.lines().nth(1), Some("1,A,1,draft,"), "{csv}");
}
