//! The app writing and deleting records itself.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Deletion, Field, Id, Resource, Saving};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait};
use serde_json::{json, Value};

use crate::support::{app_with, context, item, products, products_resource, App, PRODUCTS};

async fn run(ctx: &activeadmin::Context, sql: String) -> Result<(), String> {
    ctx.db
        .execute_unprepared(&sql)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Saves under an upper-case name, to tell its writes from the panel's.
async fn shout(order: Saving) -> Result<Id, String> {
    let name = order.values.get("name").and_then(Value::as_str);
    let name = name.unwrap_or("kept").to_uppercase();
    if name == "NO" {
        return Err("The service said no".into());
    }
    if let Some(id) = order.id() {
        let sql = format!("UPDATE products SET name = '{name}' WHERE id = {id}");
        run(&order.ctx, sql).await?;
        return Ok(id);
    }
    let sql =
        format!("INSERT INTO products (id, name, price, status) VALUES (50, '{name}', 1, 'draft')");
    run(&order.ctx, sql).await?;
    Ok(Id::from(50))
}

/// Turns a delete into a status change, unless the price is zero.
async fn cancel(order: Deletion) -> Result<(), String> {
    let id = &order.record["id"];
    if order.record["name"] == "Shipped" {
        return Err("It has shipped".into());
    }
    let sql = if order.record["price"] == 0 {
        format!("DELETE FROM products WHERE id = {id}")
    } else {
        format!("UPDATE products SET status = 'cancelled' WHERE id = {id}")
    };
    run(&order.ctx, sql).await
}

#[tokio::test]
async fn the_app_writes_in_place_of_the_panel() {
    let app = app_with(products_resource().save_with(shout)).await;
    let (status, row) = app.post(PRODUCTS, item("Mouse", "draft")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!((&row["id"], &row["name"]), (&json!(50), &json!("MOUSE")));

    let url = format!("{PRODUCTS}/50");
    let (status, row) = app.patch(&url, json!({ "name": "Rat" })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["name"], "RAT");

    let (status, body) = app.patch(&url, json!({ "name": "no" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["message"], "The service said no");
    // The form is still checked first.
    let (status, _) = app.patch(&url, json!({ "price": "lots" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.get(&url).await.1["name"], "RAT");
}

#[tokio::test]
async fn says_when_the_app_saved_out_of_reach() {
    let ctx = context().await;
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .rows(|_, _| async { Condition::all().add(products::Column::Status.eq("published")) })
        .save_with(shout);
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    // It writes a draft, which this user doesn't see.
    let body = json!({ "name": "Mouse", "price": 1 });
    let (status, body) = app.post(PRODUCTS, body).await;
    assert!(status.is_client_error(), "{status} {body}");
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);
}

#[tokio::test]
async fn the_app_deletes_in_place_of_the_panel() {
    let app = app_with(products_resource().destroy_with(cancel)).await;
    let kept = app.product("Mouse", 5).await;
    let free = app.product("Gift", 0).await;
    let shipped = app.product("Shipped", 5).await;

    let (status, body) = app.delete(&format!("{PRODUCTS}/{shipped}")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["message"], "It has shipped");

    let (status, body) = app.delete(&format!("{PRODUCTS}/{kept}")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{kept}")).await.1["status"],
        "cancelled"
    );

    // Bulk deletes go the same way.
    let url = "/admin/api/resources/products/bulk-delete";
    let (status, body) = app.post(url, json!({ "ids": [free, shipped] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["deleted"], 1, "{body}");
    assert_eq!(app.get(PRODUCTS).await.1["total"], 2);
}
