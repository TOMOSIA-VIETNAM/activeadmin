//! Sorting by several columns.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use activeadmin::{ActiveAdmin, Field, Resource};
use axum::Router;
use serde_json::{json, Value};

use crate::support::{app_with, categories_resource, context, csv, products, App, PRODUCTS};

async fn filled(resource: Resource) -> App {
    let app = app_with(resource).await;
    for (name, price, status) in [
        ("A", 1, "published"),
        ("B", 2, "draft"),
        ("C", 3, "draft"),
        ("D", 1, "draft"),
    ] {
        app.post(
            PRODUCTS,
            json!({ "name": name, "price": price, "status": status }),
        )
        .await;
    }
    app
}

async fn names(app: &App, query: &str) -> String {
    let list = app.get(&format!("{PRODUCTS}{query}")).await.1;
    let rows = list["rows"].as_array().unwrap();
    rows.iter().filter_map(|r| r["name"].as_str()).collect()
}

fn sortable() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").sortable())
        .field(Field::number("price").sortable())
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")]).sortable(),
        )
        .exportable()
}

#[tokio::test]
async fn sorts_by_each_column_in_turn() {
    let app = filled(sortable()).await;
    assert_eq!(names(&app, "?sort=status,price").await, "DBCA");
    assert_eq!(names(&app, "?sort=status,-price").await, "CBDA");
    assert_eq!(names(&app, "?sort=price,-name").await, "DABC");
    // As links made before say it.
    assert_eq!(names(&app, "?sort=name&dir=desc").await, "DCBA");
    // What can't be sorted by is left out.
    assert_eq!(names(&app, "?sort=nothing,name").await, "ABCD");
    // The export is in the same order.
    let text = csv(&app, "?sort=status,-price").await.1;
    let order: String = text
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').nth(1))
        .collect();
    assert_eq!(order, "CBDA", "{text}");
}

#[tokio::test]
async fn starts_sorted_as_declared_and_keeps_hidden_columns_out() {
    let app = filled(sortable().default_sort("status").then_sort_desc("price")).await;
    assert_eq!(names(&app, "").await, "CBDA");
    let meta = app.get("/admin/api/meta").await.1;
    let expected: Value = json!([
        { "key": "status", "descending": false },
        { "key": "price", "descending": true },
    ]);
    assert_eq!(meta["resources"][0]["sort"], expected, "{meta}");

    // Prices are hidden once the records are in.
    let hide = Arc::new(AtomicBool::new(false));
    let hidden = hide.clone();
    let price = Field::number("price").sortable().visible_if(move |_, _| {
        let seen = !hidden.load(Ordering::SeqCst);
        async move { seen }
    });
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").sortable())
        .field(price)
        .field(Field::select(
            "status",
            &[("draft", "Draft"), ("published", "Published")],
        ))
        .default_sort_desc("price")
        .then_sort("name");
    let app = filled(resource).await;
    assert_eq!(names(&app, "").await, "CBAD");
    hide.store(true, Ordering::SeqCst);
    // Ordered by neither the hidden default nor a request for it.
    assert_eq!(names(&app, "").await, "ABCD");
    assert_eq!(names(&app, "?sort=-price,name").await, "ABCD");
}

#[tokio::test]
async fn refuses_wrong_sort_declarations() {
    let ctx = context().await;
    for (resource, said) in [
        (sortable().default_sort("name").then_sort("pirce"), "pirce"),
        (sortable().default_sort("name").then_sort("name"), "twice"),
        (
            sortable()
                .default_sort("name")
                .then_sort("price")
                .then_sort("status")
                .then_sort("created_at"),
            "at most",
        ),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
}
