//! A resource with one record.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, products, App, PRODUCTS};

fn settings() -> Resource {
    Resource::singleton::<products::Entity, products::ActiveModel>("products", "Settings")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status"))
}

fn body(name: &str) -> serde_json::Value {
    json!({ "name": name, "price": 1, "status": "draft" })
}

#[tokio::test]
async fn is_told_to_the_interface() {
    let app = app_with(settings()).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let resource = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap();
    assert_eq!(resource["singleton"], true, "{resource}");
    assert_eq!(resource["can"]["delete"], false, "{resource}");
    let other = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "categories")
        .unwrap();
    assert_eq!(other["singleton"], false);
}

#[tokio::test]
async fn names_its_record_once_there_is_one() {
    let app = app_with(settings()).await;
    let (code, one) = app.get(&format!("{PRODUCTS}/single")).await;
    assert_eq!(code, StatusCode::OK, "{one}");
    assert!(one["id"].is_null(), "{one}");

    let (code, made) = app.post(PRODUCTS, body("first")).await;
    assert_eq!(code, StatusCode::CREATED, "{made}");
    let (_, one) = app.get(&format!("{PRODUCTS}/single")).await;
    assert_eq!(one["id"], made["id"], "{one}");

    let (code, saved) = app
        .patch(
            &format!("{PRODUCTS}/{}", made["id"]),
            json!({ "name": "again" }),
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["name"], "again");
}

#[tokio::test]
async fn has_room_for_one_record() {
    let app = app_with(settings()).await;
    let (code, _) = app.post(PRODUCTS, body("first")).await;
    assert_eq!(code, StatusCode::CREATED);
    let (code, refused) = app.post(PRODUCTS, body("second")).await;
    assert_ne!(code, StatusCode::CREATED, "{refused}");
    assert!(refused.to_string().contains("only be one"), "{refused}");
}

#[tokio::test]
async fn has_no_list_export_or_deleting() {
    let app = app_with(settings()).await;
    let (_, made) = app.post(PRODUCTS, body("first")).await;
    let (code, _) = app.get(PRODUCTS).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = app.get(&format!("{PRODUCTS}/export")).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = app.delete(&format!("{PRODUCTS}/{}", made["id"])).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = app
        .post(
            &format!("{PRODUCTS}/bulk-delete"),
            json!({ "ids": [made["id"]] }),
        )
        .await;
    assert_ne!(code, StatusCode::OK);
    let (code, one) = app.get(&format!("{PRODUCTS}/single")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(one["id"], made["id"], "{one}");
}

#[tokio::test]
async fn is_only_a_singleton_if_declared() {
    let app = app_with(
        Resource::new::<products::Entity, products::ActiveModel>("products", "P")
            .field(Field::text("name")),
    )
    .await;
    let (code, _) = app.get(&format!("{PRODUCTS}/single")).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn keeps_to_who_may_reach_it() {
    let ctx = context().await;
    let active_admin = |rule: bool| {
        let resource =
            settings().authorize(move |_, _, action| async move { rule || action == Action::Read });
        App {
            router: ActiveAdmin::new("Test")
                .open_by_default()
                .resource(resource)
                .resource(categories_resource())
                .authorize(|_, _| async { true })
                .mount(Router::new(), &ctx)
                .unwrap(),
        }
    };
    let (code, _) = active_admin(false).post(PRODUCTS, body("a")).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = active_admin(true).post(PRODUCTS, body("a")).await;
    assert_eq!(code, StatusCode::CREATED);
    let (code, one) = active_admin(false).get(&format!("{PRODUCTS}/single")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(one["id"], 1);
}

#[tokio::test]
async fn refuses_what_only_a_list_has() {
    let ctx = context().await;
    for (resource, said) in [
        (settings().exportable(), "no list to export"),
        (settings().duplicable(), "can't be duplicated"),
        (settings().bulk_editable(&["name"]), "bulk"),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
