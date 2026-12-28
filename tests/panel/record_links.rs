use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{categories_with_products, context, products, App, PRODUCTS};

fn products(field: Field) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(field)
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::belongs_to("category_id", "categories", "name").link_to_record())
}

#[tokio::test]
async fn links_use_the_mounted_field_metadata_and_readable_rows() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Links")
        .open_by_default()
        .resource(categories_with_products())
        .resource(
            products(
                Field::number("price")
                    .link_to_record()
                    .visible_if(|_, pid| async move { pid == "admin" }),
            )
            .rows(|_, pid| async move {
                let mut rows = Condition::all();
                if pid == "staff" {
                    rows = rows.add(products::Column::Name.ne("Private"));
                }
                rows
            }),
        )
        .click_row_to_view(true)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    for pid in ["admin", "staff"] {
        let (status, meta) = app.as_user(pid, "GET", "/admin/api/meta", None).await;
        assert_eq!(status, StatusCode::OK);
        let products = meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["name"] == "products")
            .unwrap();
        assert_eq!(products["click_row_to_view"], true);
        let fields = products["fields"].as_array().unwrap();
        let linked: Vec<_> = fields
            .iter()
            .filter(|field| field["link_to_record"] == true)
            .map(|field| field["key"].as_str().unwrap())
            .collect();
        assert_eq!(
            linked,
            if pid == "admin" {
                vec!["price", "category_id"]
            } else {
                vec!["category_id"]
            }
        );
    }

    let (parent, product) = app.category_with_product().await;
    let (_, private) = app
        .post(
            PRODUCTS,
            json!({ "name": "Private", "price": 1, "status": "draft",
        "category_id": parent.rsplit('/').next().unwrap().parse::<i64>().unwrap() }),
        )
        .await;
    let hidden = format!("{PRODUCTS}/{}", private["id"]);
    assert_eq!(
        app.as_user("staff", "GET", &product, None).await.0,
        StatusCode::OK
    );
    assert_eq!(
        app.as_user("staff", "GET", &hidden, None).await.0,
        StatusCode::NOT_FOUND
    );
    let (status, related) = app
        .as_user(
            "staff",
            "GET",
            &format!("{parent}/has_many/products/category_id"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let rows = related["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Mouse");
}

#[tokio::test]
async fn rejects_record_links_that_conflict_with_the_list_field_at_mount() {
    let ctx = context().await;
    for field in [
        Field::number("price").hide_on_index().link_to_record(),
        Field::number("price").inline_editable().link_to_record(),
        Field::number("price")
            .component("custom_price")
            .link_to_record(),
    ] {
        let Err(error) = ActiveAdmin::new("Links")
            .open_by_default()
            .resource(categories_with_products())
            .resource(products(field))
            .mount(Router::new(), &ctx)
        else {
            panic!("mounted an incompatible linked column");
        };
        let message = error.to_string();
        assert!(
            message.contains("price") && message.contains("link_to_record"),
            "{message}"
        );
    }
}
