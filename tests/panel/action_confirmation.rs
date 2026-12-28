//! Actions that have to be confirmed by typing.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use activeadmin::{ActiveAdmin, CustomAction};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{
    app_with, categories_resource, context, item, products_resource, App, PRODUCTS,
};

fn purge(ran: Arc<AtomicUsize>) -> CustomAction {
    CustomAction::new("purge", "Purge", move |_, _| {
        ran.fetch_add(1, Ordering::SeqCst);
        async { Ok(String::new()) }
    })
    .destructive()
    .confirm_text("PURGE")
}

async fn run(app: &App, body: Value) -> (StatusCode, Value) {
    app.post(&format!("{PRODUCTS}/actions/purge"), body).await
}

#[tokio::test]
async fn runs_only_once_the_text_is_typed() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = app_with(products_resource().action(purge(ran.clone()))).await;
    let id = app.post(PRODUCTS, item("Mouse", "draft")).await.1["id"].clone();

    let meta = app.get("/admin/api/meta").await.1;
    let action = &meta["resources"][0]["actions"][0];
    assert_eq!(action["confirm"], true, "{meta}");
    assert_eq!(action["destructive"], true, "{meta}");
    assert_eq!(action["confirm_text"], "PURGE", "{meta}");

    for typed in [
        json!({ "ids": [id] }),
        json!({ "ids": [id], "confirmation": "purge" }),
    ] {
        let (status, body) = run(&app, typed).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["_confirmation"].is_string(), "{body}");
    }
    assert_eq!(ran.load(Ordering::SeqCst), 0);

    let (status, body) = run(&app, json!({ "ids": [id], "confirmation": "PURGE" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn refuses_a_text_nobody_could_type() {
    let ctx = context().await;
    for text in ["", " PURGE"] {
        let action = purge(Arc::default()).confirm_text(text);
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().action(action))
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains("confirm_text"), "{refused}");
    }
}
