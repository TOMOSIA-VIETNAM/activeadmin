//! Narrowing a list by year, month and day.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, App};

mod events {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "events")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub day: Option<Date>,
        pub at: Option<DateTimeUtc>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const EVENTS: &str = "/admin/api/resources/events";

fn events(hierarchy: &str) -> Resource {
    Resource::new::<events::Entity, events::ActiveModel>("events", "Events")
        .field(Field::text("name").searchable())
        .field(Field::date("day"))
        .field(Field::datetime("at").editable())
        .date_hierarchy(hierarchy)
}

async fn app_with(resource: Resource) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(events::Entity);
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

async fn seeded(hierarchy: &str) -> App {
    let app = app_with(events(hierarchy)).await;
    for (name, day) in [
        ("a", "2025-12-31"),
        ("b", "2026-03-15"),
        ("c", "2026-03-15"),
        ("d", "2026-03-31"),
        ("e", "2026-04-01"),
        ("f", "2024-02-29"),
    ] {
        let (code, row) = app
            .post(
                EVENTS,
                json!({ "name": name, "day": day, "at": format!("{day}T23:30:00Z") }),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    // One with no date at all.
    app.post(EVENTS, json!({ "name": "g" })).await;
    app
}

async fn names(app: &App, query: &str) -> Vec<String> {
    let (code, page) = app.get(&format!("{EVENTS}?sort=name&{query}")).await;
    assert_eq!(code, StatusCode::OK, "{page}");
    page["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect::<Vec<_>>()
        .tap_sorted()
}

trait Sorted {
    fn tap_sorted(self) -> Self;
}

impl Sorted for Vec<String> {
    fn tap_sorted(mut self) -> Self {
        self.sort();
        self
    }
}

async fn bar(app: &App, query: &str) -> Value {
    let (code, body) = app.get(&format!("{EVENTS}/date_hierarchy?{query}")).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    body
}

fn values(bar: &Value) -> Vec<(String, u64)> {
    bar["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["value"].as_str().unwrap().to_string(),
                i["count"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn the_list_is_narrowed_to_a_year_a_month_or_a_day() {
    let app = seeded("day").await;
    assert_eq!(names(&app, "date=2026").await, ["b", "c", "d", "e"]);
    assert_eq!(names(&app, "date=2026-03").await, ["b", "c", "d"]);
    assert_eq!(names(&app, "date=2026-03-15").await, ["b", "c"]);
    assert_eq!(names(&app, "date=2024-02").await, ["f"]);
    assert_eq!(names(&app, "date=2023").await, Vec::<String>::new());
    // Nothing picked: all of them, the undated too.
    assert_eq!(names(&app, "").await.len(), 7);
    // It goes with the other filters.
    assert_eq!(names(&app, "date=2026-03&q=c").await, ["c"]);
}

#[tokio::test]
async fn a_datetime_is_cut_at_midnight_utc() {
    let app = seeded("at").await;
    // 23:30 on the 31st is still the 31st.
    assert_eq!(names(&app, "date=2026-03-31").await, ["d"]);
    assert_eq!(names(&app, "date=2025").await, ["a"]);
    assert_eq!(names(&app, "date=2026-04").await, ["e"]);
}

#[tokio::test]
async fn what_isnt_a_date_is_refused() {
    let app = seeded("day").await;
    for bad in [
        "2026-13",
        "2026-02-30",
        "26",
        "2026-3",
        "nope",
        "2026-03-15-01",
    ] {
        let (code, error) = app.get(&format!("{EVENTS}?date={bad}")).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {error}");
        assert!(error["errors"]["date"].is_string(), "{error}");
        let (code, _) = app
            .get(&format!("{EVENTS}/date_hierarchy?date={bad}"))
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
}

#[tokio::test]
async fn the_bar_offers_only_what_has_records_and_how_many() {
    let app = seeded("day").await;
    let years = bar(&app, "").await;
    assert_eq!(years["level"], "year");
    assert_eq!(
        values(&years),
        [
            ("2024".to_string(), 1),
            ("2025".to_string(), 1),
            ("2026".to_string(), 4)
        ]
    );
    let months = bar(&app, "date=2026").await;
    assert_eq!(months["level"], "month");
    assert_eq!(
        values(&months),
        [("2026-03".to_string(), 3), ("2026-04".to_string(), 1)]
    );
    let days = bar(&app, "date=2026-03").await;
    assert_eq!(days["level"], "day");
    assert_eq!(
        values(&days),
        [("2026-03-15".to_string(), 2), ("2026-03-31".to_string(), 1)]
    );
    let one = bar(&app, "date=2026-03-15").await;
    assert_eq!(one["level"], "none");
    assert!(one["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn the_bar_follows_the_other_filters() {
    let app = seeded("day").await;
    let years = bar(&app, "q=c").await;
    assert_eq!(values(&years), [("2026".to_string(), 1)]);
    let months = bar(&app, "date=2026&q=e").await;
    assert_eq!(values(&months), [("2026-04".to_string(), 1)]);
    // A bad filter is as refused here as in the list.
    let (code, _) = app
        .get(&format!("{EVENTS}/date_hierarchy?scope=nope"))
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_resource_without_one_has_none() {
    let app = app_with(events("day")).await;
    let (code, _) = app
        .get("/admin/api/resources/categories/date_hierarchy")
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    // Not a filter it has: refused, rather than showing every record as if
    // they were the ones of 2026.
    let (code, _) = app.get("/admin/api/resources/categories?date=2026").await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, meta) = app.get("/admin/api/meta").await;
    let flag = |name: &str| {
        meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap()["date_hierarchy"]
            .clone()
    };
    assert_eq!(flag("events"), "day");
    assert!(flag("categories").is_null());
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(events::Entity);
    ctx.db.execute(&table).await.unwrap();
    for (key, said) in [
        ("nope", "no field `nope`"),
        ("name", "needs a `date` or `datetime`"),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(events(key))
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
