//! Roles kept in the database.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, app_with, categories_resource, context, products_resource, App, PRODUCTS,
};

pub mod admin_roles {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_roles")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub superadmin: bool,
        pub permissions: Json,
        pub members: Json,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const ROLES: &str = "/admin/api/roles";

async fn panel(products: activeadmin::Resource) -> App {
    let (app, _) = panel_with_db(products).await;
    app
}

async fn panel_with_db(products: activeadmin::Resource) -> (App, loco_rs::app::AppContext) {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_roles::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories_resource())
        .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

async fn make(app: &App, role: Value) -> i64 {
    let (status, made) = app.post(ROLES, role).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    made["id"].as_i64().unwrap()
}

fn editor() -> Value {
    json!({
        "name": "Editors",
        "permissions": {
            "products": {
                "actions": ["read", "update", "create"],
                "hidden": ["description"],
                "readonly": ["price"],
            },
        },
        "members": ["ann"],
    })
}

async fn as_ann(app: &App, method: &str, url: &str, body: Option<Value>) -> (StatusCode, Value) {
    app.as_user("ann", method, url, body).await
}

#[tokio::test]
async fn until_someone_is_a_superadmin_everyone_is_one() {
    let app = panel(products_resource()).await;
    let (status, found) = as_ann(&app, "GET", ROLES, None).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found["open"], true);
    // The matrix lists every resource and its fields.
    let products = &found["resources"][0];
    assert_eq!(products["name"], "products");
    assert!(products["fields"].as_array().unwrap().len() >= 5);
    let (status, _) = as_ann(&app, "GET", PRODUCTS, None).await;
    assert_eq!(status, StatusCode::OK);
    let meta = as_ann(&app, "GET", "/admin/api/meta", None).await.1;
    assert_eq!(meta["roles"], true);
}

