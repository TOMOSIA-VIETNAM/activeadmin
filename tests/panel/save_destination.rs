use activeadmin::Mount;
use activeadmin::{ActiveAdmin, SaveDestination, View};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories_resource, context, products_resource, App, PRODUCTS};

#[tokio::test]
async fn serializes_distinct_form_destinations_with_an_opt_in_default() {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Form destinations")
            .open_by_default()
            .resource(
                products_resource()
                    .after_save_go_to(View::Index)
                    .after_update_go_to(SaveDestination::Edit),
            )
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, meta) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    let resource = |name| {
        meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == name)
            .unwrap()
    };
    assert_eq!(resource("products")["after_create"], "index");
    assert_eq!(resource("products")["after_update"], "edit");
    assert!(resource("categories")["after_create"].is_null());
    assert!(resource("categories")["after_update"].is_null());

    let (status, row) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(row["id"].is_number());
    let (status, updated) = app
        .patch(
            &format!("{PRODUCTS}/{}", row["id"]),
            json!({ "name": "Trackpad" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Trackpad");
}

#[tokio::test]
async fn exposes_the_host_path_and_show_destination() {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Form destinations")
            .open_by_default()
            .resource(
                categories_resource()
                    .after_create_go_to(SaveDestination::path("/review?tab=recent"))
                    .after_update_go_to(View::Show),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["after_create"],
        json!({ "path": "/review?tab=recent" })
    );
    assert_eq!(meta["resources"][0]["after_update"], "show");
}

#[tokio::test]
async fn mount_refuses_invalid_save_destinations() {
    let ctx = context().await;
    let invalid = [
        SaveDestination::from(View::Export),
        SaveDestination::path(""),
        SaveDestination::path("https://outside.example"),
        SaveDestination::path("//outside.example"),
        SaveDestination::path("/\\outside.example"),
        SaveDestination::path("/admin\n/list"),
        SaveDestination::path("javascript:alert(1)"),
    ];
    for destination in invalid {
        let Err(error) = ActiveAdmin::new("Form destinations")
            .open_by_default()
            .resource(categories_resource().after_update_go_to(destination))
            .mount(Router::new(), &ctx)
        else {
            panic!("mounted an invalid form destination");
        };
        assert!(error.to_string().contains("after_update_go_to"), "{error}");
    }
}
