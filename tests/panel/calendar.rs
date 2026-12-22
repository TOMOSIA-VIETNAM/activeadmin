use activeadmin::{Action, Csp, Field, Resource, Rows, Station, Tone};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, App};

mod events {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "calendar_events")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub starts_at: Option<DateTimeWithTimeZone>,
        pub ends_at: Option<DateTimeWithTimeZone>,
        pub day: Option<Date>,
        pub until: Option<Date>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const EVENTS: &str = "/admin/api/resources/events";
const URL: &str = "/admin/api/resources/events/calendar";
const RANGE: &str = "start=2026-06-01&end=2026-07-01";

fn resource() -> Resource {
    Resource::new::<events::Entity, events::ActiveModel>("events", "Events")
        .field(
            Field::text("name")
                .searchable()
                .filterable()
                .visible_when(|row| row["name"] != "Hidden title"),
        )
        .field(Field::datetime("starts_at").editable())
        .field(
            Field::datetime("ends_at")
                .editable()
                .visible_if(|_, pid| async move { pid != "no-calendar" })
                .visible_when(|row| row["name"] != "Hidden date"),
        )
        .field(Field::date("day"))
        .field(Field::date("until"))
        .title("name")
        .row_tone(|row| (row["name"] == "Conference").then_some(Tone::Info))
        .scope("conference", "Conference", || {
            Condition::all().add(events::Column::Name.eq("Conference"))
        })
        .per_page(1)
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(events::Column::Name.ne("Private"))
                    .into()
            }
        })
        .authorize(|_, pid, action| async move { pid != "denied" || action != Action::Read })
}

async fn fixture(resource: Resource) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(events::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = Station::new("Events")
        .authorize(|_, _| async { true })
        .locales(&["en", "vi"])
        .csp(Csp::strict())
        .resource(resource)
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn add(app: &App, data: Value) -> String {
    let (status, row) = app.post(EVENTS, data).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row["id"].to_string()
}

#[tokio::test]
async fn calendar_shares_index_access_and_filters_and_uses_the_visible_range() {
    let app = fixture(resource().calendar("starts_at", Some("ends_at"))).await;
    let first = add(&app, json!({
        "name":"Conference", "starts_at":"2026-05-30T12:00:00+07:00", "ends_at":"2026-06-01T00:00:01Z"
    })).await;
    let fallback = add(
        &app,
        json!({"name":"Hidden title", "starts_at":"2026-06-09T12:00:00Z"}),
    )
    .await;
    for (name, start, end) in [
        ("Hidden date", "2026-06-01T00:00:00Z", None),
        ("Private", "2026-06-01T00:00:00Z", None),
        (
            "Ends at boundary",
            "2026-05-31T14:00:00Z",
            Some("2026-06-01T00:00:00Z"),
        ),
        ("Starts at boundary", "2026-07-01T07:00:00+07:00", None),
    ] {
        add(&app, json!({"name":name, "starts_at":start, "ends_at":end})).await;
    }
    add(&app, json!({"name":"No date"})).await;

    let query = format!("{URL}?{RANGE}&per_page=1&page=2");
    let (status, body) = app.send("GET", &query, Some("staff"), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({"events": [
        {"id":first, "title":"Conference", "start":"2026-05-30T05:00:00+00:00",
            "end":"2026-06-01T00:00:01+00:00", "all_day":false, "tone":"info"},
        {"id":fallback, "title":format!("#{fallback}"), "start":"2026-06-09T12:00:00+00:00",
            "end":null, "all_day":false, "tone":null}
    ], "more":false})
    );
    for filter in ["q=Conference", "f.name=Conference", "scope=conference"] {
        let (status, body) = app.get(&format!("{URL}?{RANGE}&{filter}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["events"].as_array().unwrap().len(), 1, "{body}");
        assert_eq!(body["events"][0]["title"], "Conference");
    }
    for (pid, expected) in [
        ("no-calendar", StatusCode::NOT_FOUND),
        ("denied", StatusCode::FORBIDDEN),
    ] {
        let (_, meta) = app
            .send("GET", "/admin/api/meta", Some(pid), None, None)
            .await;
        assert!(meta["resources"][0].get("calendar").is_none());
        let (status, _) = app.send("GET", &query, Some(pid), None, None).await;
        assert_eq!(status, expected);
    }
    assert_eq!(
        app.send("GET", &query, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/admin/api/meta").await.1["resources"][0]["calendar"],
        true
    );
}

#[tokio::test]
async fn calendar_displays_all_day_spans_and_rejects_invalid_ranges() {
    let app = fixture(resource().calendar("day", Some("until"))).await;
    let span = add(
        &app,
        json!({"name":"Span","day":"2026-05-30","until":"2026-06-03"}),
    )
    .await;
    let single = add(
        &app,
        json!({"name":"Single","day":"2026-06-12","until":"2026-06-10"}),
    )
    .await;
    let (status, body) = app.get(&format!("{URL}?{RANGE}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["events"],
        json!([
            {"id":span, "title":"Span","start":"2026-05-30","end":"2026-06-03","all_day":true,"tone":null},
            {"id":single, "title":"Single","start":"2026-06-12","end":null,"all_day":true,"tone":null}
        ])
    );
    for query in [
        "start=2026-02-29&end=2026-03-02",
        "start=2026-07-01&end=2026-06-01",
        "start=2026-01-01&end=2026-06-01",
        "start=2026-06-1&end=2026-06-02",
        "start=2026-06-01",
    ] {
        let (status, body) = app
            .send(
                "GET",
                &format!("{URL}?{query}"),
                Some("admin"),
                None,
                Some("vi"),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["start"]
            .as_str()
            .unwrap()
            .contains("62 ngày"));
    }
}

#[tokio::test]
async fn invalid_calendar_declarations_fail_at_mount() {
    let ctx = context().await;
    for declaration in [
        resource().calendar("missing", None),
        resource().calendar("name", None),
        resource().calendar("day", Some("starts_at")),
        resource().calendar("day", Some("day")),
        Resource::new::<events::Entity, events::ActiveModel>("events", "Events")
            .field(Field::date("day").hide_on_index())
            .calendar("day", None),
    ] {
        let error = Station::new("Events")
            .locale("vi")
            .resource(declaration)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains("Trường lịch"), "{error}");
    }
    let error = Station::new("Events")
        .resource(
            Resource::singleton::<events::Entity, events::ActiveModel>("events", "Events")
                .field(Field::date("day"))
                .calendar("day", None),
        )
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Calendar requires a database-backed resource list"),
        "{error}"
    );
}
