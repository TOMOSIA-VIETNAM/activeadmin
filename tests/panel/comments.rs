use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Change, Field, Resource, Rows, Tenant};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, EntityTrait, Schema, Set};
use serde_json::json;

use crate::support::{admin_changes, categories_resource, context, products, App, PRODUCTS};

mod notes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_comments")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub tenant_key: String,
        pub resource: String,
        pub record_id: String,
        pub user_pid: String,
        pub body: String,
        pub created_at: DateTimeWithTimeZone,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price").visible_if(|_, pid| async move { pid == "admin" }))
        .field(Field::textarea("description").visible_when(|_| false))
        .field(Field::text("status"))
        .authorize(|_, pid, action| async move { pid != "denied" || action != Action::Read })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(products::Column::Name.ne("Private"))
                    .into()
            }
        })
        .authorize_record(|_, pid, action, _| async move {
            pid != "record-denied" || action != Action::Read
        })
        .comments(|_, pid| async move { pid != "reader" })
}

async fn setup(db: &sea_orm::DatabaseConnection) {
    let schema = Schema::new(DbBackend::Sqlite);
    db.execute_unprepared(
        "CREATE TABLE admin_comments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            tenant_key TEXT COLLATE NOCASE NOT NULL,
            resource TEXT COLLATE NOCASE NOT NULL,
            record_id TEXT NOT NULL,
            user_pid TEXT COLLATE NOCASE NOT NULL,
            body TEXT NOT NULL,
            created_at TIMESTAMP NOT NULL
        )",
    )
    .await
    .unwrap();
    db.execute(&schema.create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
}

fn panel() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .authorize(|_, _| async { true })
        .locales(&["en", "vi"])
        .comments::<notes::Entity, notes::ActiveModel>()
        .resource(resource())
        .resource(categories_resource())
}

#[tokio::test]
async fn comments_share_record_access_and_only_writers_can_delete_their_own() {
    let ctx = context().await;
    setup(&ctx.db).await;
    let app = App {
        router: panel()
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .user_name(|_, pid| async move { Some(format!("Name of {pid}")) })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let public = app.product("Public", 40).await;
    let private = app.product("Private", 42).await;
    let url = format!("{PRODUCTS}/{public}/comments");
    let hidden = format!("{PRODUCTS}/{private}/comments");

    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["comments"], true);
    assert!(meta["resources"][1].get("comments").is_none());
    assert_eq!(
        app.get(&format!("{}/1/comments", crate::support::CATEGORIES))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.send("GET", &url, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.staff("GET", &hidden, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.staff("POST", &hidden, Some(json!({"body":"hidden"})))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.send("GET", &url, Some("denied"), None, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("GET", &url, Some("record-denied"), None, None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, invalid) = app
        .send(
            "POST",
            &url,
            Some("admin"),
            Some(json!({"body":"   "})),
            Some("vi"),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid["errors"]["body"], "Nhập bình luận.");
    assert_eq!(
        app.post(&url, json!({"body":"x".repeat(4001)})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        app.get(&format!("{url}?before=0")).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let input = json!({"body":"  <b>Text</b>\nSecond line  ", "user_pid":"forged"});
    let (status, created) = app.staff("POST", &url, Some(input.clone())).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["body"], "<b>Text</b>\nSecond line");
    assert_eq!(created["user"], "Name of staff");
    assert_eq!(created["removable"], true);
    let comment = created["id"].as_str().unwrap();
    let comment_url = format!("{url}/{comment}");
    let (_, viewer) = app.send("GET", &url, Some("reader"), None, None).await;
    assert_eq!(viewer["may_write"], false);
    assert_eq!(viewer["comments"][0]["removable"], false);
    assert_eq!(
        app.send("POST", &url, Some("reader"), Some(input), None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.delete(&comment_url).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.send("DELETE", &comment_url, Some("STAFF"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.staff("DELETE", &format!("{hidden}/{comment}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.staff("DELETE", &comment_url, None).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(app.get(&url).await.1["comments"], json!([]));

    Change::new("products", public, "update")
        .field("name", "old", "new")
        .field("description", "private notes before", "private notes after")
        .field("price", 40, 41)
        .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
        .await
        .unwrap();
    let (_, events) = app
        .staff("GET", &format!("{PRODUCTS}/{public}/history"), None)
        .await;
    assert_eq!(events[0]["changes"], json!({"name":["old","new"]}));
}

#[tokio::test]
async fn comments_are_partitioned_by_tenant_even_on_a_shared_database() {
    let ctx = context().await;
    setup(&ctx.db).await;
    let app = App {
        router: panel()
            .tenants(
                [
                    Tenant::new("north", "North", activeadmin::context_of(&ctx)),
                    Tenant::new("NORTH", "Uppercase", activeadmin::context_of(&ctx)),
                ],
                |_, _| async { vec!["north".into(), "NORTH".into()] },
            )
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let id = products::Entity::insert(products::ActiveModel {
        name: Set("Shared".into()),
        price: Set(1),
        status: Set("draft".into()),
        ..Default::default()
    })
    .exec(&ctx.db)
    .await
    .unwrap()
    .last_insert_id;
    let north = format!("/admin/api/tenants/north/resources/products/{id}/comments");
    let south = format!("/admin/api/tenants/NORTH/resources/products/{id}/comments");
    let (status, created) = app.post(&north, json!({"body":"North only"})).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(app.get(&south).await.1["comments"], json!([]));
    let comment = created["id"].as_str().unwrap();
    assert_eq!(
        app.delete(&format!("{south}/{comment}")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&north).await.1["comments"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn older_comments_have_a_stable_cursor() {
    let ctx = context().await;
    setup(&ctx.db).await;
    let app = App {
        router: panel().mount(Router::new(), &ctx).unwrap(),
    };
    let id = app.product("Public", 40).await;
    let url = format!("{PRODUCTS}/{id}/comments");
    for index in 0..51 {
        let (status, created) = app.post(&url, json!({"body":format!("{index}")})).await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
    }
    let first = app.get(&url).await.1;
    assert_eq!(first["comments"].as_array().unwrap().len(), 50);
    assert_eq!(first["comments"][0]["body"], "50");
    let before = first["before"].as_str().unwrap();
    let last = app.get(&format!("{url}?before={before}")).await.1;
    assert_eq!(last["comments"].as_array().unwrap().len(), 1);
    assert_eq!(last["comments"][0]["body"], "0");
    assert!(last["before"].is_null());
}

#[tokio::test]
async fn mount_rejects_missing_comment_storage_and_wrong_tables() {
    let ctx = context().await;
    let missing = ActiveAdmin::new("Test")
        .open_by_default()
        .locale("vi")
        .resource(resource())
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(
        missing.to_string().contains("Bình luận cần trang chi tiết"),
        "{missing}"
    );
    let wrong = ActiveAdmin::new("Test")
        .open_by_default()
        .comments::<products::Entity, products::ActiveModel>()
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(wrong.to_string().contains("tenant_key"), "{wrong}");
}
