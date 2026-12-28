//! Settings edited as rows of a key and a value.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, page, App};

const GADGETS: &str = "/admin/api/resources/gadgets";

mod gadgets {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "gadgets")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub meta: Option<Json>,
        pub specs: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn active_admin(fields: Vec<Field>) -> ActiveAdmin {
    let resource =
        Resource::new::<gadgets::Entity, gadgets::ActiveModel>("gadgets", "Gadgets").exportable();
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(fields.into_iter().fold(resource, Resource::field))
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(gadgets::Entity);
    ctx.db.execute(&table).await.unwrap();
    let fields = vec![
        Field::text("name"),
        Field::key_value("meta")
            .key_label("Property")
            .value_label("Setting")
            .add_label("Add property")
            .remove_label("Delete %{key}"),
        Field::key_value("specs")
            .fixed_keys(&["color", "size"])
            .row_hint("color", "A name like red"),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn pairs_of_text_are_kept() {
    let app = app().await;
    let pairs = json!({ "owner": "ann", "note": "" });
    let (status, row) = app
        .post(GADGETS, json!({ "name": "A", "meta": pairs }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["meta"], pairs);
}

#[tokio::test]
async fn anything_but_text_under_a_key_is_refused() {
    let app = app().await;
    for bad in [
        json!(["a", "b"]),
        json!("text"),
        json!({ "a": 1 }),
        json!({ "a": { "b": "c" } }),
        json!({ "  ": "blank key" }),
    ] {
        let (status, body) = app.post(GADGETS, json!({ "name": "A", "meta": bad })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["meta"].is_string(), "{bad}: {body}");
    }
}

#[tokio::test]
async fn two_rows_with_one_key_are_told_so() {
    let app = app().await;
    // What the form sends while two rows share a key, or one has none.
    for rows in [json!([["a", "1"], ["a", "2"]]), json!([["", "x"]])] {
        let (status, body) = app
            .post(GADGETS, json!({ "name": "A", "meta": rows }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{rows}: {body}");
        let message = body["errors"]["meta"].as_str().unwrap();
        assert!(message.contains("key on every row"), "{message}");
    }
}

#[tokio::test]
async fn fixed_keys_are_all_that_is_taken() {
    let app = app().await;
    let (status, row) = app
        .post(GADGETS, json!({ "name": "A", "specs": { "color": "red" } }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let (status, body) = app
        .post(
            GADGETS,
            json!({ "name": "B", "specs": { "color": "red", "weight": "9" } }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["specs"].is_string(), "{body}");
}

#[tokio::test]
async fn the_interface_is_told_the_fixed_keys() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[1]["kind"], "key_value");
    assert_eq!(fields[1]["fixed_keys"], serde_json::Value::Null);
    assert_eq!(fields[1]["key_label"], "Property");
    assert_eq!(fields[1]["value_label"], "Setting");
    assert_eq!(fields[1]["add_label"], "Add property");
    assert_eq!(fields[1]["remove_label"], "Delete %{key}");
    assert_eq!(fields[2]["key_label"], serde_json::Value::Null);
    assert_eq!(
        fields[2]["row_hints"],
        json!({ "color": "A name like red" })
    );
    assert_eq!(fields[2]["fixed_keys"], json!(["color", "size"]));
}

#[tokio::test]
async fn the_csv_reads_pair_by_pair() {
    let app = app().await;
    app.post(
        GADGETS,
        json!({ "name": "A", "meta": { "owner": "ann", "site": "north" } }),
    )
    .await;
    let (_, csv) = page(&app, &format!("{GADGETS}/export")).await;
    assert!(csv.contains("owner: ann; site: north"), "{csv}");
}

#[tokio::test]
async fn refuses_fixed_keys_that_cannot_work() {
    let ctx = context().await;
    for fields in [
        vec![Field::text("name").fixed_keys(&["a"])],
        vec![Field::text("name").key_label("Key")],
        vec![Field::text("name").add_label("Add")],
        vec![Field::text("name").remove_label("Remove")],
        vec![Field::text("name").row_hint("a", "x")],
        vec![Field::key_value("meta").row_hint("a", "x")],
        vec![Field::key_value("meta")
            .fixed_keys(&["b"])
            .row_hint("a", "x")],
        vec![Field::key_value("meta").fixed_keys(&["a", "a"])],
        vec![Field::key_value("meta").fixed_keys(&[" "])],
    ] {
        let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains("key"), "{error}");
    }
}
