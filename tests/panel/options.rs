//! Several choices in a `select`, steps on numbers, and settings for looks.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Protocol, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, page, App};

const SHOPS: &str = "/admin/api/resources/shops";
const DAYS: &[(&str, &str)] = &[("mon", "Monday"), ("tue", "Tuesday"), ("wed", "Wednesday")];

mod shops {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "shops")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub open_on: Option<Json>,
        pub seats: Option<i32>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn shops_resource(fields: Vec<Field>) -> Resource {
    let resource = Resource::new::<shops::Entity, shops::ActiveModel>("shops", "Shops");
    fields.into_iter().fold(resource, Resource::field)
}

fn fields() -> Vec<Field> {
    vec![
        Field::text("name").protocol(Protocol::Tel),
        Field::select("open_on", DAYS).multiple().filterable(),
        Field::number("seats").min(2).step(4),
    ]
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(shops::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shops_resource(fields()).exportable())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn shop(app: &App, name: &str, open_on: &[&str]) -> Value {
    let (status, row) = app
        .post(SHOPS, json!({ "name": name, "open_on": open_on }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

#[tokio::test]
async fn keeps_several_choices_in_the_order_they_are_offered() {
    let app = app().await;
    let row = shop(&app, "A", &["wed", "mon", "wed"]).await;
    assert_eq!(row["open_on"], json!(["mon", "wed"]));

    for bad in [json!(["sun"]), json!("mon"), json!([1])] {
        let (status, body) = app
            .post(SHOPS, json!({ "name": "X", "open_on": bad }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["open_on"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn a_choice_is_filtered_and_exported_by_its_label() {
    let app = app().await;
    shop(&app, "Early", &["mon", "tue"]).await;
    shop(&app, "Late", &["wed"]).await;

    let (status, list) = app.get(&format!("{SHOPS}?f.open_on=tue")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["Early"]);

    let (status, csv) = page(&app, &format!("{SHOPS}/export")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(csv.contains("Monday; Tuesday"), "{csv}");
}

#[tokio::test]
async fn a_number_keeps_to_its_steps() {
    let app = app().await;
    let (status, row) = app.post(SHOPS, json!({ "name": "A", "seats": 10 })).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let (status, body) = app.post(SHOPS, json!({ "name": "B", "seats": 8 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"]["seats"], "Seats must be in steps of 4");
}

#[tokio::test]
async fn settings_on_the_wrong_field_are_refused_at_boot() {
    let ctx = context().await;
    for (field, wrong) in [
        (Field::text("name").multiple(), "only a `select`"),
        (Field::radio("name", DAYS).multiple(), "only a `select`"),
        (Field::select("name", DAYS).multiple(), "JSON column"),
        (
            Field::select("open_on", DAYS).multiple().sortable(),
            "sortable",
        ),
        (Field::select("open_on", &[]).multiple(), "no choices"),
        (Field::text("name").toggle(), "toggle"),
        (
            Field::number("seats").protocol(Protocol::Mailto),
            "protocol",
        ),
        (Field::text("name").rows(3), "rows"),
        (Field::text("name").revealable(), "revealable"),
        (Field::text("name").relative(), "`relative`"),
        (Field::number("seats").step(0), "step"),
        (Field::text("name").step(1), "only a number or money"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(shops_resource(vec![field]))
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}
