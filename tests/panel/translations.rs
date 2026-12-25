//! Fields with a value for each language.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, App};

mod articles {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "articles")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub title: Json,
        pub summary: Option<Json>,
        pub slug: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const ARTICLES: &str = "/admin/api/resources/articles";

fn articles() -> Resource {
    Resource::new::<articles::Entity, articles::ActiveModel>("articles", "Articles")
        .field(
            Field::text("title")
                .required()
                .max_len(10)
                .searchable()
                .translatable(&["en", "vi"]),
        )
        .field(Field::textarea("summary").translatable(&["en", "vi"]))
        .field(Field::text("slug"))
        .exportable()
}

async fn app_with(resource: Resource) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(articles::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn made(app: &App, title: Value) -> (StatusCode, Value) {
    app.post(ARTICLES, json!({ "title": title, "slug": "a" }))
        .await
}

#[tokio::test]
async fn keeps_what_each_language_holds_and_drops_the_blank() {
    let app = app_with(articles()).await;
    let (code, row) = made(&app, json!({ "en": "Hello", "vi": "Xin chào" })).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["title"], json!({ "en": "Hello", "vi": "Xin chào" }));
    // Blank is nothing, and a column that may be empty says so.
    assert!(row["summary"].is_null(), "{row}");

    let (_, row) = made(&app, json!({ "en": "Hi", "vi": "  " })).await;
    assert_eq!(row["title"], json!({ "en": "Hi" }));

    let url = format!("{ARTICLES}/{}", row["id"]);
    let (code, saved) = app
        .patch(&url, json!({ "summary": { "vi": "Tóm tắt" } }))
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["summary"], json!({ "vi": "Tóm tắt" }));
    // The title wasn't sent, so it's as it was.
    assert_eq!(saved["title"], json!({ "en": "Hi" }));
}

#[tokio::test]
async fn required_is_asked_of_the_default_language_only() {
    let app = app_with(articles()).await;
    let (code, error) = made(&app, json!({ "vi": "Chỉ tiếng Việt" })).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["title"].is_string(), "{error}");
    let (code, _) = made(&app, json!({ "en": "", "vi": "x" })).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    let (code, _) = made(&app, Value::Null).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    let (code, row) = made(&app, json!({ "en": "English" })).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
}

#[tokio::test]
async fn each_language_is_held_to_the_fields_rules() {
    let app = app_with(articles()).await;
    let (code, error) = made(
        &app,
        json!({ "en": "short", "vi": "this one is far too long" }),
    )
    .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    // It says which language.
    let said = error["errors"]["title"].as_str().unwrap();
    assert!(said.contains("(vi)"), "{said}");
}

#[tokio::test]
async fn only_the_languages_declared_are_taken() {
    let app = app_with(articles()).await;
    let (code, _) = made(&app, json!({ "en": "Hello", "fr": "Bonjour" })).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    let (code, _) = made(&app, json!("Hello")).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    let (code, _) = made(&app, json!({ "en": 5 })).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_search_looks_in_every_language() {
    let app = app_with(articles()).await;
    made(&app, json!({ "en": "Apple", "vi": "Quả táo" })).await;
    made(&app, json!({ "en": "Pear", "vi": "Quả lê" })).await;
    for (text, count) in [("Apple", 1), ("táo", 1), ("Quả", 2), ("nothing", 0)] {
        let (code, page) = app.get(&format!("{ARTICLES}?q={text}")).await;
        assert_eq!(code, StatusCode::OK, "{page}");
        assert_eq!(
            page["rows"].as_array().unwrap().len(),
            count,
            "{text}: {page}"
        );
    }
}

#[tokio::test]
async fn an_export_has_a_column_for_each_language() {
    let app = app_with(articles()).await;
    made(&app, json!({ "en": "Apple", "vi": "Táo" })).await;
    made(&app, json!({ "en": "Pear" })).await;
    let (status, _, body) = app
        .raw(
            "GET",
            &format!("{ARTICLES}/export?sort=id"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(body).unwrap();
    let lines: Vec<_> = text.trim_start_matches('\u{feff}').lines().collect();
    assert!(
        lines[0].starts_with("ID,Title (en),Title (vi),Summary (en),Summary (vi),Slug"),
        "{text}"
    );
    assert!(text.contains("Apple,Táo,,,a"), "{text}");
    assert!(text.contains("Pear,,,,a"), "{text}");
}

#[tokio::test]
async fn is_told_to_the_interface() {
    let app = app_with(articles()).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let resource = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "articles")
        .unwrap();
    let field = |key: &str| {
        resource["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["key"] == key)
            .unwrap()
            .clone()
    };
    assert_eq!(field("title")["translations"], json!(["en", "vi"]));
    assert!(field("slug").get("translations").is_none());
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let app_for = |field: Field, text_column: bool| async move {
        let ctx = context().await;
        let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(articles::Entity);
        ctx.db.execute(&table).await.unwrap();
        let key = if text_column { "slug" } else { "title" };
        let _ = key;
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<articles::Entity, articles::ActiveModel>("articles", "Articles")
                    .field(field),
            )
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    for (field, said, text_column) in [
        (
            Field::text("slug").translatable(&["en"]),
            "JSON column",
            true,
        ),
        (
            Field::number("title").translatable(&["en"]),
            "`text`, `textarea`",
            false,
        ),
        (Field::text("title").translatable(&[]), "", false),
        (
            Field::text("title").translatable(&["en", "en"]),
            "twice",
            false,
        ),
        (
            Field::text("title").translatable(&["en", " "]),
            "is empty",
            false,
        ),
        (
            Field::text("title").sortable().translatable(&["en"]),
            "can't be sortable",
            false,
        ),
        (
            Field::text("title").filterable().translatable(&["en"]),
            "can't be sortable",
            false,
        ),
        (
            Field::text("title").default("x").translatable(&["en"]),
            "`default`",
            false,
        ),
    ] {
        let refused = app_for(field, text_column).await;
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
