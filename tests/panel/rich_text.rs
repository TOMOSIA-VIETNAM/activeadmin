//! Formatted text and the pictures in it.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{body::Body, http::Request, http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, Schema};
use serde_json::json;
use tower::ServiceExt;

use crate::support::{context, documents, page, rich_documents, App, DOCUMENTS};

async fn stored_body(ctx: &AppContext, id: i64) -> String {
    let row = documents::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap();
    row.unwrap().attachment.unwrap()
}

#[tokio::test]
async fn formatted_text_is_cleaned_before_it_is_saved() {
    let (app, ctx) = rich_documents().await;
    let (status, row) = app
        .post(
            DOCUMENTS,
            json!({ "name": "A", "attachment": "<div onclick=\"x()\">Hi <strong>you</strong></div><script>x()</script>" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let clean = "<div>Hi <strong>you</strong></div>";
    assert_eq!(row["attachment"], clean);
    assert_eq!(stored_body(&ctx, row["id"].as_i64().unwrap()).await, clean);

    // Markup around nothing is blank.
    for empty in ["", "<div><br></div>", "<script>x()</script>"] {
        let (status, body) = app
            .post(DOCUMENTS, json!({ "name": "A", "attachment": empty }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{empty}: {body}");
    }
}

#[tokio::test]
async fn formatted_text_written_elsewhere_is_cleaned_before_it_is_shown() {
    let (app, ctx) = rich_documents().await;
    ctx.db
        .execute_unprepared(
            "INSERT INTO documents (name, attachment) VALUES \
             ('A', '<p>ok</p><img src=x onerror=alert(1)>')",
        )
        .await
        .unwrap();
    assert_eq!(
        app.get(&format!("{DOCUMENTS}/1")).await.1["attachment"],
        "<p>ok</p>"
    );
    assert_eq!(
        app.get(DOCUMENTS).await.1["rows"][0]["attachment"],
        "<p>ok</p>"
    );
}

#[tokio::test]
async fn formatted_text_is_plain_in_the_export_and_the_history() {
    let (app, _) = rich_documents().await;
    let (_, row) = app
        .post(
            DOCUMENTS,
            json!({ "name": "A", "attachment": "<div>one</div>" }),
        )
        .await;
    let url = format!("{DOCUMENTS}/{}", row["id"]);
    app.patch(
        &url,
        json!({ "attachment": "<h1>Two</h1><div>a &amp; b</div>" }),
    )
    .await;

    let history = app.get(&format!("{url}/history")).await.1;
    assert_eq!(
        history[0]["changes"]["attachment"],
        json!(["one", "Two\na & b"])
    );
    let csv = page(&app, &format!("{DOCUMENTS}/export")).await.1;
    assert!(csv.contains("\"Two\na & b\""), "{csv}");
    assert!(!csv.contains('<'), "{csv}");

    // The same words, formatted differently: only that it changed.
    app.patch(
        &url,
        json!({ "attachment": "<h1>Two</h1><div><em>a &amp; b</em></div>" }),
    )
    .await;
    let history = app.get(&format!("{url}/history")).await.1;
    assert_eq!(history[0]["changes"], json!({ "attachment": null }));
}

/// Documents whose `attachment` column holds formatted text with pictures, on
/// storage that can list its files.
async fn illustrated_documents() -> (App, AppContext, ActiveAdmin) {
    let mut ctx = context().await;
    let dir = std::env::temp_dir().join(format!("station-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    ctx.storage = loco_rs::storage::Storage::single(
        loco_rs::storage::drivers::local::new_with_prefix(&dir).unwrap(),
    )
    .into();
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = illustrated_station().mount(Router::new(), &ctx).unwrap();
    (App { router }, ctx, illustrated_station())
}

fn illustrated_station() -> ActiveAdmin {
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(Field::rich_text("attachment").pictures().required());
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, pid| async move { pid == "admin" })
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really, but it starts like one";

/// Ask for a picture as a visitor who isn't signed in.
async fn visit(app: &App, url: &str) -> (StatusCode, String, Vec<u8>) {
    let request = Request::get(url).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let kind = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, kind, body.to_vec())
}

#[tokio::test]
async fn a_picture_can_be_uploaded_and_seen_by_anyone_with_its_address() {
    let (app, _, _) = illustrated_documents().await;
    // The file's name doesn't matter, only what's in it.
    let url = app.upload("holiday.exe", PNG).await;
    assert!(
        url.starts_with("/admin/pictures/documents/attachment/"),
        "{url}"
    );
    assert!(url.ends_with("/image.png"), "{url}");

    let (status, kind, body) = visit(&app, &url).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/png"));
    assert_eq!(body, PNG);

    // A picture alone is not blank.
    let html = format!("<div><img src=\"{url}\"></div>");
    let (status, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": html }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["attachment"], html);
    // One from elsewhere is dropped, which leaves nothing.
    let (status, _) = app
        .post(
            DOCUMENTS,
            json!({ "name": "A", "attachment": "<img src=\"https://evil.test/a.png\">" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_new_mount_path_keeps_saved_pictures_and_accepts_new_uploads() {
    let (original, ctx, active_admin) = illustrated_documents().await;
    let old_path = original.upload("old.png", PNG).await;
    let html = |url: &str| format!("<img src=\"{url}\">");
    let (_, row) = original
        .post(
            DOCUMENTS,
            json!({ "name": "Old", "attachment": html(&old_path) }),
        )
        .await;
    let id = row["id"].as_i64().unwrap();

    let mounted = App {
        router: active_admin
            .path("/staff/office")
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let documents = "/staff/office/api/resources/documents";
    let (status, row) = mounted.get(&format!("{documents}/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    let moved_path = old_path.replacen("/admin", "/staff/office", 1);
    assert_eq!(row["attachment"], html(&moved_path));
    assert_eq!(visit(&mounted, &moved_path).await.2, PNG);
    assert_eq!(visit(&mounted, &old_path).await.0, StatusCode::NOT_FOUND);

    let (status, _, bytes) = mounted
        .raw(
            "POST",
            &format!("{documents}/uploads/attachment?filename=new.png"),
            "admin",
            PNG.to_vec(),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let upload: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let path = upload["path"].as_str().unwrap();
    assert!(path.starts_with("/staff/office/pictures/documents/attachment/"));
    assert_eq!(visit(&mounted, path).await.2, PNG);
    let (status, row) = mounted
        .patch(
            &format!("{documents}/{id}"),
            json!({ "attachment": html(path) }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(row["attachment"], html(path));
    assert_eq!(stored_body(&ctx, id).await, html(path));

    let removed = illustrated_station()
        .delete_unused_uploads(activeadmin::context_of(&ctx), std::time::Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(removed, 1);
    assert_eq!(visit(&mounted, &moved_path).await.0, StatusCode::NOT_FOUND);

    let (_, row) = original.get(&format!("{DOCUMENTS}/{id}")).await;
    let stored_path = path.replacen("/staff/office", "/admin", 1);
    assert_eq!(row["attachment"], html(&stored_path));
    assert_eq!(visit(&original, &stored_path).await.2, PNG);
}

#[tokio::test]
async fn only_pictures_are_taken_and_only_pictures_are_served() {
    let (app, ctx, _) = illustrated_documents().await;
    let upload = format!("{DOCUMENTS}/uploads/attachment?filename=a.png");
    let (status, body) = app.post(&upload, json!("<svg onload=alert(1)>")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    // A file that isn't one of the pictures can't be reached this way.
    ctx.storage
        .upload(
            std::path::Path::new("station/documents/attachment/ab/image.png"),
            &PNG.to_vec().into(),
        )
        .await
        .unwrap();
    for url in [
        "/admin/pictures/documents/attachment/ab/image.png",
        "/admin/pictures/documents/name/ab/image.png",
        "/admin/pictures/documents/attachment/%2E%2E/image.png",
        "/admin/pictures/documents/attachment/ab/secret.txt",
    ] {
        assert_eq!(visit(&app, url).await.0, StatusCode::NOT_FOUND, "{url}");
    }
}

#[tokio::test]
async fn pictures_no_text_shows_are_cleared_out() {
    let (app, ctx, active_admin) = illustrated_documents().await;
    let shown = app.upload("a.png", PNG).await;
    let abandoned = app.upload("b.png", PNG).await;
    app.post(
        DOCUMENTS,
        json!({ "name": "A", "attachment": format!("<div>x<img src=\"{shown}\"></div>") }),
    )
    .await;

    // Too new to touch: it may be waiting in an open form.
    let hour = std::time::Duration::from_secs(3600);
    assert_eq!(
        active_admin
            .delete_unused_uploads(activeadmin::context_of(&ctx), hour)
            .await
            .unwrap(),
        0
    );

    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let now = std::time::Duration::ZERO;
    assert_eq!(
        active_admin
            .delete_unused_uploads(activeadmin::context_of(&ctx), now)
            .await
            .unwrap(),
        1
    );
    assert_eq!(visit(&app, &shown).await.0, StatusCode::OK);
    assert_eq!(visit(&app, &abandoned).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_pictures_in_anything_but_rich_text() {
    let ctx = context().await;
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name").pictures());
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("can't take pictures"), "{error}");
}
