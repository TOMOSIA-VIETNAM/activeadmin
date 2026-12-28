//! Uploads, downloads, and clearing out what no record holds.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, documents, App, DOCUMENTS};

/// Documents with a file, kept in memory. `staff` may only read.
async fn documents_app() -> App {
    documents_with_storage().await.0
}

/// The same, handing out the context to look into its storage.
async fn documents_with_storage() -> (App, AppContext) {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(Field::file("attachment"))
        .authorize(|_, pid, action| async move { pid == "admin" || action == Action::Read });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

#[tokio::test]
async fn a_file_is_uploaded_saved_and_downloaded_as_an_attachment() {
    let app = documents_app().await;
    // Bigger than axum's usual limit.
    let content = vec![7u8; 3 * 1024 * 1024];
    let path = app.upload("..%2F..%2Fmy%20page.html", &content).await;
    assert!(path.starts_with("station/documents/attachment/"));
    assert!(path.ends_with("/my_page.html"), "{path}");

    let (status, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": path }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{DOCUMENTS}/{}", row["id"]);
    let file = format!("{url}/files/attachment");

    // Readers may download it.
    let (status, headers, body) = app.raw("GET", &file, "staff", Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, content);
    assert_eq!(headers["content-type"], "application/octet-stream");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename*=UTF-8''my_page.html"
    );

    // A replace that doesn't mention the file keeps it; null removes it.
    let (_, kept) = app.put(&url, json!({ "name": "B" })).await;
    assert_eq!(kept["attachment"], path.as_str());
    let (_, cleared) = app
        .put(&url, json!({ "name": "B", "attachment": null }))
        .await;
    assert_eq!(cleared["attachment"], Value::Null);
    assert_eq!(app.get(&file).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_record_cannot_point_at_some_other_file() {
    let app = documents_app().await;
    for path in [
        "secrets.env",
        "/etc/passwd",
        "station/documents/attachment/../../../secrets.env",
        "station/documents/attachment/a/../secret",
        "station/documents/attachment/a/b/c",
        "station/other/attachment/abc/file",
    ] {
        let (status, body) = app
            .post(DOCUMENTS, json!({ "name": "A", "attachment": path }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}: {body}");
    }
}

/// Documents of which everyone sees the ones named after them. `field` is the
/// one for the file.
async fn own_documents(field: Field) -> App {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(field)
        .authorize(|_, _, _| async { true })
        .rows(
            |_, pid| async move { Condition::all().add(documents::Column::Name.starts_with(pid)) },
        );
    let router = ActiveAdmin::new("Test")
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

#[tokio::test]
async fn a_file_of_a_record_out_of_reach_cannot_be_taken() {
    let app = own_documents(Field::file("attachment")).await;
    let path = app.upload("salaries.pdf", b"secret").await;
    let of = |name: &str| json!({ "name": name, "attachment": path });
    let (status, theirs) = app.post(DOCUMENTS, of("admin one")).await;
    assert_eq!(status, StatusCode::CREATED, "{theirs}");

    // Knowing the path is not enough, for a new record or one of their own.
    let (status, refused) = app.staff("POST", DOCUMENTS, Some(of("staff one"))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(refused.to_string().contains("can't download"), "{refused}");
    let (_, own) = app
        .staff("POST", DOCUMENTS, Some(json!({ "name": "staff two" })))
        .await;
    let own = format!("{DOCUMENTS}/{}", own["id"]);
    let (status, _) = app.staff("PATCH", &own, Some(of("staff two"))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Whoever could download it anyway may use it again, and saving a record
    // with the file it holds is no taking.
    let (status, copy) = app.post(DOCUMENTS, of("admin two")).await;
    assert_eq!(status, StatusCode::CREATED, "{copy}");
    let url = format!("{DOCUMENTS}/{}", copy["id"]);
    let (status, saved) = app.patch(&url, of("admin three")).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
}

#[tokio::test]
async fn a_file_that_may_not_be_downloaded_cannot_be_taken_either() {
    let field = Field::file("attachment")
        .authorize_files(|_, _, action| async move { action != activeadmin::FileAction::Download });
    let app = own_documents(field).await;
    let path = app.upload("salaries.pdf", b"secret").await;
    let of = |name: &str| json!({ "name": name, "attachment": path });
    // Fresh from uploading it, it is held by nobody.
    let (status, row) = app.post(DOCUMENTS, of("admin one")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let (status, _) = app.post(DOCUMENTS, of("admin two")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn uploading_needs_permission_to_write_and_a_file_field() {
    let app = documents_app().await;
    let url = format!("{DOCUMENTS}/uploads/attachment?filename=a");
    assert_eq!(
        app.raw("POST", &url, "staff", vec![1]).await.0,
        StatusCode::FORBIDDEN
    );
    let wrong = format!("{DOCUMENTS}/uploads/name?filename=a");
    assert_eq!(
        app.raw("POST", &wrong, "admin", vec![1]).await.0,
        StatusCode::NOT_FOUND
    );
    let too_big = vec![0u8; 10 * 1024 * 1024 + 1];
    assert_eq!(
        app.raw("POST", &url, "admin", too_big).await.0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

async fn in_storage(ctx: &AppContext, path: &str) -> bool {
    ctx.storage
        .download::<Vec<u8>>(std::path::Path::new(path))
        .await
        .is_ok()
}

#[tokio::test]
async fn a_file_is_deleted_once_no_record_holds_it() {
    let (app, ctx) = documents_with_storage().await;
    let (first, second) = (app.upload("a", b"a").await, app.upload("b", b"b").await);
    let document = |path: &str| json!({ "name": "A", "attachment": path });
    let (_, one) = app.post(DOCUMENTS, document(&first)).await;
    let (_, two) = app.post(DOCUMENTS, document(&first)).await;
    let one = format!("{DOCUMENTS}/{}", one["id"]);
    let two = format!("{DOCUMENTS}/{}", two["id"]);

    // Changing something else keeps the file.
    app.patch(&one, json!({ "name": "B" })).await;
    app.put(&one, json!({ "name": "C" })).await;
    assert!(in_storage(&ctx, &first).await);

    // Replaced on one record, but the other still holds it.
    app.patch(&one, document(&second)).await;
    assert!(in_storage(&ctx, &first).await);
    assert_eq!(app.delete(&two).await.0, StatusCode::NO_CONTENT);
    assert!(!in_storage(&ctx, &first).await);

    // Removing it from a record deletes it too.
    assert!(in_storage(&ctx, &second).await);
    app.patch(&one, json!({ "attachment": null })).await;
    assert!(!in_storage(&ctx, &second).await);
}

#[tokio::test]
async fn a_file_the_panel_did_not_upload_is_left_alone() {
    let (app, ctx) = documents_with_storage().await;
    let path = "imports/report.pdf";
    ctx.storage
        .upload(std::path::Path::new(path), &"kept".into())
        .await
        .unwrap();
    // As the app itself might have saved it.
    let row = documents::ActiveModel {
        name: sea_orm::Set("A".to_string()),
        attachment: sea_orm::Set(Some(path.to_string())),
        ..Default::default()
    };
    let row = sea_orm::ActiveModelTrait::insert(row, &ctx.db)
        .await
        .unwrap();

    let url = format!("{DOCUMENTS}/{}", row.id);
    assert_eq!(app.delete(&url).await.0, StatusCode::NO_CONTENT);
    assert!(in_storage(&ctx, path).await);
}

fn documents_station() -> ActiveAdmin {
    ActiveAdmin::new("Test").open_by_default().resource(
        Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
            .field(Field::text("name"))
            .field(Field::file("attachment")),
    )
}

/// Upload two files, save one in a record, and sweep.
async fn sweeps_only_what_no_record_holds(app: App, ctx: AppContext) {
    let (saved, abandoned) = (app.upload("a", b"a").await, app.upload("b", b"b").await);
    app.post(DOCUMENTS, json!({ "name": "A", "attachment": saved }))
        .await;
    let other = "imports/report.pdf";
    ctx.storage
        .upload(std::path::Path::new(other), &"kept".into())
        .await
        .unwrap();
    let active_admin = documents_station();

    // Too fresh: its form may still be open.
    let hour = std::time::Duration::from_secs(3600);
    assert_eq!(
        active_admin
            .delete_unused_uploads(activeadmin::context_of(&ctx), hour)
            .await
            .unwrap(),
        0
    );
    assert!(in_storage(&ctx, &abandoned).await);

    let now = std::time::Duration::ZERO;
    assert_eq!(
        active_admin
            .delete_unused_uploads(activeadmin::context_of(&ctx), now)
            .await
            .unwrap(),
        1
    );
    assert!(!in_storage(&ctx, &abandoned).await);
    assert!(in_storage(&ctx, &saved).await);
    assert!(in_storage(&ctx, other).await);
}

#[tokio::test]
async fn abandoned_uploads_can_be_swept() {
    let (app, ctx) = documents_with_storage().await;
    sweeps_only_what_no_record_holds(app, ctx).await;
}

#[tokio::test]
async fn abandoned_uploads_can_be_swept_from_disk() {
    let dir = std::env::temp_dir().join(format!("activeadmin-sweep-{}", std::process::id()));
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(
        loco_rs::storage::drivers::local::new_with_prefix(&dir).unwrap(),
    )
    .into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let router = documents_station()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    sweeps_only_what_no_record_holds(App { router }, ctx).await;
    std::fs::remove_dir_all(dir).unwrap();
}

/// Documents whose attachment takes only what `field` says.
async fn mounting(field: Field) -> Result<App, String> {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(field)
        .authorize(|_, _, _| async { true });
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .map(|router| App { router })
        .map_err(|e| e.to_string())
}

#[tokio::test]
async fn refuses_a_file_the_field_does_not_take() {
    let field = Field::file("attachment")
        .accept(&["image/*", ".csv"])
        .max_size(11 * 1024 * 1024);
    let app = mounting(field).await.unwrap();
    let send = |name: &'static str, content: Vec<u8>| {
        let url = format!("{DOCUMENTS}/uploads/attachment?filename={name}");
        let app = &app;
        async move {
            let (status, _, body) = app.raw("POST", &url, "admin", content).await;
            (status, String::from_utf8(body).unwrap())
        }
    };
    let png = b"\x89PNG\r\n\x1a\nrest".to_vec();

    let (status, body) = send("a.png", png.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    for (name, content) in [("a.png", b"<html>".to_vec()), ("a.html", png.clone())] {
        let (status, body) = send(name, content).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name}: {body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            body["errors"]["attachment"], "Attachment must be one of: image/*, .csv",
            "{body}"
        );
    }

    // Past the usual 10 MB, up to the field's own limit.
    let (status, body) = send("a.csv", vec![b'a'; 10 * 1024 * 1024 + 1]).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (status, _) = send("a.csv", vec![b'a'; 11 * 1024 * 1024 + 1]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);

    let meta = app.get("/admin/api/meta").await.1;
    let shown = &meta["resources"][0]["fields"][1];
    assert_eq!(shown["accept"], json!(["image/*", ".csv"]), "{meta}");
    assert_eq!(shown["max_size"], 11 * 1024 * 1024);
}

#[tokio::test]
async fn holds_each_field_to_its_own_size() {
    let app = mounting(Field::file("attachment").max_size(4))
        .await
        .unwrap();
    let url = format!("{DOCUMENTS}/uploads/attachment?filename=a");
    let (status, _, body) = app.raw("POST", &url, "admin", vec![1; 5]).await;
    let body = String::from_utf8(body).unwrap();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body.contains("Attachment can be at most"), "{body}");
    assert_eq!(
        app.raw("POST", &url, "admin", vec![1; 4]).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn refuses_an_upload_rule_at_boot() {
    for field in [
        Field::file("attachment").accept(&["text/csv"]),
        Field::file("attachment").max_size(0),
        Field::text("attachment").accept(&["image/*"]),
    ] {
        let refused = mounting(field).await.err().expect("mounted");
        assert!(refused.contains("field `attachment`"), "{refused}");
    }
}

#[tokio::test]
async fn a_file_gone_from_the_storage_is_an_error_and_no_empty_download() {
    let (app, ctx) = documents_with_storage().await;
    let path = app.upload("report.pdf", b"kept").await;
    let (_, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": path }))
        .await;
    ctx.storage
        .delete(std::path::Path::new(&path))
        .await
        .unwrap();
    let file = format!("{DOCUMENTS}/{}/files/attachment", row["id"]);
    let (status, headers, _) = app.raw("GET", &file, "staff", Vec::new()).await;
    assert!(status.is_server_error(), "{status}");
    assert!(!headers.contains_key("content-disposition"));
}
