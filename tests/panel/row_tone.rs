use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Tone};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{
    categories_with_products, category, context, products, App, CATEGORIES, PRODUCTS,
};

pub fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(categories_with_products())
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").searchable().link_to_record())
                .field(Field::number("price").visible_if(|_, pid| async move { pid != "limited" }))
                .field(Field::text("status").default("draft"))
                .field(Field::belongs_to("category_id", "categories", "name"))
                .mobile_card(&["price"])
                .row_tone(|row| match row["price"].as_i64() {
                    Some(0) => Some(Tone::Danger),
                    Some(1) => Some(Tone::Warning),
                    _ => None,
                }),
        )
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn tone_is_calculated_from_visible_fields_in_lists_and_related_lists() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let owner = category(&app, "Shelf").await;
    for (name, price) in [("Normal", 7), ("Stock low", 1), ("Sold out", 0)] {
        let (code, row) = app
            .post(
                PRODUCTS,
                json!({"name":name,"price":price,"category_id":owner}),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    for path in [
        PRODUCTS.to_string(),
        format!("{CATEGORIES}/{owner}/has_many/products/category_id"),
    ] {
        let (code, page) = app.get(&path).await;
        assert_eq!(code, StatusCode::OK, "{page}");
        assert_eq!(page["rows"][0]["_tone"], "danger");
        assert_eq!(page["rows"][1]["_tone"], "warning");
        assert_eq!(page["rows"][2]["_tone"], Value::Null);
        let (code, limited) = app.send("GET", &path, Some("limited"), None, None).await;
        assert_eq!(code, StatusCode::OK, "{limited}");
        assert!(limited["rows"][0]["_tone"].is_null());
    }
}

#[tokio::test]
async fn singleton_cannot_declare_row_tone() {
    let ctx = context().await;
    let singleton =
        Resource::singleton::<products::Entity, products::ActiveModel>("product", "Product")
            .row_tone(|_| Some(Tone::Info));
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(singleton)
        .mount(Router::new(), &ctx);
    assert!(result.unwrap_err().to_string().contains("row_tone"));
}
