//! Small versions of uploaded pictures.

use activeadmin::Mount;
use std::{io::Cursor, path::Path};

use activeadmin::{ActiveAdmin, Field, FileAction, Resource};
use axum::{http::StatusCode, Router};
use image::{DynamicImage, ImageFormat};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, documents, App, DOCUMENTS};

fn photo() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(640, 320)
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// A document holding `content`, with its url and the file's path. `reader`
/// may not download.
async fn holding(name: &str, content: &[u8]) -> (App, AppContext, String, String) {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let file = Field::file("attachment").authorize_files(|_, pid, action| async move {
        pid != "reader" || action != FileAction::Download
    });
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(file);
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let path = app.upload(name, content).await;
    let (status, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": path }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    (app, ctx, format!("{DOCUMENTS}/{}", row["id"]), path)
}

async fn kept(ctx: &AppContext, path: &str) -> Option<Vec<u8>> {
    let at = format!("station-thumbnails/{path}");
    ctx.storage.download(Path::new(&at)).await.ok()
}

#[tokio::test]
async fn a_picture_is_served_small_when_asked_and_whole_otherwise() {
    let original = photo();
    let (app, ctx, url, path) = holding("a.png", &original).await;
    let file = format!("{url}/files/attachment");
    assert!(kept(&ctx, &path).await.is_none());

    let (status, _, small) = app
        .raw("GET", &format!("{file}?thumb=1"), "admin", Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    let picture = image::load_from_memory(&small).unwrap();
    assert_eq!((picture.width(), picture.height()), (160, 80));
    assert_eq!(kept(&ctx, &path).await.as_deref(), Some(&small[..]));

    assert_eq!(app.raw("GET", &file, "admin", Vec::new()).await.2, original);
}

#[tokio::test]
async fn a_file_that_is_no_picture_is_served_as_it_is() {
    let (app, ctx, url, path) = holding("a.png", b"not really").await;
    let small = format!("{url}/files/attachment?thumb=1");
    let (status, _, body) = app.raw("GET", &small, "admin", Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"not really");
    assert!(kept(&ctx, &path).await.is_none());
}

#[tokio::test]
async fn a_thumbnail_needs_the_right_to_download() {
    let (app, ctx, url, path) = holding("a.png", &photo()).await;
    let small = format!("{url}/files/attachment?thumb=1");
    assert_eq!(
        app.raw("GET", &small, "reader", Vec::new()).await.0,
        StatusCode::FORBIDDEN
    );
    assert!(kept(&ctx, &path).await.is_none());
}

#[tokio::test]
async fn a_thumbnail_goes_with_its_file() {
    let (app, ctx, url, path) = holding("a.png", &photo()).await;
    let small = format!("{url}/files/attachment?thumb=1");
    app.raw("GET", &small, "admin", Vec::new()).await;
    assert!(kept(&ctx, &path).await.is_some());
    assert_eq!(app.delete(&url).await.0, StatusCode::NO_CONTENT);
    assert!(kept(&ctx, &path).await.is_none());
}
