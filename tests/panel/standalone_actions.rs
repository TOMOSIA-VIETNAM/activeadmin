//! Actions that run on no record.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, View};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, products_resource, PRODUCTS};

fn report() -> CustomAction {
    CustomAction::with_context("report", "Report", |action| async move {
        let name = action.input["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        Ok(format!(
            "{name} for {} ({})",
            action.user_pid,
            action.ids.len()
        ))
    })
    .field(Field::text("name").required())
    .standalone()
}

#[tokio::test]
async fn runs_without_a_record() {
    let app = app_with(products_resource().action(report())).await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(
        meta["resources"][0]["actions"][0]["standalone"], true,
        "{meta}"
    );

    let url = format!("{PRODUCTS}/actions/report");
    let (status, body) = app
        .post(&url, json!({ "ids": [], "input": { "name": "Sales" } }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "Sales for admin (0)");
    // The form is still checked.
    let (status, body) = app.post(&url, json!({ "ids": [] })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    // And it isn't run "on" anything.
    let chosen = json!({ "ids": [1], "input": { "name": "Sales" } });
    let (status, _) = app.post(&url, chosen).await;
    assert!(status.is_client_error(), "{status}");
}

#[tokio::test]
async fn refuses_what_needs_a_record() {
    let ctx = context().await;
    for (action, said) in [
        (report().only_when(|_| true), "only_when"),
        (report().visible_on(View::Show), "visible_on"),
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
}
