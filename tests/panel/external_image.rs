use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, products, App, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn stores_only_image_urls_and_keeps_them_readable_in_exports_and_history() {
    let ctx = support::context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                products()
                    .field(Field::text("name"))
                    .field(Field::number("price"))
                    .field(Field::text("status"))
                    .field(Field::external_image("description").image_size(64, 48, 8))
                    .exportable(),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let first = "https://images.example.test/picture.png";
    let (code, created) = app
        .post(
            PRODUCTS,
            json!({
                "name":"Example","price":4,"status":"draft","description":format!(" {first} ")
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{created}");
    assert_eq!(created["description"], first);
    let url = format!("{PRODUCTS}/{}", created["id"]);
    for bad in [
        "javascript:ignored",
        "//images.example.test/image",
        "https://user:pass@images.example.test/image",
        "https://images.example.test/a b",
        "http:///",
    ] {
        let (code, refused) = app.patch(&url, json!({"description":bad})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
        assert!(refused["errors"]["description"].is_string(), "{refused}");
    }

    let second = "http://images.example.test/second.jpg";
    let (code, saved) = app.patch(&url, json!({"description":second})).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["description"], second);
    let (_, list) = app.get(PRODUCTS).await;
    assert_eq!(list["rows"][0]["description"], second);
    let (_, csv) = support::csv(&app, "").await;
    assert!(csv.contains(second), "{csv}");
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(history[0]["changes"]["description"], json!([first, second]));
    let (code, saved) = app.patch(&url, json!({"description":""})).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert!(saved["description"].is_null());
}

#[tokio::test]
async fn rejects_wrong_column_size_or_default_at_mount() {
    let ctx = support::context().await;
    for (field, expected) in [
        (Field::external_image("price"), "text column"),
        (
            Field::external_image("description").image_size(0, 4, 2),
            "`image_size`",
        ),
        (
            Field::text("description").image_size(16, 16, 0),
            "`image_size`",
        ),
        (
            Field::external_image("description").default("/unsafe.png"),
            "`external_image`",
        ),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products().field(field))
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(expected)),
            "{result:?}"
        );
    }
}
