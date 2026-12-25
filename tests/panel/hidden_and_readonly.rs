//! What a user may not see or change, reached another way.

use activeadmin::Mount;
use std::time::Instant;

use activeadmin::{ActiveAdmin, Field, Resource, Sqids};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::repeater_fields::albums;
use crate::support::{
    categories, category, context, item, product_tags, products, products_resource, tags_field,
    App, CATEGORIES, PRODUCTS,
};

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
    let router = ActiveAdmin::new("Test")
        .open_by_default()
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
    let items: Vec<Value> = (0..1500)
        .map(|_| json!({ "by": "x", "note": "y" }))
        .collect();
    let (status, _) = app.patch(&url, json!({ "shots": items })).await;
    assert_eq!(status, StatusCode::OK);
    // Looking at every stored item for each one sent took several seconds.
    let start = Instant::now();
    let (status, _) = app.patch(&url, json!({ "shots": items })).await;
    assert_eq!(status, StatusCode::OK);
    let took = start.elapsed();
    assert!(took.as_millis() < 2000, "{took:?}");
}

#[tokio::test]
async fn a_hidden_column_is_not_told_as_a_label() {
    let ctx = context().await;
    let categories = Resource::new::<
        crate::support::categories::Entity,
        crate::support::categories::ActiveModel,
    >("categories", "Categories")
    .field(Field::text("name").visible_if(|_, pid| async move { pid == "admin" }));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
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

/// Products pointing at categories in every way, and a category only `admin`
/// may see the name of.
async fn secret_shelf() -> (App, i64, String) {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity))
        .await
        .unwrap();
    let categories =
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
            .field(Field::text("name").visible_if(|_, pid| async move { pid == "admin" }))
            .title("name");
    let products = products_resource()
        .field(tags_field(("product_id", "category_id")))
        .field(Field::record_link("shelf", "categories", |row| {
            row["category_id"].clone()
        }))
        .exportable();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let id = category(&app, "Secret").await;
    let mut body = item("Lamp", "draft");
    body["category_id"] = id.into();
    body["tags"] = json!([id]);
    let (status, row) = app.post(PRODUCTS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{PRODUCTS}/{}", row["id"]);
    (app, id, url)
}

#[tokio::test]
async fn records_of_a_hidden_name_go_by_their_ids() {
    let (app, id, url) = secret_shelf().await;
    for (pid, name) in [("admin", "Secret".to_string()), ("staff", format!("#{id}"))] {
        let named = json!({ "category_id": name, "tags": [name], "shelf": name });
        let (status, list) = app.as_user(pid, "GET", PRODUCTS, None).await;
        assert_eq!(status, StatusCode::OK, "{list}");
        assert_eq!(list["rows"][0]["_labels"], named, "{pid}");
        let (status, shown) = app.as_user(pid, "GET", &url, None).await;
        assert_eq!(status, StatusCode::OK, "{shown}");
        assert_eq!(shown["_labels"], named, "{pid}");
        let (status, _, file) = app
            .raw("GET", &format!("{PRODUCTS}/export"), pid, Vec::new())
            .await;
        assert_eq!(status, StatusCode::OK);
        let file = String::from_utf8(file).unwrap();
        assert!(file.contains(&name), "{pid}: {file}");
        assert_eq!(file.contains("Secret"), pid == "admin", "{pid}: {file}");
    }
}

#[tokio::test]
async fn a_hidden_name_cant_be_searched_for_among_the_choices() {
    let (app, id, _) = secret_shelf().await;
    for field in ["category_id", "tags"] {
        let url = format!("{PRODUCTS}/options/{field}");
        let named = json!([{ "id": id, "label": "Secret" }]);
        let numbered = json!([{ "id": id, "label": format!("#{id}") }]);
        for (pid, query, expected) in [
            ("admin", String::new(), &named),
            ("admin", "?q=Sec".to_string(), &named),
            ("staff", String::new(), &numbered),
            ("staff", "?q=Sec".to_string(), &json!([])),
            ("staff", format!("?q=%23{id}"), &numbered),
            ("staff", format!("?ids={id}"), &numbered),
        ] {
            let (status, choices) = app
                .as_user(pid, "GET", &format!("{url}{query}"), None)
                .await;
            assert_eq!(status, StatusCode::OK, "{choices}");
            assert_eq!(&choices, expected, "{pid} {field}{query}");
        }
    }
}

