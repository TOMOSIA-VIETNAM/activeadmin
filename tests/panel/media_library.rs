use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, FileAction, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, documents, products, App, DOCUMENTS, PRODUCTS};

fn library(file: Field) -> Resource {
    Resource::new::<documents::Entity, documents::ActiveModel>("documents", "")
        .title("name")
        .field(Field::text("name").searchable())
        .field(file.label(""))
}

#[tokio::test]
async fn media_uses_file_uploads_and_panel_permissions() {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let media = library(
        Field::file("attachment")
            .visible_if(|_, pid| async move { pid != "metadata" })
            .authorize_files(|_, pid, action| async move {
                pid != "no-download" || action != FileAction::Download
            }),
    )
    .authorize(|_, pid, action| async move {
        pid == "admin" || (pid != "outsider" && action == Action::Read)
    })
    .rows(|_, pid| async move {
        if pid == "admin" {
            Rows::All
        } else {
            Condition::all()
                .add(documents::Column::Name.ne("Private"))
                .into()
        }
    });
    let app = App {
        router: ActiveAdmin::new("Media")
            .open_by_default()
            .locales(&["en", "vi"])
            .authorize(|_, _| async { true })
            .media_library(media, "attachment")
            .resource(
                Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                    .field(Field::text("name"))
                    .field(Field::number("price"))
                    .field(Field::text("status"))
                    .field(Field::belongs_to("category_id", "documents", "name")),
            )
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let mut ids = Vec::new();
    for name in ["Visible", "Private"] {
        let path = app.upload("article.txt", b"content").await;
        let (status, row) = app
            .post(DOCUMENTS, json!({"name":name,"attachment":path}))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        ids.push(row["id"].as_i64().unwrap());
    }
    let (status, body) = app.send("GET", DOCUMENTS, Some("reader"), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    assert_eq!(body["rows"][0]["name"], "Visible");
    let file = |id| format!("{DOCUMENTS}/{id}/files/attachment");
    assert_eq!(
        app.raw("GET", &file(ids[0]), "reader", vec![]).await.2,
        b"content"
    );
    for (id, pid, status) in [
        (ids[1], "reader", StatusCode::NOT_FOUND),
        (ids[0], "outsider", StatusCode::FORBIDDEN),
        (ids[0], "no-download", StatusCode::FORBIDDEN),
        (ids[0], "metadata", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(app.raw("GET", &file(id), pid, vec![]).await.0, status);
    }

    let (_, choices) = app
        .send(
            "GET",
            &format!("{PRODUCTS}/options/category_id"),
            Some("reader"),
            None,
            None,
        )
        .await;
    assert_eq!(choices, json!([{"id":ids[0],"label":"Visible"}]));
    let input = |id| json!({"name":"Uses media","price":1,"status":"draft","category_id":id});
    assert_eq!(
        app.send("POST", PRODUCTS, Some("reader"), Some(input(ids[1])), None)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY,
    );
    assert_eq!(
        app.post(PRODUCTS, input(ids[0])).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        app.delete(&format!("{DOCUMENTS}/{}", ids[0])).await.0,
        StatusCode::CONFLICT
    );

    for (language, title, file) in [
        ("en", "Media library", "File"),
        ("vi", "Thư viện media", "Tệp"),
    ] {
        let (status, meta) = app
            .send(
                "GET",
                "/admin/api/meta",
                Some("reader"),
                None,
                Some(language),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(meta["resources"][0]["label"], title);
        assert_eq!(meta["resources"][0]["fields"][1]["label"], file);
    }
    let (_, meta) = app
        .send("GET", "/admin/api/meta", Some("metadata"), None, None)
        .await;
    assert_eq!(meta["resources"][0]["fields"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn media_mount_requires_a_file_and_explicit_permissions() {
    let ctx = context().await;
    let active_admin = || {
        ActiveAdmin::new("Media")
            .open_by_default()
            .authorize(|_, _| async { true })
            .locale("vi")
    };
    let error = active_admin()
        .media_library(library(Field::file("attachment")), "attachment")
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("quy tắc cấp quyền"), "{error}");

    let error = active_admin()
        .media_library(
            library(Field::text("attachment")).authorize(|_, _, _| async { true }),
            "attachment",
        )
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(
        error.to_string().contains("phải là trường một tệp"),
        "{error}"
    );
}
