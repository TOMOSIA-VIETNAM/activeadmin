use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Discreet, DiscreetLink, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, products, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select("status", &[("draft", "Draft")]))
}

#[tokio::test]
async fn adds_details_only_to_an_individual_read() {
    let app = app_with(products().discreet(&[
        Discreet::Id,
        Discreet::Timestamps,
        Discreet::Link(DiscreetLink::new("guide", "Guide", "/help/products").icon("file")),
        Discreet::Link(DiscreetLink::for_record("public", "Public page", |row| {
            Some(format!("/products/{}", row["id"].as_i64()?))
        })),
        Discreet::Link(DiscreetLink::for_record("unsafe", "Unsafe", |_| {
            Some("/\\elsewhere.example".into())
        })),
    ]))
    .await;
    let (status, created) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(created.get("_discreet").is_none());
    let id = created["id"].as_i64().unwrap();
    let url = format!("{PRODUCTS}/{id}");
    let (status, row) = app.get(&url).await;
    assert_eq!(status, StatusCode::OK);
    let details = row["_discreet"].as_array().unwrap();
    assert!(row.get("created_at").is_none());
    assert_eq!(details.len(), 4);
    assert_eq!(details[0], json!({ "kind": "id" }));
    assert_eq!(details[1]["values"][0]["key"], "created_at");
    assert!(details[1]["values"][0]["value"].is_string());
    assert_eq!(details[2]["url"], "/help/products");
    assert_eq!(details[2]["icon"], "file");
    assert_eq!(details[3]["url"], format!("/products/{id}"));
    assert!(app.get(PRODUCTS).await.1["rows"][0]
        .get("_discreet")
        .is_none());
    assert!(app
        .patch(&url, json!({"name": "Trackpad"}))
        .await
        .1
        .get("_discreet")
        .is_none());
}

#[tokio::test]
async fn heading_observes_timestamp_and_link_field_visibility() {
    let app = app_with(
        products()
            .field(Field::datetime("created_at").visible_if(|_, pid| async move { pid == "admin" }))
            .field(Field::textarea("description").visible_when(|_| false))
            .discreet(&[
                Discreet::Timestamps,
                Discreet::Link(DiscreetLink::for_record("details", "Details", |row| {
                    row["description"].as_str().map(|_| "/details".to_string())
                })),
            ]),
    )
    .await;
    let (_, created) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft", "description": "Hidden" }),
        )
        .await;
    let url = format!("{PRODUCTS}/{}", created["id"]);
    let (_, admin) = app.get(&url).await;
    assert_eq!(admin["_discreet"].as_array().unwrap().len(), 1);
    assert_eq!(admin["_discreet"][0]["kind"], "timestamps");
    let (status, staff) = app.as_user("staff", "GET", &url, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(staff.get("_discreet").is_none());
    assert!(staff.get("created_at").is_none());
}

#[tokio::test]
async fn refuses_invalid_heading_declarations_at_mount() {
    let ctx = context().await;
    for (items, why) in [
        (vec![Discreet::Timestamps], "need a timestamp column"),
        (vec![Discreet::Id, Discreet::Id], "declared twice"),
        (
            vec![Discreet::Link(DiscreetLink::new(
                "bad.key", "Guide", "/help",
            ))],
            "invalid discreet link key",
        ),
        (
            vec![Discreet::Link(DiscreetLink::new("guide", "", "/help"))],
            "needs a label",
        ),
        (
            vec![Discreet::Link(DiscreetLink::new(
                "guide",
                "Guide",
                "/\\elsewhere.example",
            ))],
            "needs a site path",
        ),
        (
            vec![Discreet::Link(DiscreetLink::new(
                "guide",
                "Guide",
                "javascript:alert(1)",
            ))],
            "needs a site path",
        ),
    ] {
        let Err(error) = ActiveAdmin::new("Heading")
            .open_by_default()
            .resource(categories_resource().discreet(&items))
            .mount(Router::new(), &ctx)
        else {
            panic!("mounted invalid heading declaration: {why}");
        };
        assert!(error.to_string().contains(why), "{error}");
    }
}
