//! Inputs with no column behind them.

use activeadmin::Mount;
use std::sync::{Arc, Mutex};

use activeadmin::{ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::{json, Map, Value};

use crate::support::{
    app_with, categories_resource, context, item, products_resource, App, PRODUCTS,
};

type Seen = Arc<Mutex<Vec<Map<String, Value>>>>;

async fn app() -> (App, Seen) {
    let seen = Seen::default();
    let log = seen.clone();
    let resource = products_resource()
        .field(Field::boolean("notify").virtual_input())
        .field(Field::text("reason").virtual_input().validate(|v| {
            (v != "no")
                .then_some(())
                .ok_or_else(|| "Say more".to_string())
        }))
        .before_save(|mut product| async move {
            let why = product.inputs.get("reason").and_then(Value::as_str);
            if let Some(why) = why.map(str::to_string) {
                product.set("description", why);
            }
            Ok(product)
        })
        .after_save(move |product| {
            let log = log.clone();
            async move {
                log.lock().unwrap().push(product.inputs);
                Ok(())
            }
        });
    (app_with(resource).await, seen)
}

#[tokio::test]
async fn hooks_get_what_was_typed_and_nothing_stores_it() {
    let (app, seen) = app().await;
    let mut body = item("Mouse", "draft");
    body["reason"] = json!("new stock");
    let (status, row) = app.post(PRODUCTS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["description"], "new stock");
    assert!(row.get("reason").is_none() && row.get("notify").is_none());

    // Ticking the box alone changes no column, and still reaches the hook.
    let url = format!("{PRODUCTS}/{}", row["id"]);
    let (status, row) = app.patch(&url, json!({ "notify": true })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(
        *seen.lock().unwrap(),
        [
            Map::from_iter([
                ("notify".into(), json!(false)),
                ("reason".into(), json!("new stock"))
            ]),
            Map::from_iter([("notify".into(), json!(true))]),
        ]
    );

    let (status, body) = app.patch(&url, json!({ "reason": "no" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"]["reason"], "Say more", "{body}");
}

#[tokio::test]
async fn is_only_on_the_forms() {
    let (app, _) = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = meta["resources"][0]["fields"].as_array().unwrap();
    let reason = fields.iter().find(|f| f["key"] == "reason").unwrap();
    assert_eq!(reason["on_form"], true, "{reason}");
    assert_eq!(reason["on_index"], false);
    assert_eq!(reason["on_show"], false);
}

#[tokio::test]
async fn refuses_what_needs_a_column_and_what_has_one() {
    let ctx = context().await;
    let refused = |resource: Resource| {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string()
    };
    let with = |field: Field| refused(products_resource().field(field.virtual_input()));
    assert!(with(Field::text("sku").sortable()).contains("sort"));
    assert!(with(Field::text("sku").unique()).contains("unique"));
    assert!(with(Field::text("sku").readonly()).contains("on the form"));
    assert!(with(Field::file("manual")).contains("needs a column"));
    // The column would silently stop being saved.
    let column = Resource::new::<
        crate::support::categories::Entity,
        crate::support::categories::ActiveModel,
    >("products", "Products")
    .field(Field::text("name").virtual_input());
    assert!(refused(column).contains("never be saved"));
    let action = CustomAction::new("ping", "Ping", |_, _| async { Ok(String::new()) })
        .field(Field::text("note").virtual_input());
    assert!(refused(products_resource().action(action)).contains("action"));
}
