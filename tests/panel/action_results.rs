//! Actions that hand over a file or send the user to a page.

use activeadmin::Mount;
use activeadmin::{ActionResult, ActiveAdmin, CustomAction, View};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, products_resource, PRODUCTS};

fn sending(key: &str, make: fn() -> ActionResult) -> CustomAction {
    CustomAction::with_result(key, "Send", move |_| async move { Ok(make()) }).standalone()
}

#[tokio::test]
async fn hands_over_a_file_and_a_page_to_open() {
    let resource = products_resource()
        .action(sending("export", || {
            ActionResult::success("Exported")
                .download("a.csv", "id\n1\n")
                .redirect("/admin/products")
        }))
        .action(sending("plain", || ActionResult::success("Done")));
    let app = app_with(resource).await;

    let url = |key: &str| format!("{PRODUCTS}/actions/{key}");
    let (status, body) = app.post(&url("export"), json!({ "ids": [] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "Exported");
    assert_eq!(body["redirect"], "/admin/products");
    assert_eq!(
        body["download"],
        json!({ "name": "a.csv", "data": "aWQKMQo=" })
    );

    let body = app.post(&url("plain"), json!({ "ids": [] })).await.1;
    assert_eq!(body, json!({ "message": "Done", "skipped": [] }));
}

#[tokio::test]
async fn keeps_back_what_cannot_be_used() {
    let resource = products_resource()
        .action(sending("script", || {
            ActionResult::success("Ran").redirect("javascript:alert(1)")
        }))
        .action(sending("huge", || {
            ActionResult::success("Ran").download("a.bin", vec![0; 10 * 1024 * 1024 + 1])
        }));
    let app = app_with(resource).await;
    for key in ["script", "huge"] {
        let url = format!("{PRODUCTS}/actions/{key}");
        let (status, body) = app.post(&url, json!({ "ids": [] })).await;
        assert!(status.is_client_error(), "{key}: {status} {body}");
        assert!(body.get("redirect").is_none(), "{body}");
    }
}

#[tokio::test]
async fn feedback_is_ordered_and_works_with_a_redirect_or_silence() {
    let app = app_with(
        products_resource()
            .action(sending("report", || {
                ActionResult::success("Saved")
                    .info("Checked")
                    .warn("Needs review")
                    .error("Delivery failed")
                    .succeed("Logged")
                    .redirect("/admin/products")
            }))
            .action(sending("quiet", || {
                ActionResult::new()
                    .info("Hidden")
                    .silent()
                    .redirect("/admin/products")
            })),
    )
    .await;
    let run = |key| format!("{PRODUCTS}/actions/{key}");
    let (status, report) = app.post(&run("report"), json!({ "ids": [] })).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(report["message"], "Saved");
    assert_eq!(
        report["feedback"],
        json!([
            { "tone": "success", "message": "Saved" },
            { "tone": "info", "message": "Checked" },
            { "tone": "warning", "message": "Needs review" },
            { "tone": "error", "message": "Delivery failed" },
            { "tone": "success", "message": "Logged" }
        ])
    );
    assert_eq!(report["redirect"], "/admin/products");

    let (status, quiet) = app.post(&run("quiet"), json!({ "ids": [] })).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        quiet,
        json!({ "message": "", "skipped": [], "redirect": "/admin/products" })
    );
}

#[tokio::test]
async fn feedback_action_keeps_mount_validation() {
    let action = CustomAction::with_result("report", "Report", |_| async {
        Ok(ActionResult::new().info("Checked"))
    })
    .visible_on(View::Export);
    let error = ActiveAdmin::new("Demo")
        .open_by_default()
        .resource(categories_resource())
        .resource(products_resource().action(action))
        .mount(Router::new(), &context().await)
        .expect_err("mounted")
        .to_string();
    assert!(
        error.contains("action `report` has no place in an export"),
        "{error}"
    );
}
