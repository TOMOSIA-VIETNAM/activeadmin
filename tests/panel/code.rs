//! Code and configuration typed into an editor.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Language, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, names, page, App};

const SNIPPETS: &str = "/admin/api/resources/snippets";

mod snippets {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "snippets")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub config: Option<String>,
        pub script: Option<String>,
        pub notes: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn resource(fields: Vec<Field>) -> Resource {
    let resource = Resource::new::<snippets::Entity, snippets::ActiveModel>("snippets", "Snippets")
        .exportable();
    fields.into_iter().fold(resource, Resource::field)
}

fn active_admin(fields: Vec<Field>) -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource(fields))
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(snippets::Entity);
    ctx.db.execute(&table).await.unwrap();
    let fields = vec![
        Field::text("name"),
        Field::code("config").language(Language::Yaml).filterable(),
        Field::code("script").language(Language::Json).rows(12),
        Field::code("notes"),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn code_is_kept_as_it_was_typed() {
    let app = app().await;
    let config = "name: demo\nitems:\n  - a\n  - b\n";
    let body =
        json!({ "name": "A", "config": config, "script": "{ \"a\": 1 }", "notes": "{ not json" });
    let (status, row) = app.post(SNIPPETS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["config"], config);
    assert_eq!(row["script"], "{ \"a\": 1 }");
    assert_eq!(row["notes"], "{ not json");
}

#[tokio::test]
async fn a_language_that_can_tell_refuses_what_is_not_in_it() {
    let app = app().await;
    for (key, text) in [("script", "{ nope"), ("config", "a: [1, 2")] {
        let (status, body) = app.post(SNIPPETS, json!({ "name": "A", key: text })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{key}: {body}");
        assert!(body["errors"][key].is_string(), "{key}: {body}");
    }
}

#[tokio::test]
async fn the_interface_is_told_the_language_and_height() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[1]["kind"], "code");
    assert_eq!(fields[1]["language"], "yaml");
    assert_eq!(fields[2]["language"], "json");
    assert_eq!(fields[2]["rows"], 12);
    assert_eq!(fields[3]["language"], serde_json::Value::Null);
}

#[tokio::test]
async fn code_is_filtered_and_exported_as_text() {
    let app = app().await;
    for (name, config) in [("A", "mode: fast"), ("B", "mode: slow")] {
        app.post(SNIPPETS, json!({ "name": name, "config": config }))
            .await;
    }
    let (status, list) = app.get(&format!("{SNIPPETS}?f.config=slow")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["B"]);
    let (_, csv) = page(&app, &format!("{SNIPPETS}/export")).await;
    assert!(csv.contains("mode: fast"), "{csv}");
}

#[tokio::test]
async fn refuses_a_language_on_anything_but_code() {
    let ctx = context().await;
    let fields = vec![Field::text("name").language(Language::Json)];
    let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
    assert!(error.to_string().contains("language"), "{error}");
}
