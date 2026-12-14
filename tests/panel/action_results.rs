//! Actions that hand over a file or send the user to a page.

use axum::http::StatusCode;
use serde_json::json;
use stationmaster::{ActionResult, CustomAction};

use crate::support::{app_with, products_resource, PRODUCTS};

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
