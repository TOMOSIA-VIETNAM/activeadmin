//! What an empty list says.

use activeadmin::ActiveAdmin;
use activeadmin::Mount;
use axum::Router;

use crate::support::{categories_resource, context, products_resource, App};

async fn meta_of(products: activeadmin::Resource) -> serde_json::Value {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    app.get("/admin/api/meta").await.1
}

#[tokio::test]
async fn a_list_says_nothing_of_its_own_unless_told_to() {
    let meta = meta_of(products_resource()).await;
    assert_eq!(meta["resources"][0]["empty_state"], serde_json::Value::Null);
}

#[tokio::test]
async fn the_interface_gets_the_title_and_the_description() {
    let meta =
        meta_of(products_resource().empty_state("No products yet", "Create the first one")).await;
    assert_eq!(
        meta["resources"][0]["empty_state"],
        serde_json::json!({ "title": "No products yet", "text": "Create the first one" })
    );
    let meta = meta_of(products_resource().empty_state("No products yet", " ")).await;
    assert_eq!(
        meta["resources"][0]["empty_state"]["text"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn refuses_an_empty_state_without_a_title() {
    let ctx = context().await;
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().empty_state("  ", "Create one"))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("empty_state"), "{error}");
}
