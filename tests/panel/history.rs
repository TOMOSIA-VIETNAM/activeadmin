//! Who changed what.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    admin_changes, app_with, categories, categories_resource, category, context, documents,
    product_tags, products_resource, tags_field, App, CATEGORIES, DOCUMENTS, PRODUCTS,
};

/// Products with tags, a history, and users named after their `pid`.
async fn app_with_history(resource: Resource) -> App {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .user_name(|_, pid| async move { Some(format!("{pid}@example.test")) })
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

#[tokio::test]
async fn remembers_who_changed_what() {
    let resource = products_resource()
        .field(tags_field(("product_id", "category_id")))
        .action(CustomAction::new("ping", "Ping", |_, _| async {
            Ok("pong".to_string())
        }));
    let app = app_with_history(resource).await;
    let tag = category(&app, "Red").await;
    let (status, created) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["id"].as_i64().unwrap();
    let url = format!("{PRODUCTS}/{id}");
    let history = format!("{url}/history");

    app.patch(&url, json!({ "price": 2, "tags": [tag] })).await;
    // Saving what's already there is not a change.
    app.patch(&url, json!({ "price": 2 })).await;
    let (status, _) = app
        .post(&format!("{PRODUCTS}/actions/ping"), json!({ "ids": [id] }))
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, entries) = app.get(&history).await;
    assert_eq!(status, StatusCode::OK, "{entries}");
    let actions: Vec<_> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["action", "update", "create"]);
    assert_eq!(entries[0]["label"], "Ping");
    assert_eq!(entries[1]["user"], "admin@example.test");
    assert_eq!(
        entries[1]["changes"],
        json!({ "price": [1, 2], "tags": [[], [tag]] })
    );
    assert!(entries[1]["at"].is_string(), "{entries}");

    // Another record's history is its own.
    let other = app.get(&format!("{CATEGORIES}/{tag}/history")).await.1;
    assert_eq!(other.as_array().unwrap().len(), 1, "{other}");
    app.delete(&url).await;
    assert_eq!(app.get(&history).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_history_never_quotes_a_password() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(Field::password("attachment", |plain| {
            Ok(format!("hashed {plain}"))
        }));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": "first" }))
        .await;
    let url = format!("{DOCUMENTS}/{}", row["id"]);
    app.patch(&url, json!({ "attachment": "second" })).await;

    let entries = app.get(&format!("{url}/history")).await.1;
    assert_eq!(entries[0]["changes"], json!({ "attachment": null }));
    // No name was given for users, so their pid stands in.
    assert_eq!(entries[0]["user"], "admin");
    assert!(!entries.to_string().contains("hashed"), "{entries}");
}

#[tokio::test]
async fn is_not_for_a_record_the_rule_keeps_from_them() {
    let resource = products_resource().authorize_record(|_, pid, _, record| async move {
        pid != "bob" || record["name"] != "Secret"
    });
    let app = app_with_history(resource).await;
    let id = app.product("Secret", 1).await;
    let url = format!("{PRODUCTS}/{id}/history");
    let (code, refused) = app.as_user("bob", "GET", &url, None).await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{refused}");
    let (code, _) = app.as_user("ann", "GET", &url, None).await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn without_a_history_there_is_none_to_show() {
    let app = app_with(products_resource()).await;
    let (_, row) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft" }),
        )
        .await;
    let url = format!("{PRODUCTS}/{}/history", row["id"]);
    assert_eq!(app.get(&url).await.0, StatusCode::NOT_FOUND);
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["history"], false);
}

#[tokio::test]
async fn refuses_a_history_table_without_its_columns() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .history::<categories::Entity, categories::ActiveModel>();
    assert!(active_admin.mount(Router::new(), &ctx).is_err());
}

#[tokio::test]
async fn a_background_action_is_noted_for_the_records_of_the_batches_that_went_well() {
    let action = CustomAction::new("ping", "Ping", |_, ids| async move {
        // The batch of the first record fails.
        if ids.iter().any(|id| id.to_string() == "1") {
            Err("no".to_string())
        } else {
            Ok("pong".to_string())
        }
    })
    .chunk(1);
    let app = app_with_history(products_resource().action(action)).await;
    let mut ids = Vec::new();
    for name in ["A", "B"] {
        ids.push(app.product(name, 1).await);
    }
    let (status, _) = app
        .post(&format!("{PRODUCTS}/actions/ping"), json!({ "ids": ids }))
        .await;
    assert_eq!(status, StatusCode::OK);
    for _ in 0..200 {
        let jobs = app.get("/admin/api/jobs").await.1;
        if jobs["jobs"][0]["status"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let actions = |id: i64| {
        let app = &app;
        async move {
            let entries = app.get(&format!("{PRODUCTS}/{id}/history")).await.1;
            entries
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["action"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(actions(ids[0]).await, ["create"]);
    assert_eq!(actions(ids[1]).await, ["action", "create"]);
}
