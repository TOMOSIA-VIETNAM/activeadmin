//! What an action's dialog says and how it behaves.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field};
use axum::Router;

use crate::support::{app_with, categories_resource, context, products_resource};

fn send() -> CustomAction {
    CustomAction::new("send", "Send", |_, _| async { Ok(String::new()) })
}

#[tokio::test]
async fn tells_the_interface_what_was_set() {
    let set = send()
        .description("Goes out at once.")
        .confirm_label("Send now")
        .wide()
        .closes_on_backdrop();
    let app = app_with(products_resource().action(set)).await;
    let meta = app.get("/admin/api/meta").await.1;
    let action = &meta["resources"][0]["actions"][0];
    assert_eq!(action["description"], "Goes out at once.", "{meta}");
    assert_eq!(action["confirm_label"], "Send now", "{meta}");
    assert_eq!(action["confirm"], true, "{meta}");
    assert_eq!(action["wide"], true, "{meta}");
    assert_eq!(action["closes_on_backdrop"], true, "{meta}");
}

#[tokio::test]
async fn refuses_settings_that_make_no_sense() {
    let ctx = context().await;
    for (action, said) in [
        (send().description("  "), "description"),
        (send().confirm_label(""), "confirm_label"),
        (send().wide(), "no dialog"),
        (send().closes_on_backdrop(), "no dialog"),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().action(action))
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
    // A form is a dialog too.
    let with_a_form = send().field(Field::text("subject")).wide();
    let _mounted = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().action(with_a_form))
        .resource(categories_resource())
        .mount(Router::new(), &ctx)
        .unwrap();
}
