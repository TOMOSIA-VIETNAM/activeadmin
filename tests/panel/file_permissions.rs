//! Who may upload, download and delete the files of a field.
//!
//! `admin` may do everything. `reader` may not download, `keeper` may not
//! delete, `viewer` may not upload.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, FileAction, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, documents, App, DOCUMENTS};

fn rule(field: Field) -> Field {
    field.authorize_files(|_, pid, action| async move {
        !matches!(
            (pid.as_str(), action),
            ("reader", FileAction::Download)
                | ("keeper", FileAction::Delete)
                | ("viewer", FileAction::Upload)
        )
    })
}

/// An app with one document that holds a file, and that document's url and
/// the file's path.
async fn app() -> (App, String, String) {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(rule(Field::file("attachment")));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let path = app.upload("a.txt", b"a").await;
    let (status, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": path }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{DOCUMENTS}/{}", row["id"]);
    (app, url, path)
}

async fn as_user(
    app: &App,
    pid: &str,
    method: &str,
    url: &str,
    body: Value,
) -> (StatusCode, Value) {
    app.send(method, url, Some(pid), Some(body), None).await
}

#[tokio::test]
async fn a_refused_download_is_forbidden() {
    let (app, url, _) = app().await;
    let file = format!("{url}/files/attachment");
    let status = |pid: &'static str| {
        let (app, file) = (&app, &file);
        async move { app.raw("GET", file, pid, Vec::new()).await.0 }
    };
    assert_eq!(status("admin").await, StatusCode::OK);
    assert_eq!(status("keeper").await, StatusCode::OK);
    assert_eq!(status("reader").await, StatusCode::FORBIDDEN);
    // The same for a record that isn't there.
    let missing = format!("{DOCUMENTS}/999/files/attachment");
    assert_eq!(
        app.raw("GET", &missing, "reader", Vec::new()).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_refused_upload_is_forbidden() {
    let (app, _, _) = app().await;
    let url = format!("{DOCUMENTS}/uploads/attachment?filename=b.txt");
    assert_eq!(
        app.raw("POST", &url, "viewer", vec![1]).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.raw("POST", &url, "keeper", vec![1]).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn a_file_cannot_be_put_in_a_record_without_the_right_to_upload() {
    let (app, url, _) = app().await;
    let other = app.upload("b.txt", b"b").await;
    let new = json!({ "name": "B", "attachment": other });
    let (status, body) = as_user(&app, "viewer", "POST", DOCUMENTS, new).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["attachment"].is_string(), "{body}");

    let (status, body) = as_user(
        &app,
        "viewer",
        "PATCH",
        &url,
        json!({ "attachment": other }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn a_file_cannot_be_taken_out_by_any_shape_of_save() {
    let (app, url, path) = app().await;
    let other = app.upload("b.txt", b"b").await;
    for (method, input) in [
        ("PATCH", json!({ "attachment": null })),
        ("PATCH", json!({ "attachment": "" })),
        ("PATCH", json!({ "attachment": other })),
        ("PUT", json!({ "name": "A", "attachment": null })),
    ] {
        let (status, body) = as_user(&app, "keeper", method, &url, input.clone()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{input}: {body}");
        assert_eq!(app.get(&url).await.1["attachment"], path, "{input}");
    }
    let file = format!("{url}/files/attachment");
    assert_eq!(app.raw("GET", &file, "admin", Vec::new()).await.2, b"a");
}

#[tokio::test]
async fn the_rest_of_the_record_can_still_be_edited() {
    let (app, url, path) = app().await;
    for pid in ["keeper", "viewer", "reader"] {
        let input = json!({ "name": pid, "attachment": path });
        let (status, body) = as_user(&app, pid, "PATCH", &url, input).await;
        assert_eq!(status, StatusCode::OK, "{pid}: {body}");
    }
    // Taking out is a right of its own: not being allowed to upload doesn't stop it.
    let (status, body) =
        as_user(&app, "viewer", "PATCH", &url, json!({ "attachment": null })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn the_panel_is_told_what_to_leave_out() {
    let (app, _, _) = app().await;
    for (pid, denied) in [
        ("reader", json!(["download"])),
        ("keeper", json!(["delete"])),
        ("viewer", json!(["upload"])),
        ("admin", Value::Null),
    ] {
        let (_, meta) = app
            .send("GET", "/admin/api/meta", Some(pid), None, None)
            .await;
        let fields = meta["resources"][0]["fields"].as_array().unwrap();
        let field = fields.iter().find(|f| f["key"] == "attachment").unwrap();
        assert_eq!(field["denied_files"], denied, "{pid}");
    }
}

#[tokio::test]
async fn a_file_rule_on_another_kind_of_field_is_refused_at_mount() {
    let ctx = context().await;
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(rule(Field::text("name")));
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&result, Err(error) if error.to_string().contains("authorize_files")),
        "{result:?}"
    );
}
