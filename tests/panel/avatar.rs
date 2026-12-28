use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{self, products, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn validates_and_exports_each_avatar_source() {
    let app = support::app_with(
        products()
            .field(
                Field::gravatar("name")
                    .avatar_size(48)
                    .avatar_rounded(false),
            )
            .field(Field::number("price"))
            .field(Field::text("status"))
            .field(
                Field::avatar("description")
                    .avatar_fallback("https://images.example.test/fallback.png"),
            )
            .exportable(),
    )
    .await;
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    let fields = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|res| res["name"] == "products")
        .unwrap()["fields"]
        .as_array()
        .unwrap();
    assert_eq!(fields[0]["kind"], "gravatar");
    assert_eq!(
        fields[0]["avatar"],
        json!({"size":48,"rounded":false,"fallback":null})
    );
    assert_eq!(
        fields[3]["avatar"]["fallback"],
        "https://images.example.test/fallback.png"
    );

    let mail = "Example@Example.test";
    let url = "https://images.example.test/photo.png";
    let (code, row) = app
        .post(
            PRODUCTS,
            json!({"name":format!(" {mail} "),"price":1,"status":"draft","description":url}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["name"], mail);
    assert_eq!(row["description"], url);
    let (code, errors) = app
        .patch(
            &format!("{PRODUCTS}/{}", row["id"]),
            json!({"name":"broken","description":"/relative"}),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{errors}");
    assert!(errors["errors"]["name"].is_string());
    assert!(errors["errors"]["description"].is_string());
    let (_, csv) = support::csv(&app, "").await;
    assert!(csv.contains(mail) && csv.contains(url), "{csv}");
}

#[tokio::test]
async fn mount_checks_avatar_settings() {
    let ctx = support::context().await;
    for (field, expected) in [
        (Field::gravatar("price"), "text column"),
        (Field::gravatar("name").avatar_size(0), "avatar settings"),
        (Field::text("name").avatar_rounded(true), "avatar settings"),
        (
            Field::avatar("name").avatar_fallback("file:///tmp/file"),
            "avatar_fallback",
        ),
        (Field::gravatar("name").default("bad"), "valid email"),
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
