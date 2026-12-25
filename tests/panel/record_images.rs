use activeadmin::Mount;
use std::io::Cursor;

use activeadmin::{ActiveAdmin, Field, FileAction, Resource};
use axum::{http::StatusCode, Router};
use image::{DynamicImage, ImageFormat};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, documents, App, DOCUMENTS};

fn documents() -> Resource {
    Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Documents")
}

pub fn active_admin(index: bool) -> ActiveAdmin {
    let resource = documents()
        .field(Field::text("name").visible_if(|_, pid| async move { pid != "restricted" }))
        .field(
            Field::file("attachment")
                .hide_on_index()
                .hide_on_show()
                .visible_when(|row| row["name"] != "Hide cover")
                .authorize_files(|_, pid, action| async move {
                    pid != "reader" || action != FileAction::Download
                }),
        )
        .mobile_card(&["name"])
        .avatar("name")
        .cover("attachment");
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(if index {
            resource.record_images_on_index()
        } else {
            resource
        })
        .authorize(|_, _| async { true })
}

pub async fn fixture() -> AppContext {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    ctx
}

pub fn photo() -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    DynamicImage::new_rgba8(320, 180)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    png.into_inner()
}

#[tokio::test]
async fn images_follow_view_field_and_file_permissions() {
    for index in [false, true] {
        let ctx = fixture().await;
        let app = App {
            router: active_admin(index).mount(Router::new(), &ctx).unwrap(),
        };
        let original = photo();
        let path = app.upload("cover.png", &original).await;
        let avatar = "https://example.test/photo.png";
        let (status, row) = app
            .post(DOCUMENTS, json!({ "name": avatar, "attachment": path }))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        let url = format!("{DOCUMENTS}/{}", row["id"]);
        let expected =
            json!({ "avatar": avatar, "cover": { "field": "attachment", "path": path } });
        assert_eq!(app.get(&url).await.1["_images"], expected);
        let file = format!("{url}/files/attachment");
        let (status, _, bytes) = app.raw("GET", &file, "admin", Vec::new()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(bytes, original);
        let listed = app.get(DOCUMENTS).await.1;
        assert_eq!(
            listed["rows"][0]["_images"],
            if index { expected } else { Value::Null }
        );
        assert_eq!(
            app.as_user("reader", "GET", &url, None).await.1["_images"],
            json!({ "avatar": avatar })
        );
        assert_eq!(
            app.raw("GET", &file, "reader", Vec::new()).await.0,
            StatusCode::FORBIDDEN
        );
        let restricted = app.as_user("restricted", "GET", &url, None).await.1;
        assert!(restricted["_images"]["avatar"].is_null());
        assert!(restricted.get("name").is_none());
        let (_, hidden) = app.patch(&url, json!({ "name": "Hide cover" })).await;
        assert_eq!(hidden["name"], "Hide cover");
        assert!(app.get(&url).await.1["_images"].is_null());
        app.patch(&url, json!({ "name": "javascript:alert(1)" }))
            .await;
        assert!(app.get(&url).await.1["_images"]["avatar"].is_null());
    }
}

#[tokio::test]
async fn invalid_image_declarations_fail_at_mount() {
    let ctx = fixture().await;
    for (resource, expected) in [
        (documents().avatar("missing"), "avatar"),
        (
            documents()
                .field(Field::textarea("attachment"))
                .cover("attachment"),
            "cover",
        ),
        (
            documents().record_images_on_index(),
            "record_images_on_index",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}
