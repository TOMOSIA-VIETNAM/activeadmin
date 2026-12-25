//! Whole numbers beyond 2^53, which JavaScript would round.

use activeadmin::Mount;
use sea_orm::EntityTrait;
use serde_json::{json, Value};

use axum::{http::StatusCode, Router};

use crate::support::{active_admin, context, item, products, App, PRODUCTS};

#[tokio::test]
async fn a_big_number_leaves_as_digits_and_comes_back_whole() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let mut body = item("Lamp", "draft");
    body["price"] = json!("9007199254740993");
    let (status, row) = app.post(PRODUCTS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["price"], "9007199254740993");
    // A small one is still a number.
    assert!(matches!(row["id"], Value::Number(_)), "{row}");

    let url = format!("{PRODUCTS}/{}", row["id"]);
    let (_, shown) = app.get(&url).await;
    assert_eq!(shown["price"], "9007199254740993", "{shown}");
    let (_, list) = app.get(PRODUCTS).await;
    assert_eq!(list["rows"][0]["price"], "9007199254740993", "{list}");

    let (status, saved) = app
        .patch(&url, json!({ "price": "9007199254740995" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let stored = products::Entity::find()
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.price, 9_007_199_254_740_995);
}
