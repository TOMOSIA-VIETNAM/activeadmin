//! Markdown typed with a preview.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, page, App};

const NOTES: &str = "/admin/api/resources/notes";

mod notes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "notes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub title: String,
        pub body: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn active_admin(fields: Vec<Field>) -> ActiveAdmin {
    let resource =
        Resource::new::<notes::Entity, notes::ActiveModel>("notes", "Notes").exportable();
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(fields.into_iter().fold(resource, Resource::field))
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(notes::Entity);
    ctx.db.execute(&table).await.unwrap();
    let fields = vec![
        Field::text("title"),
        Field::markdown("body").max_len(40).filterable().rows(12),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn markdown_is_kept_as_typed() {
    let app = app().await;
    let body = "# Title\n\nSome **bold** <b>html</b>";
    let (status, row) = app.post(NOTES, json!({ "title": "A", "body": body })).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["body"], body);
}

#[tokio::test]
async fn its_length_is_checked_like_text() {
    let app = app().await;
    let long = "x".repeat(41);
    let (status, body) = app.post(NOTES, json!({ "title": "A", "body": long })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["body"].is_string(), "{body}");
}

#[tokio::test]
async fn the_interface_is_told_it_is_markdown() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let field = &meta["resources"][0]["fields"][1];
    assert_eq!(field["kind"], "markdown");
    assert_eq!(field["rows"], 12);
    assert_eq!(field["on_index"], false);
}

#[tokio::test]
async fn markdown_is_filtered_and_exported_as_written() {
    let app = app().await;
    for (title, body) in [("A", "*fast* mode"), ("B", "slow mode")] {
        app.post(NOTES, json!({ "title": title, "body": body }))
            .await;
    }
    let (status, list) = app.get(&format!("{NOTES}?f.body=slow")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let titles: Vec<_> = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].clone())
        .collect();
    assert_eq!(titles, [json!("B")]);
    let (_, csv) = page(&app, &format!("{NOTES}/export")).await;
    assert!(csv.contains("*fast* mode"), "{csv}");
}

#[tokio::test]
async fn refuses_a_language_on_markdown() {
    let ctx = context().await;
    let fields = vec![Field::markdown("body").language(activeadmin::Language::Json)];
    let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
    assert!(error.to_string().contains("language"), "{error}");
}
