//! Who is offered an action, for which records, and where.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Resource, View};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{app_with, context, item, products_resource, App, PRODUCTS};

fn publish() -> CustomAction {
    CustomAction::new("publish", "Publish", |_, ids| async move {
        Ok(format!("Published {}", ids.len()))
    })
}

fn offering() -> Resource {
    products_resource()
        .action(publish().only_when(|p| p["status"] == "draft"))
        .action(
            CustomAction::new("audit", "Audit", |_, _| async { Ok(String::new()) })
                .allowed_if(|_, pid| async move { pid == "auditor" })
                .visible_on(View::Show),
        )
}

async fn made(app: &App, status: &str) -> Value {
    let (code, row) = app.post(PRODUCTS, item("Mouse", status)).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    row["id"].clone()
}

async fn run(app: &App, key: &str, ids: &[&Value]) -> (StatusCode, Value) {
    app.post(&format!("{PRODUCTS}/actions/{key}"), json!({ "ids": ids }))
        .await
}

#[tokio::test]
async fn runs_only_on_the_records_it_applies_to() {
    let app = app_with(offering()).await;
    let draft = made(&app, "draft").await;
    let done = made(&app, "published").await;

    let row = app.get(&format!("{PRODUCTS}/{draft}")).await.1;
    assert_eq!(row["_can"]["actions"], json!(["publish"]), "{row}");
    let row = app.get(&format!("{PRODUCTS}/{done}")).await.1;
    assert_eq!(row["_can"]["actions"], json!([]), "{row}");

    let (status, body) = run(&app, "publish", &[&draft, &done]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["skipped"], json!([done]), "{body}");
    assert!(body["message"].as_str().unwrap().starts_with("Published 1"));
    let (status, _) = run(&app, "publish", &[&done]).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn is_kept_from_users_it_does_not_allow() {
    let app = app_with(offering()).await;
    let draft = made(&app, "draft").await;

    let meta = app.get("/admin/api/meta").await.1;
    let actions = meta["resources"][0]["actions"].as_array().unwrap();
    assert_eq!(actions.len(), 1, "{meta}");
    assert_eq!(actions[0]["key"], "publish");
    assert_eq!(actions[0]["view"], Value::Null, "no page named");
    let (status, _) = run(&app, "audit", &[&draft]).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn refuses_a_button_on_an_export() {
    let ctx = context().await;
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().action(publish().visible_on(View::Export)))
        .resource(crate::support::categories_resource())
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(refused.contains("action `publish`"), "{refused}");
}
