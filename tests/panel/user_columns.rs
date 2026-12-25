//! Columns each user may hide, and put in their own order.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::Router;
use serde_json::{json, Value};

use crate::support::{app_with, categories_resource, context, products};

fn declared() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price").toggleable())
        .field(Field::text("status").hidden_by_default())
        .field(Field::text("description").toggleable())
        .reorderable_columns()
}

fn products_meta(meta: &Value) -> &Value {
    meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()
}

#[tokio::test]
async fn tells_the_interface_what_may_be_chosen() {
    let app = app_with(declared()).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let resource = products_meta(&meta);
    assert_eq!(resource["reorderable_columns"], true, "{resource}");
    let field = |key: &str| {
        resource["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["key"] == key)
            .unwrap()
            .clone()
    };
    assert!(field("name").get("toggleable").is_none());
    assert_eq!(field("price")["toggleable"], true);
    assert!(field("price").get("hidden_by_default").is_none());
    assert_eq!(field("status")["toggleable"], true);
    assert_eq!(field("status")["hidden_by_default"], true);
}

#[tokio::test]
async fn changes_nothing_the_server_sends() {
    let app = app_with(declared()).await;
    app.post(
        "/admin/api/resources/products",
        json!({ "name": "a", "price": 3, "status": "draft" }),
    )
    .await;
    let (_, list) = app
        .get("/admin/api/resources/products?sort=price&q=a")
        .await;
    let row = &list["rows"][0];
    assert_eq!(row["status"], "draft", "{list}");
    assert_eq!(row["price"], 3, "{list}");
}

#[tokio::test]
async fn refuses_a_column_that_isnt_in_the_list() {
    let ctx = context().await;
    for field in [
        Field::textarea("description").hide_on_index().toggleable(),
        Field::text("status").hide_on_index().hidden_by_default(),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<products::Entity, products::ActiveModel>("products", "P")
                    .field(Field::text("name"))
                    .field(field),
            )
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(refused.contains("no column to hide"), "{refused}");
    }
}
