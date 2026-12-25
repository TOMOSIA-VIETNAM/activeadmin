//! Conditions a person adds on the filterable fields.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{
    app_with, categories_resource, context, names, products, products_resource, App, PRODUCTS,
};

fn shop() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").filterable())
        .field(Field::number("price").filterable())
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")]).filterable(),
        )
        .field(Field::textarea("description").filterable())
        .field(Field::belongs_to("category_id", "categories", "name"))
        .field(Field::datetime("created_at"))
        .dynamic_filters()
}

async fn add(app: &App, name: &str, price: i32, status: &str, description: Option<&str>) {
    let (code, row) = app
        .post(
            PRODUCTS,
            json!({
                "name": name,
                "price": price,
                "status": status,
                "description": description,
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
}

async fn listed(app: &App, query: &str) -> Value {
    let (status, list) = app.get(&format!("{PRODUCTS}?{query}")).await;
    assert_eq!(status, StatusCode::OK, "{query}: {list}");
    list
}

#[tokio::test]
async fn conditions_narrow_the_list_and_combine() {
    let app = app_with(shop()).await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["dynamic_filters"], true);

    add(&app, "100% off", 5, "draft", None).await;
    add(&app, "Cable", 20, "published", Some("Noted")).await;
    add(&app, "Alpha", 20, "draft", None).await;
    add(&app, "Alpha plus", 8, "published", None).await;
    // Matches `100%` only when `%` is the character, not "anything".
    add(&app, "1000 off", 1, "draft", None).await;

    let contains = listed(&app, "df.0.field=name&df.0.op=contains&df.0.value=Alpha").await;
    assert_eq!(names(&contains), ["Alpha plus", "Alpha"]);

    // `%` is the character, not "anything".
    let percent = listed(&app, "df.0.field=name&df.0.op=contains&df.0.value=100%25").await;
    assert_eq!(names(&percent), ["100% off"]);

    let both = listed(
        &app,
        "df.0.field=name&df.0.op=contains&df.0.value=Alpha&df.1.field=status&df.1.op=is&df.1.value=published",
    )
    .await;
    assert_eq!(names(&both), ["Alpha plus"]);

    let with_declared = listed(
        &app,
        "f.status=published&df.0.field=name&df.0.op=contains&df.0.value=Alpha",
    )
    .await;
    assert_eq!(names(&with_declared), ["Alpha plus"]);

    let pricey = listed(&app, "df.0.field=price&df.0.op=from&df.0.value=10").await;
    assert_eq!(names(&pricey), ["Alpha", "Cable"]);

    let cheap = listed(&app, "df.0.field=price&df.0.op=to&df.0.value=10").await;
    assert_eq!(names(&cheap), ["1000 off", "Alpha plus", "100% off"]);

    let blank = listed(&app, "df.0.field=description&df.0.op=null").await;
    assert_eq!(
        names(&blank),
        ["1000 off", "Alpha plus", "Alpha", "100% off"]
    );

    let noted = listed(&app, "df.0.field=description&df.0.op=not_null").await;
    assert_eq!(names(&noted), ["Cable"]);

    // A blank value is not a condition.
    let everything = listed(&app, "df.0.field=name&df.0.op=contains&df.0.value=").await;
    assert_eq!(names(&everything).len(), 5);
}

#[tokio::test]
async fn a_condition_that_cannot_apply_is_an_error() {
    let app = app_with(shop()).await;
    for (query, key) in [
        (
            "df.0.field=created_at&df.0.op=from&df.0.value=1",
            "df.0.field",
        ),
        ("df.0.field=name&df.0.op=is&df.0.value=Cable", "df.0.op"),
        ("df.0.field=status&df.0.op=is&df.0.value=gone", "df.0.op"),
        ("df.1.field=name&df.1.op=contains&df.1.value=A", "df.0"),
        (
            "df.8.field=name&df.8.op=contains&df.8.value=A",
            "df.8.field",
        ),
        ("df.0.field=price&df.0.op=from&df.0.value=nope", "df.0.op"),
    ] {
        let (status, body) = app.get(&format!("{PRODUCTS}?{query}")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}: {body}");
        assert!(body["errors"][key].is_string(), "{query}: {body}");
    }

    // Turned off: the parameter must not quietly list every row.
    let plain = App::new().await;
    let (status, body) = plain
        .get(&format!(
            "{PRODUCTS}?df.0.field=status&df.0.op=is&df.0.value=draft"
        ))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["df"].is_string(), "{body}");
    assert_eq!(
        plain.get("/admin/api/meta").await.1["resources"][0]["dynamic_filters"],
        false
    );
}

#[tokio::test]
async fn refuses_dynamic_filters_without_a_list_to_narrow() {
    let ctx = context().await;
    let missing = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().dynamic_filters())
        .resource(products_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(
        missing.contains("`dynamic_filters` needs a filterable field"),
        "{missing}"
    );

    let once = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            Resource::singleton::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::select("status", &[("draft", "Draft")]).filterable())
                .dynamic_filters(),
        )
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(once.contains("`dynamic_filters` is for a list"), "{once}");
}
