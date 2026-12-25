//! Signing in as someone else.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{body::to_bytes, body::Body, http::Request, http::StatusCode, Router};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DbBackend, EntityTrait, Schema, Set,
};
use serde_json::Value;
use tower::ServiceExt;

use crate::mfa::admin_mfa;
use crate::support::{admin_changes, categories_resource, context, products_resource, App};

mod users {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "users")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub pid: String,
        pub name: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const USERS: &str = "/admin/api/resources/users";
const META: &str = "/admin/api/meta";
const PRODUCTS: &str = "/admin/api/resources/products";

fn users_resource() -> Resource {
    Resource::new::<users::Entity, users::ActiveModel>("users", "Users")
        .field(Field::text("pid"))
        .field(Field::text("name"))
        .impersonate(|_, _, _| async { true })
}

async fn seed(db: &sea_orm::DatabaseConnection) {
    db.execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(users::Entity))
        .await
        .unwrap();
    db.execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    for (pid, name) in [("admin", "Admin"), ("boss", "Boss"), ("ann", "Ann")] {
        users::ActiveModel {
            pid: Set(pid.into()),
            name: Set(name.into()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }
}

async fn panel() -> (App, sea_orm::DatabaseConnection) {
    panel_with(users_resource()).await
}

async fn panel_with(users: Resource) -> (App, sea_orm::DatabaseConnection) {
    let ctx = context().await;
    seed(&ctx.db).await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(users)
        .resource(products_resource())
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, pid| async move { pid == "admin" || pid == "boss" })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx.db)
}

