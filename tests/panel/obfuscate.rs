//! Sequential ids stay off URLs and JSON.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Rows, Sqids};
use axum::{http::StatusCode, Router};
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, Schema, Set};
use serde_json::json;

use crate::support::{categories, categories_resource, context, products, products_resource, App};

const PRODUCTS: &str = "/admin/api/resources/products";
const CATEGORIES: &str = "/admin/api/resources/categories";

async fn panel() -> App {
    panel_with(
        ActiveAdmin::new("Test")
            .open_by_default()
            .obfuscate_ids(Sqids::default()),
    )
    .await
}

async fn panel_with(active_admin: ActiveAdmin) -> App {
    let ctx = context().await;
    categories::ActiveModel {
        name: Set("Tools".into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    products::ActiveModel {
        name: Set("Hammer".into()),
        price: Set(10),
        status: Set("published".into()),
        category_id: Set(Some(1)),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    let router = active_admin
        .resource(products_resource())
        .resource(categories_resource())
        .authorize(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

#[tokio::test]
async fn urls_and_json_use_encoded_ids() {
    let app = panel().await;
    let (status, list) = app.get(PRODUCTS).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let id = list["rows"][0]["id"].as_str().expect("encoded id");
    assert_ne!(id, "1");
    assert!(id.chars().any(|ch| !ch.is_ascii_digit()), "{id}");
    assert!(!list["rows"][0]["category_id"].as_str().unwrap().is_empty());

    let (status, row) = app.get(&format!("{PRODUCTS}/{id}")).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["id"], id);
    assert_eq!(row["name"], "Hammer");
    assert_eq!(row["category_id"], list["rows"][0]["category_id"]);

    let (status, _) = app.get(&format!("{PRODUCTS}/1")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let category = list["rows"][0]["category_id"].as_str().unwrap();
    let (status, filtered) = app
        .get(&format!("{PRODUCTS}?f.category_id={category}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{filtered}");
    assert_eq!(filtered["rows"].as_array().unwrap().len(), 1);

    let (status, _) = app.get(&format!("{PRODUCTS}?f.category_id=1")).await;
    assert_ne!(status, StatusCode::OK);

    let (status, choices) = app.get(&format!("{PRODUCTS}/options/category_id")).await;
    assert_eq!(status, StatusCode::OK, "{choices}");
    assert_eq!(choices[0]["id"], category);

    let (status, refused) = app
        .post(
            PRODUCTS,
            json!({
                "name": "Bare",
                "price": 4,
                "status": "draft",
                "category_id": 1,
            }),
        )
        .await;
    assert_ne!(status, StatusCode::CREATED, "{refused}");

    let (status, created) = app
        .post(
            PRODUCTS,
            json!({
                "name": "Saw",
                "price": 4,
                "status": "draft",
                "category_id": category,
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let created_id = created["id"].as_str().expect("encoded");
    assert_ne!(created_id, "2");

    let (status, _) = app
        .patch(
            &format!("{PRODUCTS}/{created_id}"),
            json!({ "name": "Hand saw" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, shown) = app.get(&format!("{CATEGORIES}/{category}")).await;
    assert_eq!(status, StatusCode::OK, "{shown}");
    assert_eq!(shown["id"], category);
}

#[tokio::test]
async fn a_bad_id_is_not_found_and_rows_still_apply() {
    let app = panel().await;
    let (status, _) = app.get(&format!("{PRODUCTS}/not-an-id")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let ctx = context().await;
    products::ActiveModel {
        name: Set("Hidden".into()),
        price: Set(1),
        status: Set("draft".into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(products_resource().rows(|_, _| async {
            use sea_orm::{ColumnTrait, Condition};
            Rows::Where(Condition::all().add(products::Column::Status.eq("published")))
        }))
        .resource(categories_resource())
        .authorize(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (status, list) = app.get(PRODUCTS).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(list["rows"].as_array().unwrap().is_empty());
    let id = sqids::Sqids::default().encode(&[1]).unwrap();
    let (status, _) = app.get(&format!("{PRODUCTS}/{id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn history_uses_the_encoded_id() {
    let ctx = context().await;
    ctx.db
        .execute(
            &Schema::new(DbBackend::Sqlite)
                .create_table_from_entity(crate::support::admin_changes::Entity),
        )
        .await
        .unwrap();
    products::ActiveModel {
        name: Set("Hammer".into()),
        price: Set(10),
        status: Set("published".into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    let router = ActiveAdmin::new("Test").open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(products_resource())
        .resource(categories_resource())
        .history::<crate::support::admin_changes::Entity, crate::support::admin_changes::ActiveModel>()
        .authorize(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, list) = app.get(PRODUCTS).await;
    let id = list["rows"][0]["id"].as_str().unwrap();
    let (status, _) = app
        .patch(&format!("{PRODUCTS}/{id}"), json!({ "name": "Mallet" }))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, history) = app.get(&format!("{PRODUCTS}/{id}/history")).await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert!(!history.as_array().unwrap().is_empty());
    let (status, _) = app.get(&format!("{PRODUCTS}/1/history")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let router = ActiveAdmin::new("Test").open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(products_resource())
        .resource(categories_resource())
        .history::<crate::support::admin_changes::Entity, crate::support::admin_changes::ActiveModel>()
        .audit_log(|_, _| async { true })
        .authorize(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (status, log) = app.get("/admin/api/history").await;
    assert_eq!(status, StatusCode::OK, "{log}");
    let record = log["entries"][0]["record"]
        .as_str()
        .expect("encoded record");
    assert_eq!(record, id);
    assert!(log["entries"][0]["id"].as_str().is_some());
}

#[tokio::test]
async fn nested_urls_use_encoded_ids() {
    let ctx = context().await;
    categories::ActiveModel {
        name: Set("Tools".into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    products::ActiveModel {
        name: Set("Hammer".into()),
        price: Set(10),
        status: Set("published".into()),
        category_id: Set(Some(1)),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(products_resource().nested_in("categories", "category_id"))
        .resource(categories_resource().has_many("products", "category_id"))
        .authorize(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, products) = app.get(PRODUCTS).await;
    let (_, categories) = app.get(CATEGORIES).await;
    let id = products["rows"][0]["id"].as_str().unwrap();
    let parent = categories["rows"][0]["id"].as_str().unwrap();
    let nested = format!("{CATEGORIES}/{parent}/children/products/{id}");
    let (status, row) = app.get(&nested).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["id"], id);
    assert_eq!(row["category_id"], parent);
    let (status, _) = app
        .get(&format!("{CATEGORIES}/1/children/products/1"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, saved) = app
        .patch(&nested, json!({ "name": "Mallet", "category_id": parent }))
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["name"], "Mallet");
    assert_eq!(saved["id"], id);
}

#[tokio::test]
async fn a_bad_alphabet_is_refused_at_mount() {
    let ctx = context().await;
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default().alphabet("ab/"))
        .resource(products_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err();
    let message = error.to_string();
    assert!(message.contains("obfuscate_ids"), "{message}");
}

#[tokio::test]
async fn without_obfuscation_ids_stay_numbers() {
    let app = panel_with(ActiveAdmin::new("Test").open_by_default()).await;
    let (status, list) = app.get(PRODUCTS).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["rows"][0]["id"], 1);
    let (status, row) = app.get(&format!("{PRODUCTS}/1")).await;
    assert_eq!(status, StatusCode::OK, "{row}");
}
