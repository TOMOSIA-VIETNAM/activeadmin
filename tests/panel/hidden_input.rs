use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, products, App};

const PRODUCTS: &str = "/admin/api/resources/products";

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("active"))
}

#[tokio::test]
async fn hidden_input_saves_a_typed_value_and_keeps_it_on_an_unrelated_edit() {
    let ctx = support::context().await;
    let changes = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity);
    ctx.db.execute(&changes).await.unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(
                products()
                    .field(Field::hidden("category_id").default(42))
                    .exportable(),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    let field = &meta["resources"][0]["fields"][3];
    assert_eq!(field["kind"], "hidden");
    assert_eq!(field["on_form"], true);
    for flag in ["on_index", "on_show"] {
        assert_eq!(field[flag], false);
    }

    let (code, row) = app.post(PRODUCTS, json!({"name":"One","price":5})).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["category_id"], 42);
    let url = format!("{PRODUCTS}/{}", row["id"]);

    for (locale, value) in [("en", json!("not an ID")), ("vi", json!(5.5))] {
        let (code, error) = app
            .send(
                "PATCH",
                &url,
                Some("admin"),
                Some(json!({"category_id":value})),
                Some(locale),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        let message = error["errors"]["category_id"].as_str().unwrap();
        assert!(message.contains(if locale == "en" {
            "hidden value"
        } else {
            "Giá trị ẩn"
        }));
    }

    let (code, saved) = app
        .put(&url, json!({"name":"Two","price":5,"status":"active"}))
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["category_id"], 42);
    let (code, saved) = app.patch(&url, json!({"category_id":"43"})).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["category_id"], 43);
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(history[0]["changes"]["category_id"], json!([42, 43]));
    let (_, list) = app.get(PRODUCTS).await;
    assert!(list["rows"][0].is_object() && list["rows"][0].get("category_id").is_none());
    let (code, csv) = support::page(&app, &format!("{PRODUCTS}/export")).await;
    assert_eq!(code, StatusCode::OK, "{csv}");
    assert!(csv.contains("Two") && !csv.contains("43"), "{csv}");
}

#[tokio::test]
async fn hidden_inputs_require_a_writable_scalar_column_and_valid_default() {
    let ctx = support::context().await;
    for field in [
        Field::hidden("missing"),
        Field::hidden("id"),
        Field::hidden("created_at"),
        Field::hidden("category_id").readonly(),
        Field::hidden("category_id").show_on_preview(),
        Field::hidden("category_id").default("bad"),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products().field(field))
            .mount(Router::new(), &ctx);
        assert!(result.is_err(), "{result:?}");
    }
}
