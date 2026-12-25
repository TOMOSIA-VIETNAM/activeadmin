//! One column, seen two ways.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, csv, products, App, PRODUCTS};

/// A select on the form, and a badge of the same column in the list.
fn two_ways() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable())
        .field(Field::number("price"))
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                .hide_on_index(),
        )
        .field(
            Field::status("badge")
                .success(&["published"])
                .neutral(&["draft"])
                .label("State")
                .for_column("status")
                .sortable()
                .filterable()
                .searchable(),
        )
}

fn product(name: &str, status: &str) -> serde_json::Value {
    json!({ "name": name, "price": 1, "status": status })
}

#[tokio::test]
async fn shows_the_column_under_its_own_key() {
    let app = app_with(two_ways()).await;
    let (code, body) = app.post(PRODUCTS, product("a", "published")).await;
    assert_eq!(code, StatusCode::CREATED, "{body}");
    assert_eq!(body["badge"], "published", "{body}");
    let (_, list) = app.get(PRODUCTS).await;
    assert_eq!(list["rows"][0]["badge"], "published", "{list}");
    let (_, one) = app.get(&format!("{PRODUCTS}/1")).await;
    assert_eq!(one["badge"], "published", "{one}");
    assert_eq!(one["status"], "published", "{one}");
}

#[tokio::test]
async fn writes_only_what_the_form_has() {
    let app = app_with(two_ways()).await;
    let (code, body) = app
        .post(
            PRODUCTS,
            json!({ "name": "a", "price": 1, "status": "draft", "badge": "published" }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{body}");
    assert_eq!(body["status"], "draft", "{body}");
    assert_eq!(body["badge"], "draft", "{body}");
    let (code, body) = app
        .patch(&format!("{PRODUCTS}/1"), json!({ "badge": "published" }))
        .await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "draft", "{body}");
    let (_, body) = app
        .patch(&format!("{PRODUCTS}/1"), json!({ "status": "published" }))
        .await;
    assert_eq!(body["badge"], "published", "{body}");
}

#[tokio::test]
async fn sorts_filters_and_searches_the_real_column() {
    let app = app_with(two_ways()).await;
    for (name, status) in [("a", "published"), ("b", "draft"), ("c", "published")] {
        app.post(PRODUCTS, product(name, status)).await;
    }
    let names = |list: &serde_json::Value| -> Vec<String> {
        list["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_string())
            .collect()
    };
    let (code, list) = app.get(&format!("{PRODUCTS}?sort=badge")).await;
    assert_eq!(code, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["b", "a", "c"]);
    let (_, list) = app.get(&format!("{PRODUCTS}?sort=-badge")).await;
    assert_eq!(names(&list)[2], "b");
    let (_, list) = app.get(&format!("{PRODUCTS}?f.badge=draft")).await;
    assert_eq!(names(&list), ["b"]);
    let (code, _) = app.get(&format!("{PRODUCTS}?f.badge=nope")).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, list) = app.get(&format!("{PRODUCTS}?q=publi")).await;
    assert_eq!(names(&list), ["c", "a"]);
}

#[tokio::test]
async fn is_exported_under_its_label() {
    let app = app_with(two_ways().exportable()).await;
    app.post(PRODUCTS, product("a", "published")).await;
    let (code, text) = csv(&app, "").await;
    assert_eq!(code, StatusCode::OK);
    let head = text.lines().next().unwrap();
    assert!(head.contains("State"), "{text}");
    assert!(text.contains("Published"), "{text}");
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let ctx = context().await;
    let with = |field: Field| {
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name"))
            .field(Field::select("status", &[("a", "A")]))
            .field(field)
    };
    for (field, said) in [
        (
            Field::text("x").for_column("missing"),
            "isn't a column of the table",
        ),
        (Field::text("x").for_column("x"), "names the field itself"),
        (Field::text("x").for_column("name").default("n"), "default"),
        (
            Field::text("x").for_column("name").inline_editable(),
            "edited inline",
        ),
        (
            Field::status("x").neutral(&["a"]).for_column("price"),
            "needs a text",
        ),
        (
            Field::password("x", |p| Ok(p.into())).for_column("name"),
            "isn't stored",
        ),
        (
            Field::text("x").for_column("name").unique(),
            "can't be `unique`",
        ),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(with(field))
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(refused.contains(said), "{said}: {refused}");
    }
    // A column whose own field shows another is no column to read.
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").for_column("description"))
                .field(Field::text("x").for_column("name")),
        )
        .resource(categories_resource())
        .mount(Router::new(), &ctx)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(refused.contains("shows another column"), "{refused}");
}

#[tokio::test]
async fn is_hidden_with_the_column_it_shows() {
    let ctx = context().await;
    let active_admin = |resource: Resource| {
        let router = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap();
        App { router }
    };
    let declared = |hidden: bool| {
        let status = Field::select("status", &[("draft", "Draft")]);
        let status = if hidden {
            status.visible_if(|_, _| async { false })
        } else {
            status
        };
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name"))
            .field(Field::number("price"))
            .field(status)
            .field(
                Field::status("badge")
                    .neutral(&["draft"])
                    .for_column("status"),
            )
    };
    let (code, body) = active_admin(declared(false))
        .post(PRODUCTS, product("a", "draft"))
        .await;
    assert_eq!(code, StatusCode::CREATED, "{body}");

    let (_, list) = active_admin(declared(true)).get(PRODUCTS).await;
    let row = &list["rows"][0];
    assert_eq!(row["name"], "a", "{list}");
    assert!(row.get("status").is_none(), "{list}");
    assert!(row.get("badge").is_none(), "{list}");
}
