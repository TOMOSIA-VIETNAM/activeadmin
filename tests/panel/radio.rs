//! A `select` shown as radio buttons, its colors, and the choices either may
//! offer.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Tone};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, context, products, App, PRODUCTS};

fn products_with(status: Field) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(status)
}

const STATUSES: &[(&str, &str)] = &[("draft", "Draft"), ("published", "Published")];

#[tokio::test]
async fn a_radio_takes_only_its_choices_and_says_how_it_is_shown() {
    let app: App = app_with(products_with(Field::radio("status", STATUSES))).await;

    let (status, body) = app
        .post(
            PRODUCTS,
            json!({ "name": "A", "price": 1, "status": "sold" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["status"].is_string(), "{body}");

    let (status, row) = app
        .post(
            PRODUCTS,
            json!({ "name": "A", "price": 1, "status": "draft" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");

    let meta = app.get("/admin/api/meta").await.1;
    let field = &meta["resources"][0]["fields"][2];
    assert_eq!(field["kind"], "select");
    assert_eq!(field["radio"], true);
    assert_eq!(field["options"][1]["label"], "Published");
}

#[tokio::test]
async fn choices_that_make_no_sense_are_refused_at_boot() {
    let ctx = context().await;
    for (field, wrong) in [
        (Field::radio("status", &[]), "no choices"),
        (Field::select("status", &[]), "no choices"),
        (Field::radio("status", &[("", "None")]), "blank"),
        (Field::radio("status", &[("a", "A"), ("a", "B")]), "twice"),
        (
            Field::select("status", STATUSES).color("sold", Tone::Danger),
            "isn't one of its choices",
        ),
        (Field::text("status").color("a", Tone::Info), "take colors"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_with(field))
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}

#[tokio::test]
async fn colors_reach_the_interface() {
    let field = Field::select("status", STATUSES).color("published", Tone::Success);
    let app: App = app_with(products_with(field)).await;
    let meta = app.get("/admin/api/meta").await.1;
    let tones = &meta["resources"][0]["fields"][2]["tones"];
    assert_eq!(*tones, json!({ "published": "success" }));
}

#[tokio::test]
async fn choosing_none_empties_an_optional_radio() {
    let field = Field::radio("description", STATUSES);
    let app: App = app_with(products_with(Field::text("status")).field(field)).await;
    let item = json!({ "name": "A", "price": 1, "status": "x", "description": "draft" });
    let (status, row) = app.post(PRODUCTS, item).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");

    let url = format!("{PRODUCTS}/{}", row["id"]);
    let (status, row) = app.patch(&url, json!({ "description": "" })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["description"], serde_json::Value::Null);
}
