//! Records left out of lists and choices, but not forbidden.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field};
use axum::http::StatusCode;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait};
use serde_json::{json, Value};

use crate::support::{
    categories, categories_with_products, category, context, names, products, products_resource,
    App, CATEGORIES, PRODUCTS,
};

/// Categories and products named `Old…` are left out.
async fn app() -> (App, loco_rs::app::AppContext) {
    let ctx = context().await;
    let products = products_resource()
        .exportable()
        .list_where(|| Condition::all().add(products::Column::Name.not_like("Old%")));
    let categories = categories_with_products()
        .field(Field::count("products_count", "products", "category_id"))
        .list_where(|| Condition::all().add(categories::Column::Name.not_like("Old%")));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(axum::Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

async fn product(app: &App, name: &str, category: i64) -> (StatusCode, Value) {
    let body = json!({ "name": name, "price": 1, "status": "draft", "category_id": category });
    app.post(PRODUCTS, body).await
}

#[tokio::test]
async fn browsing_leaves_them_out_and_their_address_does_not() {
    let (app, _) = app().await;
    let shelf = category(&app, "Shelf").await;
    product(&app, "Mouse", shelf).await;
    let (status, old) = product(&app, "Old mouse", shelf).await;
    assert_eq!(status, StatusCode::CREATED, "{old}");
    let old = old["id"].as_i64().unwrap();

    let list = app.get(PRODUCTS).await.1;
    assert_eq!((names(&list), &list["total"]), (vec!["Mouse"], &json!(1)));
    let below = app
        .get(&format!(
            "{CATEGORIES}/{shelf}/has_many/products/category_id"
        ))
        .await
        .1;
    assert_eq!(names(&below), ["Mouse"]);
    assert_eq!(app.get(CATEGORIES).await.1["rows"][0]["products_count"], 1);
    for typed in ["mouse".to_string(), old.to_string()] {
        let found = app.get(&format!("/admin/api/search?q={typed}")).await.1;
        assert!(!found.to_string().contains("Old mouse"), "{typed}: {found}");
    }
    let (_, _, csv) = app
        .raw("GET", &format!("{PRODUCTS}/export"), "admin", Vec::new())
        .await;
    assert!(!String::from_utf8(csv).unwrap().contains("Old mouse"));

    // It's there all the same.
    let url = format!("{PRODUCTS}/{old}");
    assert_eq!(app.get(&url).await.0, StatusCode::OK);
    let (status, body) = app.patch(&url, json!({ "price": 2 })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn they_cannot_be_newly_chosen_but_may_stay_chosen() {
    let (app, ctx) = app().await;
    let shelf = category(&app, "Shelf").await;
    let attic = category(&app, "Attic").await;
    let mouse = product(&app, "Mouse", attic).await.1;
    ctx.db
        .execute_unprepared(&format!(
            "UPDATE categories SET name = 'Old attic' WHERE id = {attic}"
        ))
        .await
        .unwrap();

    let offered = app.get(&format!("{PRODUCTS}/options/category_id")).await.1;
    assert_eq!(offered, json!([{ "id": shelf, "label": "Shelf" }]));
    let (status, body) = product(&app, "Rat", attic).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    let url = format!("{PRODUCTS}/{}", mouse["id"]);
    let (status, body) = app.patch(&url, json!({ "category_id": attic })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(app.get(&url).await.1["_labels"]["category_id"], "Old attic");
}
