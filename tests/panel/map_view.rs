use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, GridCard, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Schema};
use serde_json::{json, Value};

use crate::{
    location::places,
    support::{context, App},
};

const PLACES: &str = "/admin/api/resources/places";

pub fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            Resource::new::<places::Entity, places::ActiveModel>("places", "Places")
                .field(Field::text("name").searchable())
                .field(
                    Field::location(("latitude", "longitude"))
                        .visible_if(|_, pid| async move { pid != "no_location" }),
                )
                .title("name")
                .map(("latitude", "longitude"))
                .default_map()
                .per_page(2),
        )
        .authorize(|_, _| async { true })
}

pub async fn tables(db: &DatabaseConnection) {
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(places::Entity);
    db.execute(&table).await.unwrap();
}

#[tokio::test]
async fn list_markers_follow_paging_and_field_permissions() {
    let ctx = context().await;
    tables(&ctx.db).await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["map"]["default"], true);
    for (name, point) in [
        ("Old", json!([15, 105])),
        ("Equator", json!([0, 0])),
        ("Unmapped", Value::Null),
    ] {
        let (code, row) = app
            .post(PLACES, json!({"name":name,"location":point}))
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    let (_, page) = app.get(PLACES).await;
    assert_eq!(page["total"], 3);
    assert_eq!(page["rows"][0]["_map"], Value::Null);
    assert_eq!(
        page["rows"][1]["_map"],
        json!({"point":[0.0,0.0],"label":"Equator"})
    );
    let (_, next) = app.get(&format!("{PLACES}?page=2")).await;
    assert_eq!(
        next["rows"][0]["_map"],
        json!({"point":[15.0,105.0],"label":"Old"})
    );
    let (code, private) = app
        .send(
            "GET",
            &format!("{PLACES}?q=Equator"),
            Some("no_location"),
            None,
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{private}");
    assert_eq!(private["total"], 1);
    assert_eq!(private["rows"][0]["_map"], Value::Null);
}

#[tokio::test]
async fn invalid_map_declarations_fail_at_mount() {
    let ctx = context().await;
    for resource in [
        crate::location::places().default_map(),
        crate::location::places().map(("latitude", "latitude")),
        crate::location::places().map(("name", "longitude")),
        crate::location::places().map("missing"),
        crate::location::places()
            .map("location")
            .default_map()
            .grid(|_| GridCard::default())
            .default_grid(),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(result.is_err());
    }
}
