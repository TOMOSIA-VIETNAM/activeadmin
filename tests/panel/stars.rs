use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, products, App, PRODUCTS};

fn products(max: i32) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::text("status"))
        .field(Field::stars("price").max(max).optional().label("Rating"))
        .exportable()
}

#[tokio::test]
async fn saves_and_clears_whole_ratings_and_keeps_readable_exports_and_history() {
    let ctx = support::context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(products(7))
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (code, row) = app
        .post(
            PRODUCTS,
            json!({"name":"Example","status":"draft","price":7}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    let id = row["id"].as_i64().unwrap();
    let url = format!("{PRODUCTS}/{id}");
    for invalid in [json!(-1), json!(8), json!(2.5), json!("no"), json!(true)] {
        let (code, response) = app.patch(&url, json!({"price":invalid})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{response}");
        assert!(response["errors"]["price"].is_string(), "{response}");
    }
    let (_, list) = app.get(PRODUCTS).await;
    assert_eq!(list["rows"][0]["price"], 7);
    let (code, csv) = support::csv(&app, "").await;
    assert_eq!(code, StatusCode::OK, "{csv}");
    assert!(csv.contains("7 of 7 stars"), "{csv}");

    let (code, response) = app.patch(&url, json!({"price":0})).await;
    assert_eq!(code, StatusCode::OK, "{response}");
    let (_, record) = app.get(&url).await;
    assert_eq!(record["price"], 0);
    let (_, csv) = support::csv(&app, "").await;
    assert!(csv.contains("Unrated"), "{csv}");
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(history[0]["changes"]["price"], json!([7, 0]));
}

#[tokio::test]
async fn mount_checks_rating_scale_and_backing_column() {
    let ctx = support::context().await;
    for field in [
        Field::stars("name"),
        Field::stars("price").max(0),
        Field::stars("price").max(51),
        Field::stars("price").max(3.5),
        Field::stars("price").max(3).default(4),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                    .field(field),
            )
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains("numeric") || error.to_string().contains("`stars`")),
            "{result:?}"
        );
    }
    let app = support::app_with(
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name"))
            .field(Field::text("status"))
            .field(Field::stars("price").required()),
    )
    .await;
    let (code, response) = app
        .post(
            PRODUCTS,
            json!({"name":"Example","status":"draft","price":0}),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{response}");
    assert!(response["errors"]["price"].is_string(), "{response}");
}
