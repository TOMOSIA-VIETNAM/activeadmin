//! How long a notice stays.

use std::time::Duration;

use axum::Router;
use stationmaster::Station;

use crate::support::{categories_resource, context, products_resource, App};

fn station() -> Station {
    Station::new("Test")
        .resource(products_resource())
        .resource(categories_resource())
        .authorize(|_, _| async { true })
}

async fn timeout_of(station: Station) -> serde_json::Value {
    let ctx = context().await;
    let app = App {
        router: station.mount(Router::new(), &ctx).unwrap(),
    };
    app.get("/admin/api/meta").await.1["notice_timeout"].clone()
}

#[tokio::test]
async fn a_notice_stays_unless_told_to_go() {
    assert_eq!(timeout_of(station()).await, serde_json::Value::Null);
}

#[tokio::test]
async fn the_interface_is_told_how_long_to_keep_a_notice() {
    let timed = station().notice_timeout(Duration::from_secs(5));
    assert_eq!(timeout_of(timed).await, 5000);
    let quick = station().notice_timeout(Duration::from_millis(1500));
    assert_eq!(timeout_of(quick).await, 1500);
}

#[tokio::test]
async fn refuses_a_notice_that_would_go_at_once() {
    let ctx = context().await;
    let error = station()
        .notice_timeout(Duration::ZERO)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("notice_timeout"), "{error}");
}
