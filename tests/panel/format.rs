//! Tidying what's sent, and wording what's shown.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, View};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{app_with, context, csv, item, products, PRODUCTS};

fn worded() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(
            Field::text("name")
                .unique()
                .parse(|v| v.as_str().map(|s| s.trim().to_uppercase().into())),
        )
        .field(
            Field::number("price")
                .format(|price, record| format!("{price} for {}", record["status"]))
                .format_on(View::Export, |price, _| format!("={price}")),
        )
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::textarea("description").format_on(View::Show, |_, _| "Long".into()))
        .exportable()
}

#[tokio::test]
async fn what_is_sent_is_parsed_before_it_is_checked() {
    let app = app_with(worded()).await;
    let (status, row) = app.post(PRODUCTS, item("  mouse ", "draft")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["name"], "MOUSE");
    // So the same name written another way is taken.
    let (status, body) = app.post(PRODUCTS, item("Mouse", "draft")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    let url = format!("{PRODUCTS}/{}", row["id"]);
    let (status, row) = app.patch(&url, json!({ "name": " rat " })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["name"], "RAT");
    // Blank once tidied is blank.
    let (status, body) = app.patch(&url, json!({ "name": "   " })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn each_view_words_values_its_own_way() {
    let app = app_with(worded()).await;
    let (_, made) = app.post(PRODUCTS, item("Mouse", "draft")).await;
    let url = format!("{PRODUCTS}/{}", made["id"]);

    let listed = app.get(PRODUCTS).await.1["rows"][0].clone();
    assert_eq!(listed["_formatted"], json!({ "price": "1 for \"draft\"" }));
    // The value itself is untouched, for forms and for saving.
    assert_eq!(listed["price"], 1);

    // A blank value isn't worded.
    let shown = app.get(&url).await.1;
    assert_eq!(shown["_formatted"]["description"], Value::Null, "{shown}");
    app.patch(&url, json!({ "description": "x" })).await;
    let shown = app.get(&url).await.1;
    assert_eq!(shown["_formatted"]["description"], "Long", "{shown}");

    // The app's words can't start a formula in a spreadsheet.
    let (_, file) = csv(&app, "").await;
    assert!(file.contains("'=1"), "{file}");
}

#[tokio::test]
async fn refuses_parse_or_format_where_they_cannot_work() {
    let ctx = context().await;
    let text = || Field::text("name");
    for field in [
        text().readonly().parse(|_| None),
        Field::file("name").format(|_, _| String::new()),
        text().component("stars").format(|_, _| String::new()),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "P").field(field);
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains("field `name`"), "{refused}");
    }
}