#[tokio::test]
async fn an_item_doesnt_tell_a_hidden_name_either() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(Field::repeater(
            "shots",
            [Field::belongs_to("owner_id", "categories", "name")],
        ));
    let categories =
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
            .field(Field::text("name").visible_if(|_, pid| async move { pid == "admin" }));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let id = category(&app, "Secret").await;
    let body = json!({ "name": "A", "shots": [{ "owner_id": id }] });
    let (status, row) = app.post(ALBUMS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{ALBUMS}/{}", row["id"]);
    let options = format!("{ALBUMS}/options/shots.owner_id?q=Sec");
    for (pid, name, found) in [
        ("admin", "Secret".to_string(), 1),
        ("staff", format!("#{id}"), 0),
    ] {
        let (_, shown) = app.as_user(pid, "GET", &url, None).await;
        let labels = &shown["_labels"]["shots.owner_id"];
        assert_eq!(labels[id.to_string()], name, "{shown}");
        let (status, choices) = app.as_user(pid, "GET", &options, None).await;
        assert_eq!(status, StatusCode::OK, "{choices}");
        assert_eq!(choices.as_array().unwrap().len(), found, "{pid}");
    }
}

#[tokio::test]
async fn the_order_of_a_tree_doesnt_tell_hidden_names() {
    let ctx = context().await;
    let products = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").visible_if(|_, pid| async move { pid == "admin" }))
        .field(Field::number("price"))
        .field(Field::text("status"))
        .field(Field::belongs_to("category_id", "products", "name"))
        .default_sort("name")
        .tree("category_id");
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let mut ids = Vec::new();
    for name in ["B", "C", "A"] {
        ids.push(app.product(name, 1).await);
    }
    let by_name = [ids[2], ids[0], ids[1]];
    let url = format!("{PRODUCTS}/options/category_id");
    let order = |choices: &Value| -> Vec<i64> {
        let choices = choices.as_array().unwrap();
        choices.iter().map(|c| c["id"].as_i64().unwrap()).collect()
    };
    let (_, all) = app.get(&url).await;
    assert_eq!(order(&all), by_name, "{all}");
    assert_eq!(all[0]["label"], "A");
    let (_, theirs) = app.staff("GET", &url, None).await;
    assert_eq!(order(&theirs).len(), 3, "{theirs}");
    assert_ne!(order(&theirs), by_name, "{theirs}");
    for choice in theirs.as_array().unwrap() {
        assert_eq!(choice["label"], format!("#{}", choice["id"]), "{theirs}");
        assert_eq!(choice["depth"], 0, "{theirs}");
    }
}

#[tokio::test]
async fn a_title_left_off_a_record_isnt_told_by_search_or_breadcrumbs() {
    let ctx = context().await;
    let categories =
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
            .field(
                Field::text("name")
                    .searchable()
                    .visible_when(|row| row["name"] != "Old secret"),
            )
            .title("name")
            .has_many("products", "category_id");
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    for (name, title) in [
        ("Old secret", Value::Null),
        ("Old shelf", json!("Old shelf")),
    ] {
        let id = category(&app, name).await;
        let (_, found) = app.get("/admin/api/search?q=Old").await;
        let hit = found[0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|hit| hit["id"] == id)
            .unwrap();
        assert_eq!(hit["title"], title, "{found}");
        let (_, shown) = app.get(&format!("{CATEGORIES}/{id}")).await;
        assert_eq!(shown["_title"], title, "{shown}");
        let url = format!("{CATEGORIES}/{id}/has_many/products/category_id/parent");
        let (status, parent) = app.get(&url).await;
        assert_eq!(status, StatusCode::OK, "{parent}");
        assert_eq!(parent, json!({ "id": id, "_title": title }));
    }
}

#[tokio::test]
async fn a_singletons_id_is_concealed_too() {
    let ctx = context().await;
    let one = Resource::singleton::<
        crate::support::categories::Entity,
        crate::support::categories::ActiveModel,
    >("categories", "Settings")
    .field(Field::text("name"));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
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
