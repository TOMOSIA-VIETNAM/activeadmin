//! Lists saved under a name.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, products_resource, App};

mod admin_views {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_views")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub resource: String,
        pub name: String,
        pub owner_pid: String,
        pub shared: bool,
        pub query: String,
        pub columns: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

async fn app() -> (App, AppContext) {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_views::Entity);
    ctx.db.execute(&table).await.unwrap();
    // Viewers may look, and nothing else.
    let products = products_resource()
        .authorize(|_, pid, action| async move { pid != "viewer" || action == Action::Read });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories_resource())
        .saved_views::<admin_views::Entity, admin_views::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

const VIEWS: &str = "/admin/api/resources/products/views";

async fn save(app: &App, user: &str, body: Value) -> (StatusCode, Value) {
    app.as_user(user, "POST", VIEWS, Some(body)).await
}

fn names(body: &Value) -> Vec<&str> {
    body["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn keeps_a_list_as_it_is() {
    let (app, _) = app().await;
    let (code, view) = save(
        &app,
        "ann",
        json!({
            "name": "  Drafts, dear first ",
            "query": "q=a&sort=-price&f.status=draft",
            "columns": { "hidden": ["price"], "order": ["name"] },
        }),
    )
    .await;
    assert_eq!(code, StatusCode::CREATED, "{view}");
    assert_eq!(view["name"], "Drafts, dear first");
    assert_eq!(view["shared"], false);
    assert_eq!(view["mine"], true);

    let (_, got) = app.as_user("ann", "GET", VIEWS, None).await;
    assert_eq!(got["views"][0]["query"], "q=a&sort=-price&f.status=draft");
    assert_eq!(got["views"][0]["columns"]["hidden"], json!(["price"]));
}

#[tokio::test]
async fn is_private_until_shared() {
    let (app, _) = app().await;
    let (_, mine) = save(&app, "ann", json!({ "name": "Mine", "query": "q=x" })).await;
    save(
        &app,
        "ann",
        json!({ "name": "Ours", "query": "q=y", "shared": true }),
    )
    .await;

    let (_, bob) = app.as_user("bob", "GET", VIEWS, None).await;
    assert_eq!(names(&bob), ["Ours"]);
    assert_eq!(bob["views"][0]["mine"], false);
    let (_, ann) = app.as_user("ann", "GET", VIEWS, None).await;
    assert_eq!(names(&ann), ["Mine", "Ours"]);

    // Nobody else changes or removes what isn't theirs, shared or not.
    let url = format!("{VIEWS}/{}", mine["id"]);
    let (code, _) = app
        .as_user("bob", "PATCH", &url, Some(json!({ "name": "Bob's" })))
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = app.as_user("bob", "DELETE", &url, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (_, ann) = app.as_user("ann", "GET", VIEWS, None).await;
    assert_eq!(names(&ann), ["Mine", "Ours"]);
}

#[tokio::test]
async fn is_renamed_shared_and_deleted_by_its_owner() {
    let (app, _) = app().await;
    let (_, view) = save(&app, "ann", json!({ "name": "Old", "query": "q=x" })).await;
    let url = format!("{VIEWS}/{}", view["id"]);
    let (code, renamed) = app
        .as_user(
            "ann",
            "PATCH",
            &url,
            Some(json!({ "name": "New", "shared": true })),
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["name"], "New");
    assert_eq!(renamed["shared"], true);
    let (_, bob) = app.as_user("bob", "GET", VIEWS, None).await;
    assert_eq!(names(&bob), ["New"]);

    let (code, _) = app.as_user("ann", "DELETE", &url, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (_, ann) = app.as_user("ann", "GET", VIEWS, None).await;
    assert!(names(&ann).is_empty());
}

#[tokio::test]
async fn is_shared_only_by_those_who_may_change_the_resource() {
    let (app, _) = app().await;
    let (code, own) = save(&app, "viewer", json!({ "name": "Mine", "query": "" })).await;
    assert_eq!(code, StatusCode::CREATED, "{own}");
    let (code, _) = save(
        &app,
        "viewer",
        json!({ "name": "For all", "query": "", "shared": true }),
    )
    .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = app
        .as_user(
            "viewer",
            "PATCH",
            &format!("{VIEWS}/{}", own["id"]),
            Some(json!({ "shared": true })),
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn needs_a_name_and_a_short_enough_address() {
    let (app, _) = app().await;
    for body in [
        json!({ "name": "  ", "query": "q=x" }),
        json!({ "query": "q=x" }),
        json!({ "name": "x".repeat(81), "query": "" }),
        json!({ "name": "Long", "query": "q=".to_string() + &"a".repeat(4000) }),
    ] {
        let (code, error) = save(&app, "ann", body.clone()).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{body}: {error}");
    }
}

#[tokio::test]
async fn belongs_to_the_resource_it_was_saved_on() {
    let (app, _) = app().await;
    let (_, view) = save(&app, "ann", json!({ "name": "Mine", "query": "" })).await;
    let other = format!("/admin/api/resources/categories/views/{}", view["id"]);
    let (code, _) = app.as_user("ann", "DELETE", &other, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (_, categories) = app
        .as_user("ann", "GET", "/admin/api/resources/categories/views", None)
        .await;
    assert!(names(&categories).is_empty());
    let (code, _) = app
        .as_user("ann", "GET", "/admin/api/resources/nope/views", None)
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn is_off_without_a_table_and_told_to_the_interface() {
    let ctx = context().await;
    let plain = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource())
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (code, _) = plain.as_user("ann", "GET", VIEWS, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (_, meta) = plain.as_user("ann", "GET", "/admin/api/meta", None).await;
    assert!(meta["resources"][0].get("views").is_none());

    let (app, _) = app().await;
    let (_, meta) = app.as_user("viewer", "GET", "/admin/api/meta", None).await;
    let products = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap();
    assert_eq!(products["views"]["share"], false, "{products}");
}

#[tokio::test]
async fn refuses_a_table_without_what_it_needs() {
    let ctx = context().await;
    // The history table has no `resource` column.
    let table = Schema::new(DbBackend::Sqlite)
        .create_table_from_entity(crate::support::admin_changes::Entity);
    ctx.db.execute(&table).await.unwrap();
    let refused = ActiveAdmin::new("Test").open_by_default()
        .resource(products_resource())
        .resource(categories_resource())
        .saved_views::<crate::support::admin_changes::Entity, crate::support::admin_changes::ActiveModel>()
        .mount(Router::new(), &ctx)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(refused.contains("saved views: no column"), "{refused}");
}