#[tokio::test]
async fn a_role_limits_resources_actions_and_fields() {
    let app = panel(products_resource()).await;
    let id = app.product("Mouse", 5).await;
    make(
        &app,
        json!({ "name": "Admins", "superadmin": true, "members": ["admin"] }),
    )
    .await;
    // Nobody in a role may do anything, and the roles are not theirs.
    assert!(as_ann(&app, "GET", PRODUCTS, None)
        .await
        .0
        .is_client_error());
    assert_eq!(
        as_ann(&app, "GET", ROLES, None).await.0,
        StatusCode::FORBIDDEN
    );
    let meta = as_ann(&app, "GET", "/admin/api/meta", None).await.1;
    assert_eq!(meta["roles"], false);
    assert_eq!(meta["resources"], json!([]));

    make(&app, editor()).await;
    let (status, list) = as_ann(&app, "GET", PRODUCTS, None).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(list["rows"][0].get("description").is_none(), "{list}");
    assert_eq!(list["rows"][0]["name"], "Mouse");
    // Categories were not granted.
    let (status, _) = as_ann(&app, "GET", "/admin/api/resources/categories", None).await;
    assert!(status.is_client_error());
    // The menu has only what they may read.
    let meta = as_ann(&app, "GET", "/admin/api/meta", None).await.1;
    let names: Vec<_> = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["products"]);

    // A read-only field is not changed, the others are.
    let url = format!("{PRODUCTS}/{id}");
    let (status, saved) = as_ann(
        &app,
        "PATCH",
        &url,
        Some(json!({ "name": "Rat", "price": 99 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let now = app.get(&url).await.1;
    assert_eq!(
        (now["name"].clone(), now["price"].clone()),
        (json!("Rat"), json!(5))
    );
    // No delete.
    assert_eq!(
        as_ann(&app, "DELETE", &url, None).await.0,
        StatusCode::FORBIDDEN
    );
    // A superadmin sees everything.
    assert!(app.get(&url).await.1.get("description").is_some());
}

#[tokio::test]
async fn changes_to_a_role_count_at_once_and_are_written_to_the_history() {
    let (app, ctx) = panel_with_db(products_resource()).await;
    make(
        &app,
        json!({ "name": "Admins", "superadmin": true, "members": ["admin"] }),
    )
    .await;
    let role = make(&app, editor()).await;
    assert_eq!(as_ann(&app, "GET", PRODUCTS, None).await.0, StatusCode::OK);

    let mut changed = editor();
    changed["permissions"] = json!({ "categories": { "actions": ["read"] } });
    let (status, body) = app.put(&format!("{ROLES}/{role}"), changed).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(as_ann(&app, "GET", PRODUCTS, None)
        .await
        .0
        .is_client_error());
    assert_eq!(
        as_ann(&app, "GET", "/admin/api/resources/categories", None)
            .await
            .0,
        StatusCode::OK
    );

    let entries = <admin_changes::Entity as sea_orm::EntityTrait>::find()
        .all(&ctx.db)
        .await
        .unwrap();
    let actions: Vec<_> = entries
        .iter()
        .map(|e| (e.subject_table.as_str(), e.action.as_str()))
        .collect();
    assert_eq!(
        actions,
        [
            ("admin_roles", "create"),
            ("admin_roles", "create"),
            ("admin_roles", "update")
        ]
    );

    let (status, _) = app.delete(&format!("{ROLES}/{role}")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let removed = <admin_changes::Entity as sea_orm::EntityTrait>::find()
        .all(&ctx.db)
        .await
        .unwrap()
        .pop()
        .unwrap();
    let was = serde_json::to_string(&removed.changes).unwrap();
    assert!(
        was.contains("Editors") && was.contains("categories"),
        "{was}"
    );
}

#[tokio::test]
async fn it_comes_on_top_of_what_the_resource_itself_says() {
    let products =
        products_resource().authorize(|_, _, action| async move { action != Action::Delete });
    let app = panel(products).await;
    let id = app.product("Mouse", 5).await;
    make(
        &app,
        json!({
            "name": "Everything",
            "superadmin": false,
            "permissions": { "products": { "actions": ["read", "update", "create", "delete"] } },
            "members": ["ann", "admin"],
        }),
    )
    .await;
    make(
        &app,
        json!({ "name": "Admins", "superadmin": true, "members": ["admin"] }),
    )
    .await;
    let url = format!("{PRODUCTS}/{id}");
    assert_eq!(
        as_ann(&app, "DELETE", &url, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(as_ann(&app, "GET", &url, None).await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_last_superadmin_stays() {
    let app = panel(products_resource()).await;
    let boss = make(
        &app,
        json!({ "name": "Admins", "superadmin": true, "members": ["admin"] }),
    )
    .await;
    let url = format!("{ROLES}/{boss}");
    let (status, body) = app.delete(&url).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, _) = app
        .put(
            &url,
            json!({ "name": "Admins", "superadmin": false, "members": ["admin"] }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = app
        .put(
            &url,
            json!({ "name": "Admins", "superadmin": true, "members": [] }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // Another one takes over: then it may go.
    make(
        &app,
        json!({ "name": "More", "superadmin": true, "members": ["bob"] }),
    )
    .await;
    assert_eq!(app.delete(&url).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        app.as_user("bob", "GET", ROLES, None).await.0,
        StatusCode::OK
    );
    assert_eq!(app.get(ROLES).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn what_is_kept_is_only_what_exists() {
    let app = panel(products_resource()).await;
    let id = make(
        &app,
        json!({
            "name": " Odd ",
            "members": [" ann ", "ann", ""],
            "permissions": {
                "products": { "actions": ["read", "fly"], "hidden": ["nothing", "name"] },
                "ghosts": { "actions": ["read"] },
            },
        }),
    )
    .await;
    let (_, found) = app.get(ROLES).await;
    let role = found["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap();
    assert_eq!(role["name"], "Odd");
    assert_eq!(role["members"], json!(["ann"]));
    assert_eq!(
        role["permissions"],
        json!({ "products": { "actions": ["read"], "hidden": ["name"], "readonly": [] } })
    );
    let (status, _) = app.post(ROLES, json!({ "name": "  " })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn refuses_to_mount_with_a_table_that_cannot_hold_it() {
    let ctx = context().await;
    let wrong = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .roles::<crate::support::categories::Entity, crate::support::categories::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(
        wrong.contains("roles") && wrong.contains("column"),
        "{wrong}"
    );
}

#[tokio::test]
async fn it_is_not_there_without_roles() {
    let app = app_with(products_resource()).await;
    assert_eq!(app.get(ROLES).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_unreadable_roles_table_gives_no_rights_until_it_can_be_read() {
    let (app, ctx) = panel_with_db(products_resource()).await;
    let id = app.product("Mouse", 5).await;
    make(&app, editor()).await;
    make(
        &app,
        json!({ "name": "Admins", "superadmin": true, "members": ["admin"] }),
    )
    .await;
    // Nothing is read between the last change and the table going away.
    ctx.db
        .execute_unprepared("ALTER TABLE admin_roles RENAME TO admin_roles_away")
        .await
        .unwrap();
    let product = format!("{PRODUCTS}/{id}");
    for user in ["ann", "admin", "nobody"] {
        let (status, body) = app.as_user(user, "GET", PRODUCTS, None).await;
        assert!(status.is_client_error(), "{user} listed: {body}");
        let (status, _) = app.as_user(user, "DELETE", &product, None).await;
        assert!(status.is_client_error(), "{user} deleted");
    }
    // Not even a superadmin may set roles that can't be read.
    assert_eq!(app.get(ROLES).await.0, StatusCode::FORBIDDEN);
    let meta = as_ann(&app, "GET", "/admin/api/meta", None).await.1;
    assert_eq!(meta["roles"], false);
    assert_eq!(meta["resources"], json!([]));

    // The failure isn't remembered: rights come back with the table.
    ctx.db
        .execute_unprepared("ALTER TABLE admin_roles_away RENAME TO admin_roles")
        .await
        .unwrap();
    let (status, list) = as_ann(&app, "GET", PRODUCTS, None).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(app.get(ROLES).await.0, StatusCode::OK);
}

#[tokio::test]
async fn more_roles_than_are_read_give_no_rights() {
    let (app, ctx) = panel_with_db(products_resource()).await;
    // 1000 ordinary roles, then the superadmin one, past what is read.
    ctx.db
        .execute_unprepared(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000) \
             INSERT INTO admin_roles (name, superadmin, permissions, members) \
             SELECT 'r' || i, false, '{}', '[]' FROM n",
        )
        .await
        .unwrap();
    ctx.db
        .execute_unprepared(
            "INSERT INTO admin_roles (name, superadmin, permissions, members) \
             VALUES ('Admins', true, '{}', '[\"admin\"]')",
        )
        .await
        .unwrap();
    let (status, body) = as_ann(&app, "GET", PRODUCTS, None).await;
    assert!(status.is_client_error(), "ann became a superadmin: {body}");
    assert_eq!(
        as_ann(&app, "GET", ROLES, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_role_that_may_only_create_can_fill_in_a_new_record() {
    let app = panel(products_resource()).await;
    make(
        &app,
        json!({ "name": "Admins", "superadmin": true, "members": ["admin"] }),
    )
    .await;
    make(
        &app,
        json!({
            "name": "Adders",
            "permissions": { "products": { "actions": ["read", "create"], "readonly": ["description"] } },
            "members": ["ann"],
        }),
    )
    .await;
    let body = json!({ "name": "Desk", "status": "draft", "price": 9, "description": "no" });
    let (status, made) = as_ann(&app, "POST", PRODUCTS, Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["name"], "Desk");
    assert_eq!(made["price"], 9);
    assert_ne!(made["description"], "no");
}
