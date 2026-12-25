//! Drafts, and publishing them.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{admin_changes, categories_resource, context, App};

mod posts {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "posts")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub title: String,
        pub status: String,
        pub published_at: Option<DateTimeUtc>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn posts() -> Resource {
    Resource::new::<posts::Entity, posts::ActiveModel>("posts", "Posts")
        .field(Field::text("title"))
        .field(
            Field::status("status")
                .neutral(&["draft"])
                .success(&["published"])
                .readonly(),
        )
        .field(Field::datetime("published_at").readonly())
        .drafts("status", "published_at")
        // Only editors publish.
        .publish_if(|_, pid| async move { pid == "editor" })
}

const POSTS: &str = "/admin/api/resources/posts";

async fn app(resource: Resource) -> (App, AppContext) {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(posts::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

async fn send(app: &App, user: &str, method: &str, url: &str, body: Value) -> (StatusCode, Value) {
    app.as_user(user, method, url, Some(body)).await
}

#[tokio::test]
async fn a_new_record_is_a_draft() {
    let (app, _) = app(posts()).await;
    let (code, post) = send(&app, "writer", "POST", POSTS, json!({ "title": "Hello" })).await;
    assert_eq!(code, StatusCode::CREATED, "{post}");
    assert_eq!(post["status"], "draft");
    assert!(post["published_at"].is_null());
    // Nothing a form sends sets what only publishing does.
    let (_, forged) = send(
        &app,
        "writer",
        "POST",
        POSTS,
        json!({ "title": "x", "status": "published", "published_at": "2020-01-01T00:00:00Z" }),
    )
    .await;
    assert_eq!(forged["status"], "draft", "{forged}");
    assert!(forged["published_at"].is_null());
}

#[tokio::test]
async fn is_published_and_taken_back_by_those_who_may() {
    let (app, _) = app(posts()).await;
    let (_, post) = send(&app, "writer", "POST", POSTS, json!({ "title": "Hello" })).await;
    let url = format!("{POSTS}/{}", post["id"]);

    let (code, _) = send(&app, "writer", "PATCH", &url, json!({ "_publish": true })).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = send(
        &app,
        "writer",
        "POST",
        POSTS,
        json!({ "title": "x", "_publish": true }),
    )
    .await;
    assert_eq!(code, StatusCode::FORBIDDEN);

    let (code, live) = send(&app, "editor", "PATCH", &url, json!({ "_publish": true })).await;
    assert_eq!(code, StatusCode::OK, "{live}");
    assert_eq!(live["status"], "published");
    assert!(live["published_at"].is_string(), "{live}");

    // Saving without saying leaves it published.
    let (_, edited) = send(&app, "writer", "PATCH", &url, json!({ "title": "Hi" })).await;
    assert_eq!(edited["status"], "published");
    assert_eq!(edited["title"], "Hi");
    // Publishing what is published changes nothing, and asks nothing.
    let (code, again) = send(&app, "writer", "PATCH", &url, json!({ "_publish": true })).await;
    assert_eq!(code, StatusCode::OK, "{again}");
    assert_eq!(again["published_at"], live["published_at"]);

    let (code, back) = send(&app, "editor", "PATCH", &url, json!({ "_publish": false })).await;
    assert_eq!(code, StatusCode::OK, "{back}");
    assert_eq!(back["status"], "draft");
    assert!(back["published_at"].is_null());
}

#[tokio::test]
async fn is_published_when_created() {
    let (app, _) = app(posts()).await;
    let (code, post) = send(
        &app,
        "editor",
        "POST",
        POSTS,
        json!({ "title": "Now", "_publish": true }),
    )
    .await;
    assert_eq!(code, StatusCode::CREATED, "{post}");
    assert_eq!(post["status"], "published");
    assert!(post["published_at"].is_string());
}

#[tokio::test]
async fn takes_a_boolean_and_nothing_else() {
    let (app, _) = app(posts()).await;
    let (code, error) = send(
        &app,
        "editor",
        "POST",
        POSTS,
        json!({ "title": "x", "_publish": "yes" }),
    )
    .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["_publish"].is_string(), "{error}");
}

#[tokio::test]
async fn is_noted_in_the_history() {
    let (app, _) = app(posts()).await;
    let (_, post) = send(&app, "editor", "POST", POSTS, json!({ "title": "x" })).await;
    let url = format!("{POSTS}/{}", post["id"]);
    send(&app, "editor", "PATCH", &url, json!({ "_publish": true })).await;
    send(&app, "editor", "PATCH", &url, json!({ "_publish": false })).await;
    let (_, history) = app
        .as_user("editor", "GET", &format!("{url}/history"), None)
        .await;
    let text = history.to_string();
    assert!(
        text.contains("\"publish\"") && text.contains("\"unpublish\""),
        "{text}"
    );
}

#[tokio::test]
async fn is_told_to_the_interface() {
    let (app, _) = app(posts()).await;
    let find = |meta: &Value| {
        meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "posts")
            .unwrap()["drafts"]
            .clone()
    };
    let (_, meta) = app.as_user("writer", "GET", "/admin/api/meta", None).await;
    assert_eq!(
        find(&meta),
        json!({ "status": "status", "can_publish": false })
    );
    let (_, meta) = app.as_user("editor", "GET", "/admin/api/meta", None).await;
    assert_eq!(find(&meta)["can_publish"], true);
}

#[tokio::test]
async fn only_a_draft_saves_by_itself() {
    let (app, _) = app(posts().autosave(std::time::Duration::from_secs(3))).await;
    let (_, post) = send(&app, "editor", "POST", POSTS, json!({ "title": "Hello" })).await;
    let url = format!("{POSTS}/{}", post["id"]);
    let typed = |title: &str| json!({ "title": title, "_autosave": "0123456789abcdef" });
    let (code, saved) = send(&app, "editor", "PATCH", &url, typed("Draft text")).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    // Saving by itself never publishes.
    let mut publishing = typed("Live");
    publishing["_publish"] = true.into();
    let (code, said) = send(&app, "editor", "PATCH", &url, publishing).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    send(&app, "editor", "PATCH", &url, json!({ "_publish": true })).await;
    let (code, said) = send(&app, "editor", "PATCH", &url, typed("Half-typ")).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert!(said["errors"]["_autosave"].is_string(), "{said}");
    let (_, stored) = app.as_user("editor", "GET", &url, None).await;
    assert_eq!(stored["title"], "Draft text");
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(posts::Entity);
    ctx.db.execute(&table).await.unwrap();
    let base = || {
        Resource::new::<posts::Entity, posts::ActiveModel>("posts", "Posts")
            .field(Field::text("title"))
    };
    for (resource, said) in [
        (base().drafts("status", "nope"), "no column `nope`"),
        (
            base()
                .drafts("title", "published_at")
                .drafts("status", "status"),
            "two columns",
        ),
        (base().drafts("id", "published_at"), "text column"),
        (base().drafts("status", "title"), "nullable timestamp"),
        (
            base()
                .field(Field::text("status"))
                .drafts("status", "published_at"),
            "make it `readonly`",
        ),
        (base().publish_if(|_, _| async { true }), "needs `drafts`"),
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
