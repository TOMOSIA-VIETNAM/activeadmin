//! Timestamps that can be typed.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, App};

const EVENTS: &str = "/admin/api/resources/events";

mod events {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "events")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub starts_at: DateTimeWithTimeZone,
        pub ends_at: Option<DateTime>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn events_resource(starts_at: Field) -> Resource {
    Resource::new::<events::Entity, events::ActiveModel>("events", "Events")
        .field(Field::text("name"))
        .field(starts_at)
        .field(Field::datetime("ends_at").editable())
}

async fn app(starts_at: Field) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(events::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(events_resource(starts_at))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

fn starts_at() -> Field {
    Field::datetime("starts_at")
        .editable()
        .filterable()
        .sortable()
}

async fn event(app: &App, name: &str, starts_at: &str) -> Value {
    let (status, row) = app
        .post(EVENTS, json!({ "name": name, "starts_at": starts_at }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

#[tokio::test]
async fn a_time_typed_in_any_zone_is_kept_in_utc() {
    let app = app(starts_at()).await;
    let row = event(&app, "A", "2026-02-01T00:00:00+07:00").await;
    assert_eq!(row["starts_at"], "2026-01-31T17:00:00Z");

    let url = format!("{EVENTS}/{}", row["id"]);
    let (status, row) = app
        .patch(&url, json!({ "ends_at": "2026-02-01T09:30:00+07:00" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["ends_at"], "2026-02-01T02:30:00");

    // A form sends back what's stored.
    let (status, again) = app.put(&url, row.clone()).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(again["starts_at"], row["starts_at"]);
    assert_eq!(again["ends_at"], row["ends_at"]);
}

#[tokio::test]
async fn refuses_what_is_not_a_time_and_needs_one_for_a_required_column() {
    let app = app(starts_at()).await;
    for bad in [
        json!("noon"),
        json!("2026-02-30T10:00:00Z"),
        json!(""),
        json!(5),
    ] {
        let (status, body) = app
            .post(EVENTS, json!({ "name": "X", "starts_at": bad }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["starts_at"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn typed_times_are_sorted_and_filtered() {
    let app = app(starts_at()).await;
    event(&app, "Late", "2026-03-01T10:00:00Z").await;
    event(&app, "Early", "2026-01-01T10:00:00Z").await;
    let (status, list) = app
        .get(&format!(
            "{EVENTS}?sort=starts_at&f.starts_at.to=2026-02-01"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["Early"]);
}

#[tokio::test]
async fn resending_a_locked_time_is_no_change() {
    let app = app(starts_at().readonly_on_edit()).await;
    let row = event(&app, "A", "2026-01-31T17:00:00Z").await;
    let url = format!("{EVENTS}/{}", row["id"]);
    let (status, body) = app
        .patch(&url, json!({ "starts_at": "2026-02-01T00:00:00+07:00" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) = app
        .patch(&url, json!({ "starts_at": "2027-01-01T00:00:00Z" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn editable_that_cannot_work_is_refused_at_boot() {
    let ctx = context().await;
    for (field, wrong) in [
        (Field::datetime("name").editable(), "timestamp"),
        (Field::text("starts_at").editable(), "only a `datetime`"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(events_resource(field))
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}

#[tokio::test]
async fn a_relative_time_is_told_to_the_interface_and_still_stored_in_full() {
    let app = app(starts_at().relative()).await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[1]["relative"], true);
    assert_eq!(fields[2]["relative"], Value::Null);
    let row = event(&app, "A", "2026-02-01T00:00:00+07:00").await;
    assert_eq!(row["starts_at"], "2026-01-31T17:00:00Z");
}
