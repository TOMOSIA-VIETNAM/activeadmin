//! With `obfuscate_ids`, no answer holds a sequential id, and what it holds
//! instead can be sent back.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Card, CardRow, CustomAction, Field, Resource, Sqids};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, Schema};
use serde_json::{json, Value};

use crate::repeater_fields::albums;
use crate::support::{
    categories_resource, categories_with_products, context, item, products_resource, App,
    CATEGORIES, PRODUCTS,
};

fn products() -> Resource {
    let publish = CustomAction::new("publish", "Publish", |_, ids| async move {
        Ok(format!("Published {}", ids.len()))
    })
    .only_when(|row| row["status"] == "draft");
    let shelve = CustomAction::with_input("shelve", "Shelve", |_, _, input| async move {
        Ok(input["onto"].to_string())
    })
    .field(Field::belongs_to("onto", "categories", "name"));
    products_resource()
        .field(Field::record_link("shelf", "categories", |row| {
            row["category_id"].clone()
        }))
        .expand_row(&["category_id"])
        .action(publish)
        .action(shelve)
}

/// The panel, a category and the ids of a draft and a published product in it.
async fn panel() -> (App, Value, [Value; 2]) {
    let ctx = context().await;
    let sales = Card::table("sales", "Sales", &[("name", "Name")], |_| async {
        Ok(vec![
            CardRow::new(["Lamp"]).record(1),
            CardRow::new(["All"]),
        ])
    })
    .row_links("products");
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(products())
        .resource(categories_with_products().title("name"))
        .card(sales)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (status, category) = app.post(CATEGORIES, json!({ "name": "Tools" })).await;
    assert_eq!(status, StatusCode::CREATED, "{category}");
    let category = category["id"].clone();
    let mut ids = Vec::new();
    for status in ["draft", "published"] {
        let mut body = item("Lamp", status);
        body["category_id"] = category.clone();
        let (status, row) = app.post(PRODUCTS, body).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        assert!(row["id"].is_string(), "{row}");
        ids.push(row["id"].clone());
    }
    let ids = [ids[0].clone(), ids[1].clone()];
    (app, category, ids)
}

fn text(id: &Value) -> &str {
    id.as_str().expect("an encoded id")
}

#[tokio::test]
async fn an_action_names_the_records_it_skipped_by_encoded_ids() {
    let (app, _, ids) = panel().await;
    let url = format!("{PRODUCTS}/actions/publish");
    let (status, done) = app.post(&url, json!({ "ids": ids })).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["skipped"], json!([ids[1]]), "{done}");
}

#[tokio::test]
async fn an_actions_choices_are_encoded_and_read_back() {
    let (app, category, ids) = panel().await;
    let url = format!("{PRODUCTS}/actions/shelve");
    let named = json!([{ "id": category, "label": "Tools" }]);
    for query in ["".to_string(), format!("?ids={}", text(&category))] {
        let (status, choices) = app.get(&format!("{url}/options/onto{query}")).await;
        assert_eq!(status, StatusCode::OK, "{choices}");
        assert_eq!(choices, named);
    }
    // The action gets the id as the table holds it, or nothing.
    for (sent, got) in [(category, "1"), (json!(""), "null")] {
        let body = json!({ "ids": [ids[0]], "input": { "onto": sent } });
        let (status, done) = app.post(&url, body).await;
        assert_eq!(status, StatusCode::OK, "{done}");
        assert_eq!(done["message"], got);
    }
    let body = json!({ "ids": [ids[0]], "input": { "onto": 1 } });
    let (status, refused) = app.post(&url, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
}

#[tokio::test]
async fn links_to_other_records_are_encoded() {
    let (app, category, ids) = panel().await;
    let url = format!("{PRODUCTS}/{}", text(&ids[0]));
    let (_, shown) = app.get(&url).await;
    assert_eq!(shown["shelf"], category, "{shown}");
    assert_eq!(shown["_labels"]["shelf"], "Tools");

    let (status, expansion) = app.get(&format!("{url}/expansion")).await;
    assert_eq!(status, StatusCode::OK, "{expansion}");
    assert_eq!(expansion["row"]["id"], ids[0], "{expansion}");
    assert_eq!(expansion["row"]["category_id"], category, "{expansion}");

    let parent = format!(
        "{CATEGORIES}/{}/has_many/products/category_id/parent?record={}",
        text(&category),
        text(&ids[0]),
    );
    let (status, parent) = app.get(&parent).await;
    assert_eq!(status, StatusCode::OK, "{parent}");
    assert_eq!(parent, json!({ "id": category, "_title": "Tools" }));
}

#[tokio::test]
async fn a_table_cards_rows_link_by_encoded_ids() {
    let (app, _, ids) = panel().await;
    let (status, dashboard) = app.get("/admin/api/dashboard").await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    assert_eq!(
        dashboard["cards"][0]["data"]["table"]["rows"],
        json!([
            { "cells": ["Lamp"], "record": ids[0] },
            { "cells": ["All"], "record": null }
        ])
    );
}

#[tokio::test]
async fn links_in_items_are_encoded_and_read_back() {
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
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, category) = app.post(CATEGORIES, json!({ "name": "Tools" })).await;
    let id = category["id"].clone();
    let body = json!({ "name": "A", "shots": [{ "owner_id": id }] });
    let (status, row) = app.post("/admin/api/resources/albums", body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let stored = albums::Entity::find().one(&ctx.db).await.unwrap().unwrap();
    let stored = serde_json::to_value(stored).unwrap();
    assert_eq!(stored["shots"], json!([{ "owner_id": 1 }]));

    let url = format!("/admin/api/resources/albums/{}", text(&row["id"]));
    let (_, shown) = app.get(&url).await;
    assert_eq!(shown["shots"], json!([{ "owner_id": id }]), "{shown}");
    assert_eq!(
        shown["_labels"]["shots.owner_id"],
        json!({ text(&id): "Tools" }),
        "{shown}"
    );
}

#[tokio::test]
async fn a_number_typed_among_choices_is_no_id() {
    let (app, category, _) = panel().await;
    let options = format!("{PRODUCTS}/options/category_id?q=");
    let (_, raw) = app.get(&format!("{options}1")).await;
    assert_eq!(raw, json!([]));
    let (_, encoded) = app.get(&format!("{options}{}", text(&category))).await;
    assert_eq!(encoded[0]["id"], category);
}
