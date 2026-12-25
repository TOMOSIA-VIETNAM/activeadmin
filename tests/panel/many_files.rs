//! Several files in one field.

use activeadmin::Mount;
use std::{path::Path, time::Duration};

use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, App};

const ALBUMS: &str = "/admin/api/resources/albums";

mod albums {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "albums")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub photos: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn albums_resource(photos: Field) -> Resource {
    Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(photos)
}

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(albums_resource(Field::files("photos")))
        .authorize(|_, _| async { true })
}

async fn app() -> (App, AppContext) {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = active_admin().mount(Router::new(), &ctx).unwrap();
    (App { router }, ctx)
}

async fn upload(app: &App, name: &str) -> String {
    let url = format!("{ALBUMS}/uploads/photos?filename={name}");
    let (status, _, body) = app.raw("POST", &url, "admin", name.into()).await;
    assert_eq!(status, StatusCode::CREATED);
    let body: Value = serde_json::from_slice(&body).unwrap();
    body["path"].as_str().unwrap().to_string()
}

async fn stored(ctx: &AppContext, path: &str) -> bool {
    ctx.storage
        .download::<Vec<u8>>(Path::new(path))
        .await
        .is_ok()
}

async fn album(app: &App, photos: &[&String]) -> Value {
    let (status, row) = app
        .post(ALBUMS, json!({ "name": "A", "photos": photos }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

#[tokio::test]
async fn each_file_a_record_holds_can_be_downloaded() {
    let (app, _) = app().await;
    let (one, two) = (upload(&app, "one.txt").await, upload(&app, "two.txt").await);
    let row = album(&app, &[&one, &two, &one]).await;
    assert_eq!(row["photos"], json!([one, two]));

    let url = format!("{ALBUMS}/{}/files/photos", row["id"]);
    let (status, _, body) = app
        .raw("GET", &format!("{url}?path={two}"), "admin", Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"two.txt");

    // Uploaded, but not this record's.
    let other = upload(&app, "other.txt").await;
    let (status, _) = app.get(&format!("{url}?path={other}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_record_cannot_point_at_some_other_file() {
    let (app, _) = app().await;
    for bad in [
        json!(["secrets.env"]),
        json!("a.txt"),
        json!([1]),
        json!([""]),
    ] {
        let (status, body) = app
            .post(ALBUMS, json!({ "name": "X", "photos": bad }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
    }
}

#[tokio::test]
async fn a_file_goes_once_no_record_holds_it() {
    let (app, ctx) = app().await;
    let (kept, shared) = (
        upload(&app, "kept.txt").await,
        upload(&app, "shared.txt").await,
    );
    let dropped = upload(&app, "dropped.txt").await;
    let first = album(&app, &[&kept, &shared, &dropped]).await;
    let second = album(&app, &[&shared]).await;

    let url = format!("{ALBUMS}/{}", first["id"]);
    let (status, row) = app.patch(&url, json!({ "photos": [kept, shared] })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert!(!stored(&ctx, &dropped).await);

    let (status, _) = app.delete(&url).await;
    assert!(status.is_success(), "{status}");
    assert!(!stored(&ctx, &kept).await);
    // The second album still holds it.
    assert!(stored(&ctx, &shared).await);

    let (status, _) = app.delete(&format!("{ALBUMS}/{}", second["id"])).await;
    assert!(status.is_success(), "{status}");
    assert!(!stored(&ctx, &shared).await);
}

#[tokio::test]
async fn sweeping_leaves_files_in_an_array() {
    let (app, ctx) = app().await;
    let saved = upload(&app, "saved.txt").await;
    let abandoned = upload(&app, "abandoned.txt").await;
    album(&app, &[&saved]).await;

    let swept = active_admin()
        .delete_unused_uploads(activeadmin::context_of(&ctx), Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(swept, 1);
    assert!(stored(&ctx, &saved).await);
    assert!(!stored(&ctx, &abandoned).await);
}

#[tokio::test]
async fn files_that_cannot_work_are_refused_at_boot() {
    let ctx = context().await;
    for (field, wrong) in [
        (Field::files("name"), "JSON column"),
        (Field::files("photos").sortable(), "sortable"),
        (Field::files("extra").virtual_input(), "needs a column"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(albums_resource(field))
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}
