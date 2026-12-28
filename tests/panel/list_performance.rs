use activeadmin::Mount;
use std::sync::{Arc, Mutex};

use activeadmin::{ActiveAdmin, Field};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    categories_resource, context, product_tags, products_resource, tags_field, App, CATEGORIES,
    PRODUCTS,
};

#[tokio::test]
async fn list_queries_are_batched_and_cached_within_each_page() {
    let mut ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity))
        .await
        .unwrap();
    let statements = Arc::new(Mutex::new(Vec::new()));
    ctx.db.set_metric_callback({
        let statements = statements.clone();
        move |info| statements.lock().unwrap().push(info.statement.sql.clone())
    });
    let app = App {
        router: ActiveAdmin::new("Shop")
            .open_by_default()
            .per_page_steps(&[1, 20])
            .resource(categories_resource())
            .resource(
                products_resource()
                    .field(tags_field(("product_id", "category_id")))
                    .field(Field::computed("total", |row| {
                        (row["price"].as_i64().unwrap_or(0) * 2).into()
                    })),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    for i in 1..=20 {
        let (status, category) = app
            .post(CATEGORIES, json!({"name":format!("Category {i}")}))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{category}");
        let (status, row) = app
            .post(
                PRODUCTS,
                json!({
                    "name":format!("Product {i}"), "price":i, "status":"draft",
                    "category_id":category["id"], "tags":[category["id"]]
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
    }
    let take_statements = || std::mem::take(&mut *statements.lock().unwrap());
    take_statements();
    let (status, small) = app.get(&format!("{PRODUCTS}?per_page=1")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(small["rows"].as_array().unwrap().len(), 1);
    let small = take_statements();

    let (status, large) = app.get(&format!("{PRODUCTS}?per_page=20")).await;
    assert_eq!(status, StatusCode::OK);
    let rows = large["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 20);
    for row in rows {
        let name = format!("Category {}", row["category_id"]);
        assert_eq!(row["_labels"]["category_id"], name);
        assert_eq!(row["_labels"]["tags"], json!([name]));
        assert_eq!(row["total"], 2 * row["price"].as_i64().unwrap());
    }
    let large = take_statements();
    assert_eq!(small.len(), large.len(), "{small:?} vs {large:?}");
    for table in ["categories", "product_tags"] {
        let from = format!("FROM \"{table}\"");
        assert_eq!(
            large.iter().filter(|sql| sql.contains(&from)).count(),
            1,
            "{large:?}"
        );
    }

    let id = rows[0]["category_id"].as_i64().unwrap();
    assert_eq!(
        app.patch(&format!("{CATEGORIES}/{id}"), json!({"name":"Updated"}))
            .await
            .0,
        StatusCode::OK
    );
    let (_, fresh) = app.get(&format!("{PRODUCTS}?per_page=1")).await;
    assert_eq!(fresh["rows"][0]["_labels"]["category_id"], "Updated");
    assert_eq!(fresh["rows"][0]["_labels"]["tags"], json!(["Updated"]));
}
