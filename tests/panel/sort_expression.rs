use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::sea_query::{Alias, Expr, ExprTrait};
use serde_json::json;

use crate::support::{self, categories, products, App, CATEGORIES, PRODUCTS};

pub fn product_resource(target: &str) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("listed").filterable())
        .field(Field::belongs_to("category_id", target, "name").sort_by_display())
        .field(
            Field::computed("double_price", |row| {
                (row["price"].as_i64().unwrap_or(0) * 2).into()
            })
            .label("Double price")
            .sort_by(Expr::col(Alias::new("price")).mul(2)),
        )
        .mobile_card(&["name", "category_id", "double_price"])
        .exportable()
}

pub fn category_resource() -> Resource {
    Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
        .field(Field::text("name").visible_if(|_, pid| async move { pid != "hidden_name" }))
        .has_many("products", "category_id")
        .authorize(|_, pid, _| async move { pid != "hidden_target" })
        .rows(|_, pid| async move {
            if pid == "limited" {
                Rows::None
            } else {
                Rows::All
            }
        })
}

#[tokio::test]
async fn sorts_computed_and_linked_values_before_pagination_and_export() {
    let ctx = support::context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(
                product_resource("categories")
                    .default_sort("double_price")
                    .per_page(1),
            )
            .resource(category_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, zebra) = app.post(CATEGORIES, json!({"name":"Zebra"})).await;
    let (_, alpha) = app.post(CATEGORIES, json!({"name":"Alpha"})).await;
    for (name, price, category) in [
        ("Old zebra", 5, &zebra["id"]),
        ("Alpha product", 10, &alpha["id"]),
        ("New zebra", 5, &zebra["id"]),
    ] {
        let (code, product) = app
            .post(
                PRODUCTS,
                json!({"name":name,"price":price,"category_id":category}),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{product}");
    }

    let (code, first) = app.get(PRODUCTS).await;
    assert_eq!(code, StatusCode::OK, "{first}");
    assert_eq!(support::names(&first), ["Old zebra"]);
    let (_, second) = app.get(&format!("{PRODUCTS}?page=2")).await;
    assert_eq!(support::names(&second), ["New zebra"]);
    let (_, related_sort) = app
        .get(&format!(
            "{PRODUCTS}?sort=category_id,-double_price&per_page=20"
        ))
        .await;
    assert_eq!(
        support::names(&related_sort),
        ["Alpha product", "New zebra", "Old zebra"]
    );
    let (_, computed_sort) = app
        .get(&format!("{PRODUCTS}?sort=-double_price&per_page=20"))
        .await;
    assert_eq!(
        support::names(&computed_sort),
        ["Alpha product", "New zebra", "Old zebra"]
    );
    let (_, children) = app
        .get(&format!(
            "{CATEGORIES}/{}/has_many/products/category_id?sort=-double_price&per_page=20",
            zebra["id"]
        ))
        .await;
    assert_eq!(support::names(&children), ["New zebra", "Old zebra"]);

    let (code, csv) = support::page(
        &app,
        &format!("{PRODUCTS}/export?sort=category_id,-double_price"),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{csv}");
    assert!(
        csv.find("Alpha product").unwrap() < csv.find("New zebra").unwrap(),
        "{csv}"
    );

    for user in ["hidden_target", "hidden_name"] {
        let (_, meta) = app
            .send("GET", "/admin/api/meta", Some(user), None, None)
            .await;
        let products = meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "products")
            .unwrap();
        assert_eq!(products["fields"][3]["sortable"], false);
        assert!(products["fields"][3].get("field_order").is_none());
        let (code, list) = app
            .send(
                "GET",
                &format!("{PRODUCTS}?sort=category_id&per_page=20"),
                Some(user),
                None,
                None,
            )
            .await;
        assert_eq!(code, StatusCode::OK, "{list}");
        assert_eq!(
            support::names(&list),
            ["Old zebra", "New zebra", "Alpha product"]
        );
    }
    let (code, list) = app
        .send(
            "GET",
            &format!("{PRODUCTS}?sort=category_id&per_page=20"),
            Some("limited"),
            None,
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{list}");
    assert_eq!(
        support::names(&list),
        ["Old zebra", "Alpha product", "New zebra"]
    );
}

#[tokio::test]
async fn a_self_relation_orders_by_the_outer_rows_reference() {
    let app = support::app_with(product_resource("products")).await;
    let (_, zebra) = app.post(PRODUCTS, json!({"name":"Zebra","price":1})).await;
    let (_, alpha) = app.post(PRODUCTS, json!({"name":"Alpha","price":1})).await;
    for (child, parent) in [("Child one", &zebra["id"]), ("Child two", &alpha["id"])] {
        let (code, row) = app
            .post(
                PRODUCTS,
                json!({"name":child,"price":1,"category_id":parent,"status":"child"}),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    let (code, list) = app
        .get(&format!("{PRODUCTS}?sort=category_id&f.status=child"))
        .await;
    assert_eq!(code, StatusCode::OK, "{list}");
    assert_eq!(support::names(&list), ["Child two", "Child one"]);
}

#[tokio::test]
async fn mount_refuses_unsupported_sort_declarations() {
    let ctx = support::context().await;
    for field in [
        Field::text("name").sort_by(Expr::col(Alias::new("name"))),
        Field::text("name").sort_by_display(),
        Field::computed("total", |_| json!(1)).sortable(),
        Field::computed("total", |_| json!(1))
            .sort_by(Expr::col(Alias::new("price")))
            .hide_on_index(),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}
