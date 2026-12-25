//! Times of day.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, App};

const SHOPS: &str = "/admin/api/resources/shops";

mod shops {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "shops")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub opens_at: Option<Time>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn shops_resource(opens_at: Field) -> Resource {
    Resource::new::<shops::Entity, shops::ActiveModel>("shops", "Shops")
        .field(Field::text("name"))
        .field(opens_at)
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(shops::Entity);
    ctx.db.execute(&table).await.unwrap();
    let opens_at = Field::time("opens_at").filterable().sortable();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shops_resource(opens_at))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn shop(app: &App, name: &str, opens_at: Value) -> Value {
    let (status, row) = app
        .post(SHOPS, json!({ "name": name, "opens_at": opens_at }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

#[tokio::test]
async fn a_time_is_saved_with_its_seconds() {
    let app = app().await;
    let row = shop(&app, "Early", json!("08:30")).await;
    assert_eq!(row["opens_at"], "08:30:00");

    // A form sends back what's stored.
    let url = format!("{SHOPS}/{}", row["id"]);
    let (status, row) = app.put(&url, row.clone()).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["opens_at"], "08:30:00");

    let (status, row) = app.patch(&url, json!({ "opens_at": "" })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["opens_at"], Value::Null);
}

#[tokio::test]
async fn refuses_what_is_not_a_time() {
    let app = app().await;
    for bad in [json!("25:00"), json!("noon"), json!(830)] {
        let (status, body) = app
            .post(SHOPS, json!({ "name": "X", "opens_at": bad }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["opens_at"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn times_are_sorted_and_narrowed_to_a_range() {
    let app = app().await;
    shop(&app, "Noon", json!("12:00")).await;
    shop(&app, "Early", json!("08:30")).await;
    shop(&app, "Late", json!("18:00:30")).await;
    for (query, expected) in [
        ("sort=opens_at", vec!["Early", "Noon", "Late"]),
        ("sort=opens_at&f.opens_at.from=12:00", vec!["Noon", "Late"]),
        // The whole of the last minute counts.
        (
            "sort=opens_at&f.opens_at.to=18:00",
            vec!["Early", "Noon", "Late"],
        ),
        (
            "sort=opens_at&f.opens_at.to=18:00:00",
            vec!["Early", "Noon"],
        ),
    ] {
        let (status, list) = app.get(&format!("{SHOPS}?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}: {list}");
        assert_eq!(names(&list), expected, "{query}");
    }
    let (status, _) = app.get(&format!("{SHOPS}?f.opens_at.from=noon")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_time_on_another_kind_of_column_is_refused_at_boot() {
    let ctx = context().await;
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shops_resource(Field::time("opens_at")).field(Field::time("id")))
        .mount(Router::new(), &ctx)
        .expect_err("mounted");
    assert!(error.to_string().contains("`time` column"), "{error}");
}
