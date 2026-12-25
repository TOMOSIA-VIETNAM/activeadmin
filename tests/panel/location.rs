use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, App};

pub mod places {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "places")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub latitude: Option<f64>,
        pub longitude: Option<f64>,
        pub coordinates: Option<String>,
    }

    #[derive(Clone, Copy, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub fn places() -> Resource {
    Resource::new::<places::Entity, places::ActiveModel>("places", "Places")
        .field(Field::text("name"))
        .field(Field::location(("latitude", "longitude")))
        .field(
            Field::location("coordinates")
                .static_map("https://maps.example.test/map?lat={lat}&lng={lng}"),
        )
        .exportable()
}

const BASE: &str = "/admin/api/resources/places";

#[tokio::test]
async fn location_saves_pairs_atomically_and_reads_text_in_csv_and_history() {
    let ctx = support::context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(places::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(places())
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (code, row) = app
        .post(
            BASE,
            json!({
                "name":"One", "location":[0, -122.5], "coordinates":" 10.5, 106.25 "
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    let id = row["id"].as_i64().unwrap();
    let url = format!("{BASE}/{id}");
    assert_eq!(row["location"], "0, -122.5");
    assert_eq!(row["coordinates"], "10.5, 106.25");
    assert!(row.get("latitude").is_none() && row.get("longitude").is_none());
    let stored = places::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (stored.latitude, stored.longitude),
        (Some(0.0), Some(-122.5))
    );
    assert_eq!(stored.coordinates.as_deref(), Some("10.5, 106.25"));

    for (locale, point, words) in [
        ("en", json!([0, 181]), "longitude"),
        ("vi", json!("91, 0"), "vĩ độ"),
        ("en", json!([1]), "latitude"),
    ] {
        let (code, error) = app
            .send(
                "PATCH",
                &url,
                Some("admin"),
                Some(json!({
                    "location":point, "coordinates":"20, 30"
                })),
                Some(locale),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"]["location"]
            .as_str()
            .unwrap()
            .contains(words));
    }
    let (_, row) = app.get(&url).await;
    assert_eq!(row["location"], "0, -122.5");
    assert_eq!(row["coordinates"], "10.5, 106.25");

    let (code, unchanged) = app.put(&url, json!({"name":"Renamed"})).await;
    assert_eq!(code, StatusCode::OK, "{unchanged}");
    assert_eq!(unchanged["location"], "0, -122.5");
    assert_eq!(unchanged["coordinates"], "10.5, 106.25");

    let (code, saved) = app.patch(&url, json!({"location":"90, -180"})).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    let (_, list) = app.get(BASE).await;
    assert_eq!(list["rows"][0]["location"], "90, -180");
    let (_, csv) = support::page(&app, &format!("{BASE}/export")).await;
    assert!(
        csv.contains("\"90, -180\"") && csv.contains("\"10.5, 106.25\""),
        "{csv}"
    );
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(
        history[0]["changes"]["location"],
        json!(["0, -122.5", "90, -180"])
    );

    let (code, cleared) = app
        .patch(&url, json!({"location":null,"coordinates":""}))
        .await;
    assert_eq!(code, StatusCode::OK, "{cleared}");
    assert!(cleared["location"].is_null() && cleared["coordinates"].is_null());
    let stored = places::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (stored.latitude, stored.longitude, stored.coordinates),
        (None, None, None)
    );
}

#[tokio::test]
async fn invalid_location_declarations_fail_at_mount() {
    let ctx = support::context().await;
    for field in [
        Field::location("missing"),
        Field::location("latitude"),
        Field::location(("latitude", "latitude")),
        Field::location(("latitude", "coordinates")),
        Field::location("coordinates").static_map("http://maps.example.test/?{lat},{lng}"),
        Field::location("coordinates").default("91, 10"),
    ] {
        let resource =
            Resource::new::<places::Entity, places::ActiveModel>("places", "Places").field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}
