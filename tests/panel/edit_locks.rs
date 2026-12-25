//! Records someone is editing.

use activeadmin::Mount;
use std::time::Duration;

use activeadmin::{Action, ActiveAdmin, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, Schema, Set,
};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, categories_resource, context, item, products, products_resource, App, PRODUCTS,
};

pub mod admin_locks {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_locks")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub resource: String,
        pub record_id: String,
        pub owner_pid: String,
        pub expires_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const FIVE_MINUTES: Duration = Duration::from_secs(300);

async fn app_with(resource: Resource) -> (App, AppContext) {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_locks::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

fn lockable() -> Resource {
    // Viewers may look, and nothing else.
    products_resource()
        .lockable(FIVE_MINUTES)
        .authorize(|_, pid, action| async move { pid != "viewer" || action == Action::Read })
}

async fn made(app: &App) -> String {
    let (code, row) = app
        .as_user("ann", "POST", PRODUCTS, Some(item("a", "draft")))
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    format!("{PRODUCTS}/{}", row["id"])
}

async fn lock(app: &App, user: &str, record: &str, query: &str) -> (StatusCode, Value) {
    app.as_user(user, "POST", &format!("{record}/lock{query}"), None)
        .await
}

#[tokio::test]
async fn is_held_by_the_first_and_kept_by_them() {
    let (app, _) = app_with(lockable()).await;
    let record = made(&app).await;
    let (code, first) = lock(&app, "ann", &record, "").await;
    assert_eq!(code, StatusCode::OK, "{first}");
    assert_eq!(first["mine"], true);
    assert_eq!(first["expires_in"], 300);
    // A sign of life is the same request.
    let (code, _) = lock(&app, "ann", &record, "").await;
    assert_eq!(code, StatusCode::OK);

    let (code, other) = lock(&app, "bob", &record, "").await;
    assert_eq!(code, StatusCode::CONFLICT, "{other}");
    assert_eq!(other["mine"], false);
    assert_eq!(other["by"], "ann");
}

#[tokio::test]
async fn is_taken_over_and_then_the_other_is_out() {
    let (app, _) = app_with(lockable()).await;
    let record = made(&app).await;
    lock(&app, "ann", &record, "").await;
    let (code, took) = lock(&app, "bob", &record, "?take=true").await;
    assert_eq!(code, StatusCode::OK, "{took}");
    let (code, out) = lock(&app, "ann", &record, "").await;
    assert_eq!(code, StatusCode::CONFLICT, "{out}");
    assert_eq!(out["by"], "bob");
}

#[tokio::test]
async fn keeps_everyone_but_the_holder_from_saving() {
    let (app, _) = app_with(lockable()).await;
    let record = made(&app).await;
    lock(&app, "ann", &record, "").await;
    let (code, refused) = app
        .as_user("bob", "PATCH", &record, Some(json!({ "name": "bob's" })))
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(refused.to_string().contains("ann is editing"), "{refused}");
    let (code, saved) = app
        .as_user("ann", "PATCH", &record, Some(json!({ "name": "ann's" })))
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");

    // Letting go frees it.
    let (code, _) = app
        .as_user("ann", "DELETE", &format!("{record}/lock"), None)
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (code, _) = app
        .as_user("bob", "PATCH", &record, Some(json!({ "name": "bob's" })))
        .await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn lapses_when_nobody_keeps_it() {
    let (app, ctx) = app_with(lockable()).await;
    let record = made(&app).await;
    lock(&app, "ann", &record, "").await;
    let held = admin_locks::Entity::find()
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    let mut lapsed: admin_locks::ActiveModel = held.into();
    lapsed.expires_at = Set(chrono_in_the_past());
    lapsed.update(&ctx.db).await.unwrap();

    let (code, _) = app
        .as_user("bob", "PATCH", &record, Some(json!({ "name": "bob's" })))
        .await;
    assert_eq!(code, StatusCode::OK);
    let (code, took) = lock(&app, "bob", &record, "").await;
    assert_eq!(code, StatusCode::OK, "{took}");
    // One row for the record, whoever has it.
    assert_eq!(
        admin_locks::Entity::find()
            .all(&ctx.db)
            .await
            .unwrap()
            .len(),
        1
    );
}

fn chrono_in_the_past() -> sea_orm::entity::prelude::DateTimeUtc {
    sea_orm::entity::prelude::ChronoUtc::now() - std::time::Duration::from_secs(60)
}

#[tokio::test]
async fn marks_the_locked_rows_for_everyone_else() {
    let (app, _) = app_with(lockable()).await;
    let record = made(&app).await;
    lock(&app, "ann", &record, "").await;
    let (_, theirs) = app.as_user("bob", "GET", PRODUCTS, None).await;
    assert_eq!(theirs["rows"][0]["_held_by"], "ann", "{theirs}");
    let (_, mine) = app.as_user("ann", "GET", PRODUCTS, None).await;
    assert!(mine["rows"][0].get("_held_by").is_none(), "{mine}");
}

#[tokio::test]
async fn is_for_those_who_may_edit_and_reach_the_record() {
    let reach = lockable().rows(|_, pid| async move {
        if pid == "limited" {
            sea_orm::Condition::all().add(products::Column::Name.eq("never"))
        } else {
            sea_orm::Condition::all()
        }
    });
    let (app, _) = app_with(reach).await;
    let record = made(&app).await;
    let (code, _) = lock(&app, "viewer", &record, "").await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = lock(&app, "limited", &record, "").await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = lock(&app, "ann", &format!("{PRODUCTS}/99"), "").await;
    assert_eq!(code, StatusCode::NOT_FOUND);

    let (_, meta) = app.as_user("viewer", "GET", "/admin/api/meta", None).await;
    let shown = |meta: &Value| {
        meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "products")
            .unwrap()
            .get("lock_seconds")
            .cloned()
    };
    assert_eq!(shown(&meta), None);
    let (_, meta) = app.as_user("ann", "GET", "/admin/api/meta", None).await;
    assert_eq!(shown(&meta), Some(json!(300)));
}

#[tokio::test]
async fn notes_a_take_over_in_the_history() {
    let (app, _) = app_with(lockable()).await;
    let record = made(&app).await;
    lock(&app, "ann", &record, "").await;
    lock(&app, "bob", &record, "?take=true").await;
    let (_, history) = app
        .as_user("bob", "GET", &format!("{record}/history"), None)
        .await;
    assert!(history.to_string().contains("take_over"), "{history}");
}

#[tokio::test]
async fn does_nothing_for_a_resource_that_is_not_lockable() {
    let (app, _) = app_with(products_resource()).await;
    let record = made(&app).await;
    let (code, _) = lock(&app, "ann", &record, "").await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = app
        .as_user("bob", "PATCH", &record, Some(json!({ "name": "free" })))
        .await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let ctx = context().await;
    let mount = |active_admin: ActiveAdmin| {
        active_admin
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    let refused = mount(ActiveAdmin::new("T").open_by_default().resource(lockable()));
    assert!(refused.contains("needs `ActiveAdmin::locks`"), "{refused}");

    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_locks::Entity);
    ctx.db.execute(&table).await.unwrap();
    let short = products_resource().lockable(Duration::from_secs(5));
    let refused = mount(
        ActiveAdmin::new("T")
            .open_by_default()
            .resource(short)
            .locks::<admin_locks::Entity, admin_locks::ActiveModel>(),
    );
    assert!(refused.contains("10 seconds to a day"), "{refused}");

    // A table without what a lock needs.
    let other = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity);
    ctx.db.execute(&other).await.unwrap();
    let refused = mount(
        ActiveAdmin::new("T")
            .open_by_default()
            .resource(lockable())
            .locks::<admin_changes::Entity, admin_changes::ActiveModel>(),
    );
    assert!(refused.contains("admin locks: no column"), "{refused}");
}

#[tokio::test]
async fn keeps_everyone_but_the_holder_from_deleting() {
    let (app, _) = app_with(lockable()).await;
    let record = made(&app).await;
    let other = made(&app).await;
    lock(&app, "ann", &record, "").await;
    let (code, refused) = app.as_user("bob", "DELETE", &record, None).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(refused.to_string().contains("ann is editing"), "{refused}");

    let id = |record: &str| record.rsplit('/').next().unwrap().parse::<i64>().unwrap();
    let (code, body) = app
        .as_user(
            "bob",
            "POST",
            &format!("{PRODUCTS}/bulk-delete"),
            Some(json!({ "ids": [id(&record), id(&other)] })),
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!(body["deleted"], 1, "{body}");
    assert_eq!(body["failed"][0]["id"], id(&record), "{body}");
    assert!(body.to_string().contains("ann is editing"), "{body}");

    let (code, gone) = app.as_user("ann", "DELETE", &record, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{gone}");
}

#[tokio::test]
async fn goes_to_only_one_of_two_who_take_it_at_once() {
    let (app, ctx) = app_with(lockable()).await;
    ctx.db
        .execute_unprepared("CREATE UNIQUE INDEX one_lock ON admin_locks (resource, record_id)")
        .await
        .unwrap();
    let record = made(&app).await;
    let one_wins = |first: StatusCode, second: StatusCode| {
        let mut codes = [first, second];
        codes.sort();
        assert_eq!(codes, [StatusCode::OK, StatusCode::CONFLICT]);
    };
    // Nobody has had it: both would make the row.
    let (ann, bob) = tokio::join!(
        lock(&app, "ann", &record, ""),
        lock(&app, "bob", &record, "")
    );
    one_wins(ann.0, bob.0);

    // It has lapsed: both would take the row over.
    let held = admin_locks::Entity::find()
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    let mut lapsed: admin_locks::ActiveModel = held.into();
    lapsed.expires_at = Set(chrono_in_the_past());
    lapsed.update(&ctx.db).await.unwrap();
    let (cat, dan) = tokio::join!(
        lock(&app, "cat", &record, ""),
        lock(&app, "dan", &record, "")
    );
    one_wins(cat.0, dan.0);
}

#[tokio::test]
async fn is_not_for_a_record_they_may_not_edit() {
    let resource = products_resource().lockable(FIVE_MINUTES).authorize_record(
        |_, pid, action, record| async move {
            pid != "bob" || action == Action::Read || record["status"] == "draft"
        },
    );
    let (app, _) = app_with(resource).await;
    let (_, row) = app
        .as_user("ann", "POST", PRODUCTS, Some(item("a", "published")))
        .await;
    let record = format!("{PRODUCTS}/{}", row["id"]);
    let (code, refused) = lock(&app, "bob", &record, "?take=true").await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{refused}");
    let (code, _) = lock(&app, "ann", &record, "").await;
    assert_eq!(code, StatusCode::OK);
}
