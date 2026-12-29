use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Nested, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{
    categories_resource, context, products, products_resource, App, CATEGORIES, PRODUCTS,
};

pub fn active_admin() -> ActiveAdmin {
    let parent = categories_resource()
        .title("name")
        .has_many("products", "category_id")
        .nested(Nested::on_form().limit(3));
    let child = products_resource()
        .title("name")
        .rows(|_, pid| async move {
            if pid == "bounded" {
                Condition::all().add(products::Column::Price.lt(10)).into()
            } else {
                Rows::All
            }
        })
        .authorize(|_, pid, action| async move { pid != "no_delete" || action != Action::Delete });
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(parent)
        .resource(child)
        .authorize(|_, _| async { true })
}

fn group(rows: Vec<Value>) -> Value {
    json!([{ "resource":"products", "key":"category_id", "rows":rows }])
}

fn child(name: &str, price: i64) -> Value {
    json!({ "values": { "name":name, "price":price, "status":"draft" } })
}

async fn app() -> App {
    let ctx = context().await;
    App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn nested_create_reports_field_errors_on_the_correct_row() {
    let app = app().await;
    let invalid = json!({"name":"Order", "_nested":group(vec![child("Valid", 2), child("", 4)])});
    let (code, error) = app.post(CATEGORIES, invalid).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["_nested.0.1.name"].is_string(), "{error}");
    assert_eq!(app.get(CATEGORIES).await.1["total"], 0);
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);
}

#[tokio::test]
async fn a_child_refused_during_writing_rolls_back_parent_and_earlier_children() {
    let app = app().await;
    let invalid = json!({"name":"Order", "_nested":group(vec![child("Allowed", 2), child("Outside scope", 12)])});
    let (code, error) = app
        .send("POST", CATEGORIES, Some("bounded"), Some(invalid), None)
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["_nested.0.1"].is_string(), "{error}");
    assert_eq!(app.get(CATEGORIES).await.1["total"], 0);
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);
}

#[tokio::test]
async fn a_nested_edit_updates_creates_and_deletes_the_submitted_children() {
    let app = app().await;
    let body = json!({"name":"Order", "_nested":group(vec![child("Keep", 2), child("Remove", 3)])});
    let (code, parent) = app.post(CATEGORIES, body).await;
    assert_eq!(code, StatusCode::CREATED, "{parent}");
    let parent_url = format!("{CATEGORIES}/{}", parent["id"]);
    let related = format!("{parent_url}/has_many/products/category_id/nested");
    let (code, children) = app.get(&related).await;
    assert_eq!(code, StatusCode::OK, "{children}");
    let kept = &children["rows"][1];
    let removed = &children["rows"][0];
    assert_eq!(kept["name"], "Keep");
    assert_eq!(removed["name"], "Remove");
    let outside = json!({"name":"Renamed", "_nested": group(vec![
        json!({"id":kept["id"], "values":{"name":"Changed"}}),
        json!({"id":removed["id"], "delete":true}),
        child("Outside scope", 12),
    ])});
    let (code, error) = app
        .send("PUT", &parent_url, Some("bounded"), Some(outside), None)
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["_nested.0.2"].is_string(), "{error}");
    assert_eq!(app.get(&parent_url).await.1["name"], "Order");
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{}", kept["id"])).await.1["name"],
        "Keep"
    );
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{}", removed["id"])).await.0,
        StatusCode::OK
    );
    let change = json!({"name":"Renamed", "_nested": group(vec![
        json!({"id":kept["id"], "values":{"name":"Changed", "category_id":null}}),
        json!({"id":removed["id"], "delete":true}),
        child("New", 4),
    ])});
    let (code, error) = app
        .send(
            "PUT",
            &parent_url,
            Some("no_delete"),
            Some(change.clone()),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["_nested.0.1"].is_string(), "{error}");
    assert_eq!(app.get(&parent_url).await.1["name"], "Order");
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{}", kept["id"])).await.1["name"],
        "Keep"
    );
    let (code, result) = app.put(&parent_url, change).await;
    assert_eq!(code, StatusCode::OK, "{result}");
    assert_eq!(result["name"], "Renamed");
    let (_, edited) = app.get(&format!("{PRODUCTS}/{}", kept["id"])).await;
    assert_eq!(edited["name"], "Changed");
    assert_eq!(edited["category_id"], parent["id"]);
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{}", removed["id"])).await.0,
        StatusCode::NOT_FOUND
    );
    let (_, latest) = app.get(&related).await;
    assert_eq!(latest["rows"].as_array().unwrap().len(), 2);
    assert_eq!(latest["rows"][0]["name"], "New");
}

#[tokio::test]
async fn nested_forms_refuse_wrong_declarations_and_oversized_requests() {
    let ctx = context().await;
    for resource in [
        categories_resource().nested(Nested::on_form()),
        categories_resource()
            .has_many("products", "category_id")
            .nested(Nested::on_form().limit(0)),
        categories_resource()
            .has_many("products", "category_id")
            .nested(Nested::on_form().limit(101)),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(products_resource())
            .mount(Router::new(), &ctx);
        assert!(result.unwrap_err().to_string().contains("nested"));
    }
    let app = app().await;
    let rows = (1..=4).map(|price| child("Product", price)).collect();
    let (code, info) = app
        .post(CATEGORIES, json!({"name":"Order", "_nested":group(rows)}))
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{info}");
    assert!(info["errors"]["_nested.0"].is_string());
}

#[tokio::test]
async fn unique_values_hold_across_the_rows_of_one_save() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            categories_resource()
                .title("name")
                .has_many("products", "category_id")
                .nested(Nested::on_form()),
        )
        .resource(
            activeadmin::Resource::new::<products::Entity, products::ActiveModel>(
                "products", "Products",
            )
            .field(Field::text("name"))
            .field(Field::number("price"))
            .field(Field::text("status"))
            .field(Field::text("description").unique())
            .field(Field::belongs_to("category_id", "categories", "name")),
        )
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let row = |name: &str| json!({ "values": { "name": name, "price": 1, "status": "draft", "description": "A1" } });
    let twice = json!({"name":"Order", "_nested": group(vec![row("One"), row("Two")])});
    let (code, error) = app.post(CATEGORIES, twice).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(
        error["errors"]["_nested.0.1.description"].is_string(),
        "{error}"
    );

    let once = json!({"name":"Order", "_nested": group(vec![row("One")])});
    let (code, parent) = app.post(CATEGORIES, once).await;
    assert_eq!(code, StatusCode::CREATED, "{parent}");
    let url = format!("{CATEGORIES}/{}", parent["id"]);
    let (_, children) = app
        .get(&format!("{url}/has_many/products/category_id/nested"))
        .await;
    // The value a removed row held is free for the row that replaces it.
    let swap = json!({"name":"Order", "_nested": group(vec![
        json!({"id": children["rows"][0]["id"], "delete": true}),
        row("Again"),
    ])});
    let (code, body) = app.put(&url, swap).await;
    assert_eq!(code, StatusCode::OK, "{body}");
}
