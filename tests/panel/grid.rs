use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, GridCard, Resource};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, products, App, PRODUCTS};

pub fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").searchable())
                .field(Field::number("price").visible_if(|_, pid| async move { pid != "no_price" }))
                .field(Field::text("status").default("draft"))
                .field(Field::text("description").hide_on_index())
                .grid(|row| GridCard {
                    title: row["name"].as_str().unwrap_or_default().into(),
                    body: row["price"].as_i64().map(|price| format!("Price {price}")),
                    badge: row["description"].as_str().map(str::to_owned),
                    cover: (row["name"] == "Unsafe").then(|| "data:text/plain,image".into()),
                })
                .default_grid()
                .per_page(2),
        )
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn grid_uses_list_paging_and_only_projects_visible_columns() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["grid"]["default"], true);
    for (name, price) in [("Old", 3), ("Grid item", 12), ("Unsafe", 14)] {
        let (code, row) = app
            .post(
                PRODUCTS,
                json!({"name":name,"price":price,"description":"hidden from lists"}),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    let (_, found) = app.get(PRODUCTS).await;
    assert_eq!(found["total"], 3);
    assert_eq!(found["rows"].as_array().unwrap().len(), 2);
    assert_eq!(found["rows"][0]["_grid"]["cover"], Value::Null);
    assert_eq!(
        found["rows"][1]["_grid"],
        json!({"title":"Grid item","body":"Price 12","cover":null,"badge":null})
    );
    let (_, older) = app.get(&format!("{PRODUCTS}?page=2")).await;
    assert_eq!(older["rows"][0]["_grid"]["title"], "Old");
    let (code, scoped) = app
        .send(
            "GET",
            &format!("{PRODUCTS}?q=Grid"),
            Some("no_price"),
            None,
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{scoped}");
    assert_eq!(scoped["total"], 1);
    assert!(scoped["rows"][0]["_grid"]["body"].is_null());
}

#[tokio::test]
async fn invalid_grid_declarations_fail_at_mount() {
    let ctx = context().await;
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().default_grid())
        .mount(Router::new(), &ctx);
    assert!(result.unwrap_err().to_string().contains("default_grid"));
    let single =
        Resource::singleton::<products::Entity, products::ActiveModel>("products", "Product")
            .grid(|_| GridCard::default());
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(single)
        .mount(Router::new(), &ctx);
    assert!(result.unwrap_err().to_string().contains("grid"));
}
