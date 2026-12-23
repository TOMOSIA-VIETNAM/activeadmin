//! What a user may not see or change, reached another way.

use std::time::Instant;

use activeadmin::{Field, Resource, Sqids, Station};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::repeater_fields::albums;
use crate::support::{category, context, item, products_resource, App, PRODUCTS};

const ALBUMS: &str = "/admin/api/resources/albums";

async fn albums_app(shots: Field) -> App {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(shots);
    let router = Station::new("Test")
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    ctx.db
        .execute_unprepared(
            "INSERT INTO albums (name, shots) VALUES ('A', '[{\"by\":\"boss\",\"note\":\"a\"}]')",
        )
        .await
        .unwrap();
    App { router }
}

#[tokio::test]
async fn a_readonly_part_of_an_item_stays_as_it_is() {
    let app = albums_app(Field::repeater(
        "shots",
        [Field::text("by").readonly(), Field::text("note")],
    ))
    .await;
    let url = format!("{ALBUMS}/1");
    let sent = json!({ "shots": [{ "by": "me", "note": "b" }] });
    let (status, said) = app.patch(&url, sent).await;
    let now = app.get(&url).await.1;
    assert_eq!(now["shots"][0]["by"], "boss", "{status} {said}");
}

#[tokio::test]
async fn a_long_list_is_saved_in_reasonable_time() {
    let app = albums_app(Field::repeater(
        "shots",
        [Field::text("by"), Field::text("note")],
    ))
    .await;
    let url = format!("{ALBUMS}/1");
    let mut took = Vec::new();
    for count in [500usize, 1000, 2000, 4000] {
        let items: Vec<Value> = (0..count)
            .map(|_| json!({ "by": "x", "note": "y" }))
            .collect();
        let (status, _) = app.patch(&url, json!({ "shots": items })).await;
        assert_eq!(status, StatusCode::OK);
        let start = Instant::now();
        app.patch(&url, json!({ "shots": items })).await;
        took.push((count, start.elapsed().as_millis()));
    }
    println!("TIMES {took:?}");
    assert!(took[3].1 < took[2].1.max(20) * 3, "{took:?}");
}

#[tokio::test]
async fn a_hidden_column_is_not_told_as_a_label() {
    let ctx = context().await;
    let categories = Resource::new::<
        crate::support::categories::Entity,
        crate::support::categories::ActiveModel,
    >("categories", "Categories")
    .field(Field::text("name").visible_if(|_, pid| async move { pid == "admin" }));
    let router = Station::new("Test")
        .resource(products_resource())
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let id = category(&app, "Secret").await;
    let mut body = item("Lamp", "draft");
    body["category_id"] = id.into();
    let (status, _) = app.post(PRODUCTS, body).await;
    assert_eq!(status, StatusCode::CREATED);
    let list = app.staff("GET", PRODUCTS, None).await.1.to_string();
    let options = app
        .staff(
            "GET",
            &format!("{PRODUCTS}/options/category_id?q=Sec"),
            None,
        )
        .await
        .1
        .to_string();
    assert!(
        !list.contains("Secret") && !options.contains("Secret"),
        "list {list}\noptions {options}"
    );
}

#[tokio::test]
async fn a_singletons_id_is_concealed_too() {
    let ctx = context().await;
    let one = Resource::singleton::<
        crate::support::categories::Entity,
        crate::support::categories::ActiveModel,
    >("categories", "Settings")
    .field(Field::text("name"));
    let router = Station::new("Test")
        .resource(one)
        .obfuscate_ids(Sqids::default())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (status, _) = app
        .post("/admin/api/resources/categories", json!({ "name": "Only" }))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, found) = app.get("/admin/api/resources/categories/single").await;
    assert!(found["id"].is_string(), "{found}");
}
