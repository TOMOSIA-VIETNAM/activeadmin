//! How long a notice stays.

use activeadmin::Mount;
use std::time::Duration;

use activeadmin::ActiveAdmin;
use axum::Router;

use crate::support::{categories_resource, context, products_resource, App};

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .resource(categories_resource())
        .authorize(|_, _| async { true })
}

async fn timeout_of(active_admin: ActiveAdmin) -> serde_json::Value {
    let ctx = context().await;
    let app = App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    };
    app.get("/admin/api/meta").await.1["notice_timeout"].clone()
}

#[tokio::test]
async fn a_notice_stays_unless_told_to_go() {
    assert_eq!(timeout_of(active_admin()).await, serde_json::Value::Null);
}

#[tokio::test]
async fn the_interface_is_told_how_long_to_keep_a_notice() {
    let timed = active_admin().notice_timeout(Duration::from_secs(5));
    assert_eq!(timeout_of(timed).await, 5000);
    let quick = active_admin().notice_timeout(Duration::from_millis(1500));
    assert_eq!(timeout_of(quick).await, 1500);
}

#[tokio::test]
async fn refuses_a_notice_that_would_go_at_once() {
    let ctx = context().await;
    let error = active_admin()
        .notice_timeout(Duration::ZERO)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("notice_timeout"), "{error}");
}
