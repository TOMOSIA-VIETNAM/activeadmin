use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{self, products, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status"))
}

#[tokio::test]
async fn clears_values_in_create_replace_and_patch_without_clearing_omitted_fields() {
    let app = support::app_with(
        products().field(
            Field::textarea("description")
                .null_values(&["", "-", "none"])
                .nullable()
                .default("Initial")
                .parse(|sent| sent.as_str().map(|input| format!("parsed:{input}").into())),
        ),
    )
    .await;
    let (status, made) = app
        .post(PRODUCTS, json!({"name":"A","price":4,"status":"draft"}))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["description"], "Initial");
    let url = format!("{PRODUCTS}/{}", made["id"]);

    let (status, saved) = app.patch(&url, json!({"price": 5})).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["description"], "Initial");

    let (status, saved) = app.patch(&url, json!({"description": " - "})).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["description"], "parsed: - ");

    let (status, saved) = app.patch(&url, json!({"description": "-"})).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved.get("description"), Some(&Value::Null));

    let (status, saved) = app
        .put(
            &url,
            json!({"name":"A","price":5,"status":"draft","description":"none"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved.get("description"), Some(&Value::Null));
    let (_, stored) = app.get(&url).await;
    assert_eq!(stored.get("description"), Some(&Value::Null));

    for description in [json!(""), json!("  "), Value::Null, json!("none")] {
        let (status, created) = app
            .post(
                PRODUCTS,
                json!({"name":"B","price":3,"status":"draft","description":description}),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        assert_eq!(created.get("description"), Some(&Value::Null));
    }
}

#[tokio::test]
async fn only_explicit_fields_reserve_custom_strings_and_annotate_the_form() {
    let app = support::app_with(products().field(Field::text("description"))).await;
    let (status, saved) = app
        .post(
            PRODUCTS,
            json!({"name":"A","price":4,"status":"draft","description":"-"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    assert_eq!(saved["description"], "-");

    let app = support::app_with(products().field(Field::text("description").nullable())).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let fields = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["name"] == "products")
        .unwrap()["fields"]
        .as_array()
        .unwrap();
    assert_eq!(fields[3]["null_values"], json!([]));
    assert!(fields[0].get("null_values").is_none());
    let (status, saved) = app
        .post(
            PRODUCTS,
            json!({"name":"A","price":4,"status":"draft","description":""}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    assert_eq!(saved.get("description"), Some(&Value::Null));
}

#[tokio::test]
async fn refuses_invalid_null_declarations_at_mount() {
    let ctx = support::context().await;
    for field in [
        Field::text("name").nullable(),
        Field::text("description").required().nullable(),
        Field::text("description").readonly().nullable(),
        Field::password("description", |value| Ok(value.to_string())).nullable(),
        Field::text("description").null_values(&["-", "-"]),
        Field::text("input").virtual_input().nullable(),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&mounted, Err(error) if error.to_string().contains("`nullable`") || error.to_string().contains("`null_values`")),
            "{mounted:?}"
        );
    }

    let action = CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
        .field(Field::text("note").nullable());
    let mounted = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products().action(action))
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&mounted, Err(error) if error.to_string().contains("action field `note` has no column")),
        "{mounted:?}"
    );
}
