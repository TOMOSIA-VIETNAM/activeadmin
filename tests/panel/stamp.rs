//! A checkbox kept as the moment it was ticked.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, App};

const POSTS: &str = "/admin/api/resources/posts";

mod posts {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "posts")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub title: String,
        pub published_at: Option<DateTimeWithTimeZone>,
        /// No time zone: such a column holds UTC without saying so.
        pub seen_at: Option<DateTime>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// A timestamp that can't be NULL.
mod strict {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "stricts")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub locked_at: DateTimeWithTimeZone,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn active_admin(fields: Vec<Field>) -> ActiveAdmin {
    let resource = Resource::new::<posts::Entity, posts::ActiveModel>("posts", "Posts");
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(fields.into_iter().fold(resource, Resource::field))
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(posts::Entity);
    ctx.db.execute(&table).await.unwrap();
    let fields = vec![
        Field::text("title"),
        Field::boolean_timestamp("published_at").filterable(),
        Field::boolean_timestamp("seen_at"),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

async fn post(app: &App, published: serde_json::Value) -> (String, serde_json::Value) {
    let (status, row) = app
        .post(POSTS, json!({ "title": "A", "published_at": published }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    (format!("{POSTS}/{}", row["id"]), row)
}

#[tokio::test]
async fn the_interface_is_told_it_is_a_stamp() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["fields"][1]["kind"], "stamp");
    assert_eq!(meta["resources"][0]["fields"][1]["required"], false);
}

#[tokio::test]
async fn ticking_writes_the_time_and_unticking_writes_nothing() {
    let app = app().await;
    let (_, ticked) = post(&app, json!(true)).await;
    let at = ticked["published_at"].as_str().unwrap();
    assert!(at.starts_with("20") && at.ends_with('Z'), "{at}");
    let (_, unticked) = post(&app, json!(false)).await;
    assert_eq!(unticked["published_at"], json!(null));
    // Not sent at all means not ticked.
    let (status, bare) = app.post(POSTS, json!({ "title": "B" })).await;
    assert_eq!(status, StatusCode::CREATED, "{bare}");
    assert_eq!(bare["published_at"], json!(null));
}

#[tokio::test]
async fn ticking_what_is_ticked_keeps_its_time() {
    let app = app().await;
    let (url, row) = post(&app, json!(true)).await;
    let first = row["published_at"].clone();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    // The form says "yes" again, or sends back what it was given.
    for again in [json!(true), first.clone()] {
        let (status, row) = app
            .put(&url, json!({ "title": "A", "published_at": again }))
            .await;
        assert_eq!(status, StatusCode::OK, "{row}");
        assert_eq!(row["published_at"], first);
    }
    // Unticked, then ticked, it is a new moment.
    let (_, row) = app
        .put(&url, json!({ "title": "A", "published_at": false }))
        .await;
    assert_eq!(row["published_at"], json!(null));
    let (_, row) = app
        .put(&url, json!({ "title": "A", "published_at": true }))
        .await;
    assert_ne!(row["published_at"], first);
    assert!(row["published_at"].is_string());
}

#[tokio::test]
async fn a_patch_that_leaves_it_out_leaves_it_be() {
    let app = app().await;
    let (url, row) = post(&app, json!(true)).await;
    let (_, patched) = app.patch(&url, json!({ "title": "B" })).await;
    assert_eq!(patched["published_at"], row["published_at"]);
}

#[tokio::test]
async fn nobody_picks_the_time() {
    let app = app().await;
    for forged in [json!("2020-01-01T00:00:00Z"), json!(1), json!("yes")] {
        let (status, body) = app
            .post(POSTS, json!({ "title": "A", "published_at": forged }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["published_at"].is_string(), "{body}");
    }
    // Nor on a record that has another time.
    let (url, _) = post(&app, json!(true)).await;
    let (status, _) = app
        .put(
            &url,
            json!({ "title": "A", "published_at": "2020-01-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_column_without_a_time_zone_holds_utc_as_it_is() {
    let app = app().await;
    let (status, row) = app
        .post(POSTS, json!({ "title": "A", "seen_at": true }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let at = row["seen_at"].as_str().unwrap();
    assert!(!at.ends_with('Z') && at.contains('T'), "{at}");
    let (_, again) = app
        .put(
            &format!("{POSTS}/{}", row["id"]),
            json!({ "title": "A", "seen_at": true }),
        )
        .await;
    assert_eq!(again["seen_at"], row["seen_at"]);
}

#[tokio::test]
async fn filters_by_whether_it_is_ticked() {
    let app = app().await;
    post(&app, json!(true)).await;
    post(&app, json!(false)).await;
    for (value, count) in [("true", 1), ("false", 1)] {
        let (_, list) = app.get(&format!("{POSTS}?f.published_at={value}")).await;
        assert_eq!(list["rows"].as_array().unwrap().len(), count, "{value}");
    }
    let (status, _) = app.get(&format!("{POSTS}?f.published_at=maybe")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn refuses_a_stamp_that_cannot_work() {
    let ctx = context().await;
    for (fields, why) in [
        // Unticked writes nothing, and this column can't hold that.
        (vec![Field::boolean_timestamp("title")], "timestamp"),
        (
            vec![Field::boolean_timestamp("published_at").searchable()],
            "searched",
        ),
    ] {
        let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
    let strict = Resource::new::<strict::Entity, strict::ActiveModel>("stricts", "Stricts")
        .field(Field::boolean_timestamp("locked_at"));
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(strict)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("can be NULL"), "{error}");
    // Each record keeps its own moment, so it can't be set on many at once.
    let resource = Resource::new::<posts::Entity, posts::ActiveModel>("posts", "Posts")
        .field(Field::boolean_timestamp("published_at"))
        .bulk_editable(&["published_at"]);
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(
        error.to_string().contains("moment it was ticked"),
        "{error}"
    );
}
