//! The Edit form saving by itself, and one history entry for each session.

use activeadmin::Mount;
use std::time::Duration;

use activeadmin::{Action, ActiveAdmin, Field, Nested, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, categories_resource, context, item, products_resource, App, PRODUCTS,
};

mod admin_versions {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_versions")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub resource: String,
        pub record_id: String,
        pub user_pid: String,
        pub snapshot: Json,
        #[sea_orm(default_expr = "Expr::current_timestamp()")]
        pub created_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const SESSION: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";
const WAIT: Duration = Duration::from_secs(3);

fn autosaved() -> Resource {
    products_resource()
        .autosave(WAIT)
        .versions(10)
        .authorize(|_, pid, action| async move { pid != "viewer" || action == Action::Read })
}

async fn app(resource: Resource, history: bool) -> (App, AppContext) {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_versions::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let mut active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .versions::<admin_versions::Entity, admin_versions::ActiveModel>()
        .authorize(|_, _| async { true });
    if history {
        active_admin = active_admin.history::<admin_changes::Entity, admin_changes::ActiveModel>();
    }
    let router = active_admin.mount(Router::new(), &ctx).unwrap();
    (App { router }, ctx)
}

async fn made(app: &App) -> String {
    let body = Some(item("First", "draft"));
    let (code, row) = app.as_user("ann", "POST", PRODUCTS, body).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    format!("{PRODUCTS}/{}", row["id"])
}

async fn patch(app: &App, user: &str, record: &str, body: Value) -> (StatusCode, Value) {
    app.as_user(user, "PATCH", record, Some(body)).await
}

async fn auto(app: &App, user: &str, record: &str, session: &str, mut body: Value) {
    body["_autosave"] = session.into();
    let (code, row) = patch(app, user, record, body).await;
    assert_eq!(code, StatusCode::OK, "{row}");
}

async fn list(app: &App, record: &str, what: &str) -> Vec<Value> {
    let url = format!("{record}/{what}");
    let (code, list) = app.as_user("ann", "GET", &url, None).await;
    assert_eq!(code, StatusCode::OK, "{list}");
    list.as_array().unwrap().clone()
}

/// What each update in the history changed, newest first.
async fn updates(app: &App, record: &str) -> Vec<Value> {
    let entries = list(app, record, "history").await;
    entries
        .iter()
        .filter(|entry| entry["action"] == "update")
        .map(|entry| entry["changes"].clone())
        .collect()
}

#[tokio::test]
async fn one_session_is_one_history_entry_and_one_version() {
    for history in [true, false] {
        let (app, _) = app(autosaved(), history).await;
        let record = made(&app).await;
        auto(&app, "ann", &record, SESSION, json!({ "name": "Fir" })).await;
        auto(&app, "ann", &record, SESSION, json!({ "name": "Second" })).await;
        auto(&app, "ann", &record, SESSION, json!({ "price": 5 })).await;
        // As created, and as the session left it.
        let versions = list(&app, &record, "versions").await;
        assert_eq!(versions.len(), 2, "{versions:?}");
        assert!(!json!(versions).to_string().contains(SESSION));
        if !history {
            continue;
        }
        assert_eq!(
            updates(&app, &record).await,
            [json!({ "name": ["First", "Second"], "price": [1, 5] })]
        );
        let entries = list(&app, &record, "history").await;
        assert_eq!(entries[0]["revertible"], true, "{entries:?}");
        let url = format!("{record}/history/{}/revert", entries[0]["id"]);
        let (code, row) = app.as_user("ann", "POST", &url, None).await;
        assert_eq!(code, StatusCode::OK, "{row}");
        assert_eq!((&row["name"], &row["price"]), (&json!("First"), &json!(1)));
    }
}

#[tokio::test]
async fn a_field_put_back_drops_out_of_the_entry() {
    let (app, _) = app(autosaved(), true).await;
    let record = made(&app).await;
    auto(
        &app,
        "ann",
        &record,
        SESSION,
        json!({ "name": "Typo", "price": 2 }),
    )
    .await;
    auto(&app, "ann", &record, SESSION, json!({ "name": "First" })).await;
    assert_eq!(updates(&app, &record).await, [json!({ "price": [1, 2] })]);
    // With nothing left, the entry still says the record was edited.
    auto(&app, "ann", &record, SESSION, json!({ "price": 1 })).await;
    assert_eq!(updates(&app, &record).await, [json!({})]);
}

#[tokio::test]
async fn only_the_same_persons_latest_entry_of_that_session_is_added_to() {
    let (app, ctx) = app(autosaved(), true).await;
    let record = made(&app).await;
    let other = made(&app).await;
    auto(&app, "ann", &record, SESSION, json!({ "name": "A" })).await;
    // Another record, another session, another person.
    auto(&app, "ann", &other, SESSION, json!({ "name": "A" })).await;
    auto(&app, "ann", &record, OTHER, json!({ "name": "B" })).await;
    auto(&app, "bob", &record, OTHER, json!({ "name": "C" })).await;
    assert_eq!(updates(&app, &record).await.len(), 3);
    assert_eq!(updates(&app, &other).await.len(), 1);
    // A save that isn't an autosave can't be added to, and ends the session's.
    let (code, _) = patch(&app, "bob", &record, json!({ "name": "D" })).await;
    assert_eq!(code, StatusCode::OK);
    auto(&app, "bob", &record, OTHER, json!({ "name": "E" })).await;
    assert_eq!(updates(&app, &record).await.len(), 5);
    // Changed behind the panel's back: folding would hide what was there.
    let sql = "UPDATE products SET name = 'Elsewhere'";
    ctx.db.execute_unprepared(sql).await.unwrap();
    auto(&app, "bob", &record, OTHER, json!({ "name": "F" })).await;
    let updates = updates(&app, &record).await;
    assert_eq!(updates.len(), 6, "{updates:?}");
    assert_eq!(updates[0], json!({ "name": ["Elsewhere", "F"] }));
}

#[tokio::test]
async fn a_form_opened_on_an_older_record_is_refused() {
    let locked = Resource::new::<
        crate::support::products::Entity,
        crate::support::products::ActiveModel,
    >("products", "Products")
    .field(Field::text("name"))
    .field(Field::text("status"))
    .lock_version("price")
    .autosave(WAIT);
    let (app, _) = app(locked, true).await;
    let record = made(&app).await;
    let (_, row) = app.as_user("ann", "GET", &record, None).await;
    let seen = row["_version"].clone();
    auto(
        &app,
        "ann",
        &record,
        SESSION,
        json!({ "name": "A", "_version": seen }),
    )
    .await;
    let stale = json!({ "name": "B", "_version": seen, "_autosave": SESSION });
    let (code, said) = patch(&app, "ann", &record, stale).await;
    assert_eq!(code, StatusCode::CONFLICT, "{said}");
}

#[tokio::test]
async fn refusals_write_nothing() {
    let (app, _) = app(autosaved(), true).await;
    let record = made(&app).await;
    let body = |value: Value| json!({ "name": "X", "_autosave": value });
    let (code, _) = patch(&app, "viewer", &record, body(SESSION.into())).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let missing = format!("{PRODUCTS}/999");
    let (code, _) = patch(&app, "ann", &missing, body(SESSION.into())).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    for wrong in [
        json!("short"),
        json!(7),
        json!("not an id, but long enough"),
    ] {
        let (code, said) = patch(&app, "ann", &record, body(wrong)).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
        assert!(said["errors"]["_autosave"].is_string(), "{said}");
    }
    let bad = json!({ "name": "", "_autosave": SESSION });
    let (code, said) = patch(&app, "ann", &record, bad).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert!(said["errors"]["name"].is_string(), "{said}");
    assert!(updates(&app, &record).await.is_empty());

    // Nor on a resource that doesn't declare it.
    let (app, _) = self::app(products_resource(), true).await;
    let record = made(&app).await;
    let (code, said) = patch(&app, "ann", &record, body(SESSION.into())).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
}

#[tokio::test]
async fn the_form_is_told_what_saves_by_itself() {
    let resource = products_resource()
        .field(Field::boolean("notify").virtual_input())
        .autosave(WAIT)
        .authorize(|_, pid, action| async move { pid != "viewer" || action == Action::Read });
    let (app, _) = app(resource, true).await;
    let told = |meta: Value| {
        let resources = meta["resources"].as_array().unwrap().clone();
        let products = resources.into_iter().find(|r| r["name"] == "products");
        products.unwrap()["autosave"].clone()
    };
    let (_, meta) = app.as_user("ann", "GET", "/admin/api/meta", None).await;
    let fields = ["name", "price", "status", "description", "category_id"];
    assert_eq!(told(meta), json!({ "after": 3000, "fields": fields }));
    // Nothing for who may not edit.
    let (_, meta) = app.as_user("viewer", "GET", "/admin/api/meta", None).await;
    assert!(told(meta).is_null());
}

#[tokio::test]
async fn mount_refuses_what_cannot_be_saved_by_itself() {
    let ctx = context().await;
    for (resource, said) in [
        (products_resource().autosave(Duration::ZERO), "delay"),
        (
            products_resource().autosave(Duration::from_secs(u64::MAX)),
            "delay",
        ),
        (
            products_resource().autosave(WAIT).confirm_on_save(),
            "confirm_on_save",
        ),
        (
            categories_resource()
                .has_many("products", "category_id")
                .nested(Nested::on_form())
                .autosave(WAIT),
            "nested forms",
        ),
        (
            Resource::new::<
                crate::support::categories::Entity,
                crate::support::categories::ActiveModel,
            >("names", "Names")
            .field(Field::text("name").readonly())
            .autosave(WAIT),
            "no field",
        ),
    ] {
        let mut active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource);
        if said == "nested forms" {
            active_admin = active_admin.resource(products_resource());
        }
        let refused = active_admin
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
