//! Filters whose choices the app works out, and filters only some users see.

use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use stationmaster::{CustomFilter, Field, Resource, Station};

use crate::support::{context, names, page, App};

const PARCELS: &str = "/admin/api/resources/parcels";

mod parcels {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "parcels")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub depot: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Everyone gets the north depot, and `boss` the head office too.
fn depots() -> CustomFilter {
    CustomFilter::select_from(
        "at",
        "Depot",
        |choosing| {
            let mut depots = vec!["north"];
            if choosing.user_pid == "boss" {
                depots.push("head");
            }
            async move {
                depots
                    .into_iter()
                    .map(|d| (d.to_string(), format!("Depot {d}")))
                    .collect()
            }
        },
        |value| Condition::all().add(parcels::Column::Depot.eq(value)),
    )
}

fn resource(filters: Vec<CustomFilter>) -> Resource {
    let resource = Resource::new::<parcels::Entity, parcels::ActiveModel>("parcels", "Parcels")
        .field(Field::text("name"))
        .field(Field::text("depot"))
        .exportable();
    filters.into_iter().fold(resource, Resource::filter)
}

async fn app_with(filters: Vec<CustomFilter>) -> App {
    let ctx: AppContext = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(parcels::Entity);
    ctx.db.execute(&table).await.unwrap();
    let station = Station::new("Test")
        .resource(resource(filters))
        .authorize(|_, _| async { true });
    let app = App {
        router: station.mount(Router::new(), &ctx).unwrap(),
    };
    for (name, depot) in [("A", "north"), ("B", "head")] {
        app.boss_creates(PARCELS, json!({ "name": name, "depot": depot }))
            .await;
    }
    app
}

async fn get(app: &App, user: &str, url: &str) -> (StatusCode, Value) {
    app.as_user(user, "GET", url, None).await
}

#[tokio::test]
async fn the_choices_are_those_of_the_user_asking() {
    let app = app_with(vec![depots()]).await;
    for (user, count) in [("ann", 1), ("boss", 2)] {
        let (_, meta) = get(&app, user, "/admin/api/meta").await;
        let choices = &meta["resources"][0]["filters"][0]["choices"];
        assert_eq!(choices.as_array().unwrap().len(), count, "{user}: {meta}");
        assert_eq!(choices[0]["label"], "Depot north");
    }
}

#[tokio::test]
async fn a_value_offered_to_someone_else_is_refused() {
    let app = app_with(vec![depots()]).await;
    let (status, list) = get(&app, "boss", &format!("{PARCELS}?f.at=head")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["B"]);

    for url in [
        format!("{PARCELS}?f.at=head"),
        format!("{PARCELS}?f.at=moon"),
    ] {
        let (status, body) = get(&app, "ann", &url).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}: {body}");
        assert!(body["errors"]["at"].is_string(), "{body}");
    }
    let (status, list) = get(&app, "ann", &format!("{PARCELS}?f.at=north")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["A"]);
}

#[tokio::test]
async fn the_csv_takes_the_same_filter() {
    let app = app_with(vec![depots()]).await;
    let (_, text) = page(&app, &format!("{PARCELS}/export?f.at=north")).await;
    assert_eq!(text.lines().count(), 2, "{text}");
}

#[tokio::test]
async fn a_filter_hidden_from_a_user_does_not_exist_for_them() {
    let hidden = CustomFilter::text("starts", "Starts with", |text| {
        Condition::all().add(parcels::Column::Name.starts_with(text))
    })
    .visible_if(|_, pid| async move { pid == "boss" });
    let app = app_with(vec![hidden]).await;

    let (_, meta) = get(&app, "boss", "/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["filters"][0]["key"], "starts");
    let (status, list) = get(&app, "boss", &format!("{PARCELS}?f.starts=A")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["A"]);

    let (_, meta) = get(&app, "ann", "/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["filters"], json!([]));
    for url in [
        format!("{PARCELS}?f.starts=A"),
        format!("{PARCELS}/export?f.starts=A"),
    ] {
        let (status, body) = get(&app, "ann", &url).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}: {body}");
        assert!(body["errors"]["starts"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn refuses_a_default_for_choices_not_known_at_boot() {
    let ctx = context().await;
    let station = Station::new("Test").resource(resource(vec![depots().default("north")]));
    let error = station.mount(Router::new(), &ctx).unwrap_err().to_string();
    assert!(error.contains("select_from"), "{error}");
}
