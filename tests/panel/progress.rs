//! A number shown as a bar that fills up.

use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;
use stationmaster::{Field, Resource, Station};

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
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn station(fields: Vec<Field>) -> Station {
    let resource = Resource::new::<gadgets::Entity, gadgets::ActiveModel>("gadgets", "Gadgets");
    Station::new("Test")
        .resource(fields.into_iter().fold(resource, Resource::field))
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(gadgets::Entity);
    ctx.db.execute(&table).await.unwrap();
    let fields = vec![
        Field::text("name"),
        Field::progress("done"),
        Field::number("raised").full_at(50_000),
    ];
    App {
        router: station(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn the_interface_is_told_where_the_bar_is_full() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[1]["kind"], "number");
    assert_eq!(fields[1]["full"], 100.0);
    assert_eq!(fields[2]["full"], 50_000.0);
    assert_eq!(fields[0]["full"], serde_json::Value::Null);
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
    for fields in [
        vec![Field::text("name").full_at(10)],
        vec![Field::number("done").full_at(0)],
        vec![Field::number("done").full_at(-5)],
    ] {
        let error = station(fields).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains("full_at"), "{error}");
    }
}
