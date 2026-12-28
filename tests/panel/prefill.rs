//! Filling the form for a new record from a link. The interface does the
//! filling, so here it's which fields a link may fill.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::Router;
use serde_json::{json, Value};

use crate::support::{app_with, categories_resource, context, products, products_resource, App};

async fn fillable(app: &App, user: &str) -> Value {
    let (_, meta) = app.as_user(user, "GET", "/admin/api/meta", None).await;
    meta["resources"][0]["prefill"].clone()
}

fn product() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn offers_only_the_declared_fields() {
    let app = app_with(products_resource()).await;
    assert_eq!(fillable(&app, "admin").await, json!([]));

    let app = app_with(products_resource().prefillable(&["price", "name"])).await;
    assert_eq!(fillable(&app, "admin").await, json!(["price", "name"]));
}

#[tokio::test]
async fn offers_nothing_to_those_who_may_not_create() {
    let resource = products_resource()
        .prefillable(&["name"])
        .authorize(|_, pid, action| async move { pid == "admin" || action == Action::Read });
    let app = app_with(resource).await;
    assert_eq!(fillable(&app, "admin").await, json!(["name"]));
    assert_eq!(fillable(&app, "staff").await, json!([]));
}

#[tokio::test]
async fn leaves_out_links_to_what_the_user_may_not_read() {
    let ctx = context().await;
    let categories = categories_resource().authorize(|_, pid, _| async move { pid == "admin" });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().prefillable(&["name", "category_id"]))
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    assert_eq!(
        fillable(&app, "admin").await,
        json!(["name", "category_id"])
    );
    assert_eq!(fillable(&app, "staff").await, json!(["name"]));
}

#[tokio::test]
async fn refuses_what_a_link_must_not_or_cannot_fill() {
    let ctx = context().await;
    let refused = |field: Field, key: &str| {
        let resource = product().field(field).prefillable(&[key]);
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    for (field, key) in [
        (Field::text("name"), "nope"),
        (
            Field::password("name", |plain| Ok(plain.to_string())),
            "name",
        ),
        (Field::file("name"), "name"),
        (Field::rich_text("name"), "name"),
        (Field::text("name").readonly(), "name"),
        (Field::text("name").hide_on_form(), "name"),
    ] {
        let message = refused(field, key);
        assert!(message.contains(&format!("`{key}`")), "{message}");
    }
}
