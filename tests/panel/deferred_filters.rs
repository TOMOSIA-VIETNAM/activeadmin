//! Filters that wait to be applied.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Resource};
use axum::Router;

use crate::support::{categories_resource, context, products_resource, App};

async fn mounted(products: Resource) -> Result<App, String> {
    let ctx = context().await;
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .map(|router| App { router })
        .map_err(|e| e.to_string())
}

#[tokio::test]
async fn a_list_applies_its_filters_at_once_unless_told_to_wait() {
    let app = mounted(products_resource()).await.unwrap();
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["defer_filters"], false);

    let app = mounted(products_resource().defer_filters()).await.unwrap();
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["defer_filters"], true);
}

#[tokio::test]
async fn refuses_to_defer_filters_there_are_none_of() {
    // `categories` has only a name, which isn't filterable.
    let ctx = context().await;
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().defer_filters())
        .resource(products_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(error.contains("defer_filters"), "{error}");
}
