use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{self, products, App, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn validates_iso_codes_and_localizes_country_labels() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(
                products()
                    .field(Field::text("name"))
                    .field(Field::number("price"))
                    .field(Field::text("status"))
                    .field(Field::country("description").filterable())
                    .exportable(),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &support::context().await)
            .unwrap(),
    };
    for (locale, expected) in [("en", "Vietnam"), ("vi", "Việt Nam")] {
        let (code, meta) = app
            .send("GET", "/admin/api/meta", Some("admin"), None, Some(locale))
            .await;
        assert_eq!(code, StatusCode::OK, "{meta}");
        let choices = meta["resources"][0]["fields"][3]["options"]
            .as_array()
            .unwrap();
        assert_eq!(choices.len(), 249);
        assert!(
            choices.contains(&json!({"value":"VN","label":expected})),
            "{choices:?}"
        );
    }
    let (code, saved) = app
        .post(
            PRODUCTS,
            json!({
                "name":"A","price":1,"status":"draft","description":" vn "
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{saved}");
    assert_eq!(saved["description"], "VN");
    let url = format!("{PRODUCTS}/{}", saved["id"]);
    for input in [json!("ZZ"), json!("VNM"), json!(84)] {
        let (code, invalid) = app.patch(&url, json!({"description":input})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
        assert!(invalid["errors"]["description"].is_string());
    }
    let (_, list) = app.get(&format!("{PRODUCTS}?f.description=VN")).await;
    assert_eq!(list["rows"][0]["description"], "VN");
    let (_, csv) = support::csv(&app, "").await;
    assert!(csv.contains("Vietnam"), "{csv}");
    let (code, saved) = app.patch(&url, json!({"description":null})).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert!(saved["description"].is_null());
}

#[tokio::test]
async fn mount_checks_country_columns_and_options() {
    let ctx = support::context().await;
    for (field, expected) in [
        (Field::country("price"), "text column"),
        (Field::country("description").default(84), "alpha-2"),
        (Field::country("description").default("ZZ"), "alpha-2"),
        (
            Field::country("description").required().include_blank(true),
            "optional",
        ),
        (Field::text("name").display_code(), "country options"),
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
