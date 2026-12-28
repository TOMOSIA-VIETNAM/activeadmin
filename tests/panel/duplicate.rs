//! Starting a new record from another. The interface fills the form and saves it
//! with an ordinary create, so here it's what gets copied.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    app_with, context, documents, products, products_resource, App, CATEGORIES, DOCUMENTS,
};

fn product() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

async fn copied(app: &App, user: &str) -> Value {
    let (_, meta) = app.as_user(user, "GET", "/admin/api/meta", None).await;
    meta["resources"][0]["duplicate"].clone()
}

#[tokio::test]
async fn says_which_fields_a_copy_starts_with() {
    let resource = product()
        .field(Field::text("name").unique())
        .field(Field::number("price"))
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::textarea("description").readonly())
        .field(Field::number("category_id").hide_on_form())
        .field(Field::datetime("created_at"))
        .duplicable()
        .duplicate_except(&["status"]);
    let app = app_with(resource).await;
    assert_eq!(copied(&app, "admin").await, json!(["price"]));
}

#[tokio::test]
async fn is_offered_only_when_declared_to_those_who_may_create() {
    let app = app_with(products_resource()).await;
    assert_eq!(copied(&app, "admin").await, Value::Null);

    let resource = products_resource()
        .duplicable()
        .authorize(|_, pid, action| async move { pid == "admin" || action == Action::Read });
    let app = app_with(resource).await;
    assert!(copied(&app, "admin").await.is_array());
    assert_eq!(copied(&app, "staff").await, Value::Null);
}

#[tokio::test]
async fn leaves_out_links_to_what_the_user_may_not_read() {
    let ctx = context().await;
    let categories =
        crate::support::categories_resource().authorize(|_, pid, _| async move { pid == "admin" });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().duplicable())
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let has_category = |fields: Value| fields.as_array().unwrap().contains(&json!("category_id"));
    assert!(has_category(copied(&app, "admin").await));
    assert!(!has_category(copied(&app, "staff").await));
    assert_eq!(app.get(CATEGORIES).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_copied_file_outlives_the_record_it_came_from() {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(Field::file("attachment"))
        .duplicable();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let path = app.upload("a.txt", b"kept").await;
    let record = json!({ "name": "A", "attachment": path });
    let (_, original) = app.post(DOCUMENTS, record.clone()).await;
    let (status, copy) = app.post(DOCUMENTS, record).await;
    assert_eq!(status, StatusCode::CREATED, "{copy}");

    app.delete(&format!("{DOCUMENTS}/{}", original["id"])).await;
    let file = format!("{DOCUMENTS}/{}/files/attachment", copy["id"]);
    let (status, _, body) = app.raw("GET", &file, "admin", Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"kept");
}

#[tokio::test]
async fn refuses_a_wrong_declaration() {
    let ctx = context().await;
    let mounts = |resource: Resource| {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .is_ok()
    };
    let named = || product().field(Field::text("name"));
    assert!(mounts(named().duplicable().duplicate_except(&["name"])));
    assert!(!mounts(named().duplicable().duplicate_except(&["nope"])));
    assert!(!mounts(named().duplicate_except(&["name"])));
}