async fn as_token(app: &App, token: &str, method: &str, url: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(url)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn user_id(db: &sea_orm::DatabaseConnection, pid: &str) -> i64 {
    users::Entity::find()
        .all(db)
        .await
        .unwrap()
        .into_iter()
        .find(|user| user.pid == pid)
        .unwrap()
        .id
}

#[tokio::test]
async fn impersonation_is_specific_to_the_panel_that_started_it() {
    let ctx = context().await;
    seed(&ctx.db).await;
    let admin = ActiveAdmin::new("Admin")
        .open_by_default()
        .resource(users_resource())
        .authorize(|_, pid| async move { pid == "admin" });
    let seller = ActiveAdmin::new("Seller")
        .open_by_default()
        .path("/seller")
        .authorize(|_, pid| async move { pid == "ann" });
    let app = App {
        router: seller
            .mount(admin.mount(Router::new(), &ctx).unwrap(), &ctx)
            .unwrap(),
    };
    let id = user_id(&ctx.db, "ann").await;
    let (status, started) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let token = started["token"].as_str().unwrap();
    assert_eq!(as_token(&app, token, "GET", META).await.0, StatusCode::OK);
    assert_eq!(
        as_token(&app, token, "GET", "/seller/api/meta").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.as_user("ann", "GET", "/seller/api/meta", None).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn signs_in_as_someone_else_and_goes_back() {
    let (app, db) = panel().await;
    let id = user_id(&db, "ann").await;
    let (code, started) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    assert_eq!(code, StatusCode::OK, "{started}");
    let token = started["token"].as_str().unwrap();

    let (code, meta) = as_token(&app, token, "GET", META).await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    assert_eq!(meta["impersonating"]["pid"], "ann");
    assert_eq!(meta["impersonating"]["name"], "ann");

    let (code, _) = as_token(&app, token, "GET", PRODUCTS).await;
    assert_eq!(code, StatusCode::OK);

    let (code, shown) = app
        .as_user("admin", "GET", &format!("{USERS}/{id}"), None)
        .await;
    assert_eq!(code, StatusCode::OK, "{shown}");
    assert_eq!(shown["_can"]["impersonate"], true);

    let (code, _) = as_token(&app, token, "POST", "/admin/api/impersonate/stop").await;
    assert_eq!(code, StatusCode::OK);

    let (code, meta) = app.as_user("admin", "GET", META, None).await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    assert!(meta["impersonating"].is_null());

    let (_, history) = app
        .as_user("admin", "GET", &format!("{USERS}/{id}/history"), None)
        .await;
    let text = history.to_string();
    assert!(text.contains("impersonate"), "{history}");
    assert!(text.contains("stop_impersonate"), "{history}");
}

#[tokio::test]
async fn refuses_another_admin_and_oneself() {
    let (app, db) = panel().await;
    let boss = user_id(&db, "boss").await;
    let admin = user_id(&db, "admin").await;
    let (code, _) = app
        .as_user(
            "admin",
            "POST",
            &format!("{USERS}/{boss}/impersonate"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, shown) = app
        .as_user("admin", "GET", &format!("{USERS}/{boss}"), None)
        .await;
    assert_eq!(code, StatusCode::OK, "{shown}");
    assert_eq!(shown["_can"]["impersonate"], false);

    let (code, _) = app
        .as_user(
            "admin",
            "POST",
            &format!("{USERS}/{admin}/impersonate"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_callback_and_rows_still_apply() {
    let users = users_resource()
        .impersonate(|_, _, target| async move { target["name"] != "Ann" })
        .rows(|_, _| async { Condition::all().add(users::Column::Pid.ne("hidden")) });
    let (app, db) = panel_with(users).await;
    users::ActiveModel {
        pid: Set("hidden".into()),
        name: Set("Hidden".into()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .unwrap();

    let ann = user_id(&db, "ann").await;
    let (code, _) = app
        .as_user("admin", "POST", &format!("{USERS}/{ann}/impersonate"), None)
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);

    let hidden = user_id(&db, "hidden").await;
    let (code, _) = app
        .as_user(
            "admin",
            "POST",
            &format!("{USERS}/{hidden}/impersonate"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_a_nested_or_forged_token() {
    let (app, db) = panel().await;
    let id = user_id(&db, "ann").await;
    let (_, started) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    let token = started["token"].as_str().unwrap();
    let (code, _) = as_token(&app, token, "POST", &format!("{USERS}/{id}/impersonate")).await;
    assert_eq!(code, StatusCode::FORBIDDEN);

    let (code, _) = as_token(&app, "impersonate.nope.nope", "GET", META).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);

    let (code, _) = app.as_user("ann", "GET", META, None).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let ctx = context().await;
    seed(&ctx.db).await;
    let mount = |resource: Resource| {
        ActiveAdmin::new("T")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    let missing = Resource::new::<users::Entity, users::ActiveModel>("users", "Users")
        .field(Field::text("name"))
        .impersonate(|_, _, _| async { true });
    let refused = mount(missing);
    assert!(refused.contains("`pid`"), "{refused}");

    let singleton = Resource::singleton::<users::Entity, users::ActiveModel>("users", "Users")
        .field(Field::text("pid"))
        .field(Field::text("name"))
        .impersonate(|_, _, _| async { true });
    let refused = mount(singleton);
    assert!(refused.contains("one record"), "{refused}");
}

#[tokio::test]
async fn the_token_is_no_use_once_they_have_gone_back() {
    let (app, db) = panel().await;
    let id = user_id(&db, "ann").await;
    let (_, started) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    let token = started["token"].as_str().unwrap();
    assert_eq!(as_token(&app, token, "GET", META).await.0, StatusCode::OK);
    let (code, _) = as_token(&app, token, "POST", "/admin/api/impersonate/stop").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(
        as_token(&app, token, "GET", META).await.0,
        StatusCode::UNAUTHORIZED
    );

    // It ends that one only.
    let (_, again) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    let token = again["token"].as_str().unwrap();
    assert_eq!(as_token(&app, token, "GET", META).await.0, StatusCode::OK);
}

#[tokio::test]
async fn it_ends_when_the_admin_may_no_longer() {
    let allowed = Arc::new(AtomicBool::new(true));
    let rule = allowed.clone();
    let users = users_resource().impersonate(move |_, _, _| {
        let allowed = rule.load(Ordering::Relaxed);
        async move { allowed }
    });
    let (app, db) = panel_with(users).await;
    let id = user_id(&db, "ann").await;
    let (_, started) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    let token = started["token"].as_str().unwrap();
    assert_eq!(as_token(&app, token, "GET", META).await.0, StatusCode::OK);
    allowed.store(false, Ordering::Relaxed);
    assert_eq!(
        as_token(&app, token, "GET", META).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn it_cannot_set_up_the_other_persons_second_step() {
    let ctx = context().await;
    seed(&ctx.db).await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_mfa::Entity))
        .await
        .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(users_resource())
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .authorize(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let id = user_id(&ctx.db, "ann").await;
    let (_, started) = app
        .as_user("admin", "POST", &format!("{USERS}/{id}/impersonate"), None)
        .await;
    let token = started["token"].as_str().unwrap();
    let (code, set) = as_token(&app, token, "POST", "/admin/api/mfa/setup").await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{set}");
}
