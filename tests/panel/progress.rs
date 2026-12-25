//! A number shown as a bar that fills up.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Tone};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, App};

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
        pub done: Option<i64>,
        pub raised: Option<i64>,
        pub late: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn active_admin(fields: Vec<Field>) -> ActiveAdmin {
    let resource = Resource::new::<gadgets::Entity, gadgets::ActiveModel>("gadgets", "Gadgets");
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
        Field::progress("done").suffix("%").bar_color(Tone::Success),
        Field::number("raised")
            .steps(&[(5000, "Start"), (50_000, "Goal"), (20_000, "Seed")])
            .step(5000),
        Field::number("late").step(2).full_at(10),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn the_interface_is_told_how_to_draw_the_bar() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[1]["kind"], "number");
    assert_eq!(
        fields[1]["bar"],
        json!({ "full": 100.0, "suffix": "%", "tone": "success" })
    );
    // Steps come in order, and the bar is full at the last.
    assert_eq!(fields[2]["bar"]["full"], 50_000.0);
    assert_eq!(
        fields[2]["bar"]["steps"],
        json!([
            { "at": 5000.0, "label": "Start" },
            { "at": 20_000.0, "label": "Seed" },
            { "at": 50_000.0, "label": "Goal" },
        ])
    );
    assert_eq!(fields[0]["bar"], serde_json::Value::Null);
    // The field's own step, whichever came first.
    assert_eq!(fields[2]["bar"]["step"], 5000.0);
    assert_eq!(fields[3]["bar"]["step"], 2.0);
    assert_eq!(fields[1]["bar"]["step"], serde_json::Value::Null);
}

#[tokio::test]
async fn a_value_beyond_either_end_is_refused() {
    let app = app().await;
    for (key, value) in [("done", 101), ("done", -1), ("raised", 50_001)] {
        let (status, body) = app.post(GADGETS, json!({ "name": "A", key: value })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{key}: {body}");
        assert!(body["errors"][key].is_string(), "{body}");
    }
    let (status, row) = app
        .post(
            GADGETS,
            json!({ "name": "A", "done": 100, "raised": 20_000 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["done"], 100);
}

#[tokio::test]
async fn refuses_a_bar_that_cannot_work() {
    let ctx = context().await;
    for (fields, why) in [
        (vec![Field::text("name").full_at(10)], "only a `number`"),
        (vec![Field::text("name").suffix("%")], "only a `number`"),
        (vec![Field::number("done").full_at(0)], "above 0"),
        (vec![Field::number("done").full_at(-5)], "above 0"),
        (vec![Field::progress("done").suffix("")], "empty"),
        (
            vec![Field::progress("done").steps(&[(150, "Over")])],
            "no further",
        ),
        (
            vec![Field::progress("done").steps(&[(0, "Zero")])],
            "above 0",
        ),
        (vec![Field::progress("done").steps(&[(5, " ")])], "label"),
        (
            vec![Field::progress("done").steps(&[(5, "A"), (5, "B")])],
            "same number",
        ),
    ] {
        let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}
