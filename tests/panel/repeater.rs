//! A list of items, each a small group of fields, in one JSON column.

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
        pub links: Option<Json>,
        pub steps: Json,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn links() -> Field {
    Field::repeater(
        "links",
        [
            Field::text("label").required(),
            Field::text("url").max_len(20),
            Field::select("kind", &[("page", "Page"), ("file", "File")]),
            Field::tags("labels"),
            Field::select("sizes", &[("s", "S"), ("m", "M")]).multiple(),
            Field::code("snippet"),
            Field::markdown("note"),
        ],
    )
    .item_title("label")
    .min(1)
    .max(3)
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
        links(),
        Field::repeater("steps", [Field::text("what")]).optional(),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn items_are_kept_in_order() {
    let app = app().await;
    let items = json!([
        { "label": "Docs", "url": "/docs", "kind": "page" },
        { "label": "Blog", "url": "/blog", "kind": null },
    ]);
    let (status, row) = app
        .post(GADGETS, json!({ "name": "A", "links": items }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let kept = row["links"].as_array().unwrap();
    assert_eq!(kept.len(), 2);
    for (kept, sent) in kept.iter().zip(items.as_array().unwrap()) {
        for key in ["label", "url", "kind"] {
            assert_eq!(kept[key], sent[key], "{key}");
        }
    }
    // What no item field names is dropped.
    let (_, row) = app
        .post(
            GADGETS,
            json!({ "name": "B", "links": [{ "label": "X", "other": 1 }] }),
        )
        .await;
    assert_eq!(row["links"][0]["label"], "X");
    assert!(row["links"][0].get("other").is_none(), "{row}");
    assert!(row["links"][0]["url"].is_null(), "{row}");
}

#[tokio::test]
async fn tags_choices_code_and_markdown_are_kept_and_checked() {
    let app = app().await;
    let item = json!({
        "label": "L", "labels": ["a", "b"], "sizes": ["s", "m"],
        "snippet": "let x = 1;", "note": "# Hi",
    });
    let (status, row) = app
        .post(GADGETS, json!({ "name": "A", "links": [item] }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["links"][0]["labels"], json!(["a", "b"]));
    assert_eq!(row["links"][0]["sizes"], json!(["s", "m"]));
    let (status, body) = app
        .post(
            GADGETS,
            json!({ "name": "A", "links": [{ "label": "L", "sizes": ["xl"] }] }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["links.0.sizes"].is_string(), "{body}");
}

#[tokio::test]
async fn the_apps_own_rule_sees_the_list() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(gadgets::Entity);
    ctx.db.execute(&table).await.unwrap();
    let rule = Field::repeater("links", [Field::text("label")]).validate(|items| {
        let labels: Vec<_> = items
            .as_array()
            .unwrap()
            .iter()
            .map(|i| &i["label"])
            .collect();
        if labels
            .iter()
            .enumerate()
            .any(|(at, l)| labels[..at].contains(l))
        {
            Err("Labels must be different".into())
        } else {
            Ok(())
        }
    });
    let app = App {
        router: active_admin(vec![
            Field::text("name"),
            rule,
            Field::repeater("steps", [Field::text("what")]).optional(),
        ])
        .mount(Router::new(), &ctx)
        .unwrap(),
    };
    let item = json!({ "label": "Same" });
    let (status, body) = app
        .post(GADGETS, json!({ "name": "A", "links": [item, item] }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"]["links"], "Labels must be different");
    let (status, row) = app
        .post(
            GADGETS,
            json!({ "name": "A", "links": [item, { "label": "Other" }] }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
}

#[tokio::test]
async fn an_error_is_named_by_its_item_and_field() {
    let app = app().await;
    let (status, body) = app
        .post(
            GADGETS,
            json!({ "name": "A", "links": [
                { "label": "Ok", "url": "/a" },
                { "label": "", "url": "x".repeat(30) },
                { "label": "Z", "kind": "nope" },
            ]}),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let errors = &body["errors"];
    assert!(errors["links.1.label"].is_string(), "{body}");
    assert!(errors["links.1.url"].is_string(), "{body}");
    assert!(errors["links.2.kind"].is_string(), "{body}");
    assert!(errors["links.0.label"].is_null(), "{body}");
}

#[tokio::test]
async fn the_number_of_items_is_limited() {
    let app = app().await;
    let item = json!({ "label": "L" });
    for (items, said) in [
        (json!([]), "the minimum is 1"),
        (json!([item, item, item, item]), "the maximum is 3"),
    ] {
        let (status, body) = app
            .post(GADGETS, json!({ "name": "A", "links": items }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        let message = body["errors"]["links"].as_str().unwrap();
        assert!(message.contains(said), "{said}: {message}");
    }
}

#[tokio::test]
async fn a_list_that_is_not_a_list_of_objects_is_refused() {
    let app = app().await;
    for bad in [
        json!("text"),
        json!({ "label": "L" }),
        json!(["a"]),
        json!([1]),
    ] {
        let (status, body) = app
            .post(GADGETS, json!({ "name": "A", "links": bad }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["links"].is_string(), "{bad}: {body}");
    }
}

#[tokio::test]
async fn no_items_is_an_empty_list_where_the_column_wants_one() {
    let app = app().await;
    let (status, row) = app
        .post(GADGETS, json!({ "name": "A", "links": [{ "label": "L" }] }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["steps"], json!([]));
}

#[tokio::test]
async fn the_interface_is_told_the_item_fields() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let field = &meta["resources"][0]["fields"][1];
    assert_eq!(field["kind"], "repeater");
    let items = field["items"].as_array().unwrap();
    assert_eq!(items.len(), 7);
    assert_eq!(field["item_title"], "label");
    assert_eq!(items[0]["key"], "label");
    assert_eq!(items[0]["required"], true);
    assert_eq!(items[2]["options"][1]["value"], "file");
}

#[tokio::test]
async fn the_csv_reads_item_by_item() {
    let app = app().await;
    app.post(
        GADGETS,
        json!({ "name": "A", "links": [{ "label": "Docs", "url": "/d" }, { "label": "Blog" }] }),
    )
    .await;
    let (_, csv) = page(&app, &format!("{GADGETS}/export")).await;
    assert!(csv.contains("label: Docs, url: /d; label: Blog"), "{csv}");
}

#[tokio::test]
async fn refuses_items_that_cannot_work() {
    let ctx = context().await;
    for (fields, why) in [
        (vec![Field::text("name").min(1)], "only a number"),
        (vec![Field::repeater("links", [])], "needs fields"),
        (
            vec![Field::repeater(
                "links",
                [Field::text("a"), Field::text("a")],
            )],
            "key of its own",
        ),
        (
            vec![Field::repeater("links", [Field::text("a")]).item_title("b")],
            "item_title",
        ),
        (
            vec![Field::text("name").item_title("a")],
            "only a `repeater`",
        ),
        (
            vec![Field::repeater("links", [Field::json("a")])],
            "can't be a Json",
        ),
        (
            vec![Field::repeater("links", [Field::text("a").unique()])],
            "unique",
        ),
        (
            vec![Field::repeater(
                "links",
                [Field::text("a").min_len(5).max_len(2)],
            )],
            "minimum is above",
        ),
        (
            vec![Field::repeater("links", [Field::text("a")]).step(2)],
            "no `step`",
        ),
        (vec![Field::repeater("name", [Field::text("a")])], "JSON"),
    ] {
        let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}
