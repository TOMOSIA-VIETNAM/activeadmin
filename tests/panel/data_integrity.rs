//! What a failed or repeated declaration must not lose.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, PaginatorTrait, Schema};
use serde_json::json;

use crate::support::{
    admin_changes, app_with, categories_resource, category, context, item, products,
    products_resource, tags_field, App, CATEGORIES, PRODUCTS,
};

async fn mounted(resource: Resource) -> (App, loco_rs::app::AppContext) {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

/// The join table is missing, so storing the links fails.
#[tokio::test]
async fn a_record_whose_links_fail_is_not_kept() {
    let (app, ctx) =
        mounted(products_resource().field(tags_field(("product_id", "category_id")))).await;
    let tag = category(&app, "Tag").await;
    let mut body = item("Lamp", "draft");
    body["tags"] = json!([tag]);
    let (status, failed) = app.post(PRODUCTS, body).await;
    assert!(status.is_server_error(), "{failed}");
    assert_eq!(products::Entity::find().count(&ctx.db).await.unwrap(), 0);
}

/// Someone saves between revert's check and its write.
#[tokio::test]
async fn a_revert_does_not_undo_a_save_that_slips_in() {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::textarea("description"))
        .lock_version("price")
        .before_save(|saving| async move {
            if saving
                .values
                .get("name")
                .is_some_and(|name| name == "Before")
                && !saving.is_new()
            {
                saving
                    .ctx
                    .db
                    .execute_unprepared("UPDATE products SET name = 'Theirs', price = price + 1")
                    .await
                    .unwrap();
            }
            Ok(saving)
        });
    let (app, _) = mounted(resource).await;
    let (_, row) = app
        .post(PRODUCTS, json!({ "name": "Before", "status": "draft" }))
        .await;
    let url = format!("{PRODUCTS}/{}", row["id"]);
    let (status, _) = app.patch(&url, json!({ "name": "After" })).await;
    assert_eq!(status, StatusCode::OK);
    let (_, history) = app.get(&format!("{url}/history")).await;
    let event = history
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["action"] == "update")
        .unwrap();
    let (status, said) = app
        .post(&format!("{url}/history/{}/revert", event["id"]), json!({}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(app.get(&url).await.1["name"], "Theirs");
}

/// A table the panel doesn't know points at the record.
#[tokio::test]
async fn a_delete_the_database_refuses_is_explained() {
    let (app, ctx) = mounted(products_resource()).await;
    let id = category(&app, "Used").await;
    ctx.db
        .execute_unprepared(&format!(
            "CREATE TABLE labels (category_id INTEGER REFERENCES categories(id) ON DELETE RESTRICT); \
             INSERT INTO labels VALUES ({id});"
        ))
        .await
        .unwrap();
    let (status, said) = app.delete(&format!("{CATEGORIES}/{id}")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
}

#[tokio::test]
async fn a_second_rule_does_not_lift_the_first() {
    let resource = products_resource()
        .authorize(|_, _, action| async move { action != Action::Delete })
        .authorize(|_, _, _| async { true });
    let app = app_with(resource).await;
    let (_, row) = app.post(PRODUCTS, item("Lamp", "draft")).await;
    let (status, _) = app.delete(&format!("{PRODUCTS}/{}", row["id"])).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_second_row_rule_does_not_lift_the_first() {
    let resource = products_resource()
        .rows(|_, _| async { Rows::None })
        .rows(|_, _| async { Rows::All });
    let (app, ctx) = mounted(resource).await;
    ctx.db
        .execute_unprepared(
            "INSERT INTO products (name, price, status) VALUES ('Secret', 1, 'draft')",
        )
        .await
        .unwrap();
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);
}

#[tokio::test]
async fn both_before_save_hooks_run() {
    let resource = products_resource()
        .before_save(|mut saving| async move {
            saving.set("description", "stamped");
            Ok(saving)
        })
        .before_save(|mut saving| async move {
            saving.set("price", 9);
            Ok(saving)
        });
    let app = app_with(resource).await;
    let (_, row) = app.post(PRODUCTS, item("Lamp", "draft")).await;
    assert_eq!(row["price"], 9);
    assert_eq!(row["description"], "stamped");
}

#[tokio::test]
async fn two_ways_of_writing_a_record_are_refused() {
    let ctx = context().await;
    let twice = products_resource()
        .save_with(|_| async { Err("one".to_string()) })
        .save_with(|_| async { Err("two".to_string()) });
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(twice)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(refused.contains("`save_with` is set twice"), "{refused}");
}

#[tokio::test]
async fn a_field_locked_by_either_condition_is_locked() {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(
            Field::number("price")
                .readonly_when(|row| row["name"] == "Fixed")
                .readonly_when(|row| row["price"] == 5),
        )
        .field(Field::select("status", &[("draft", "Draft")]));
    let app = app_with(resource).await;
    for (name, price) in [("Fixed", 1), ("Other", 5)] {
        let sent = json!({ "name": name, "price": price, "status": "draft" });
        let (_, row) = app.post(PRODUCTS, sent).await;
        let url = format!("{PRODUCTS}/{}", row["id"]);
        app.patch(&url, json!({ "price": 9 })).await;
        assert_eq!(app.get(&url).await.1["price"], price, "{name}");
    }
}

/// Without a lock column, the fields themselves are what is compared.
#[tokio::test]
async fn a_revert_without_a_lock_column_is_refused_too() {
    let resource = products_resource().before_save(|saving| async move {
        let back = saving
            .values
            .get("name")
            .is_some_and(|name| name == "Before");
        if back && !saving.is_new() {
            saving
                .ctx
                .db
                .execute_unprepared("UPDATE products SET name = 'Theirs'")
                .await
                .unwrap();
        }
        Ok(saving)
    });
    let (app, _) = mounted(resource).await;
    let (_, row) = app.post(PRODUCTS, item("Before", "draft")).await;
    let url = format!("{PRODUCTS}/{}", row["id"]);
    app.patch(&url, json!({ "name": "After" })).await;
    let (_, history) = app.get(&format!("{url}/history")).await;
    let event = history
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["action"] == "update")
        .unwrap();
    let (status, said) = app
        .post(&format!("{url}/history/{}/revert", event["id"]), json!({}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(app.get(&url).await.1["name"], "Theirs");
}
