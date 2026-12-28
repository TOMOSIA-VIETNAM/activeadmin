//! A value shown as a state.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, csv, products, PRODUCTS};

/// Products whose `status` column is the state of a job.
fn jobs() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable())
        .field(Field::number("price"))
        .field(
            Field::status("status")
                .neutral(&["queued"])
                .loading(&["in_progress"])
                .success(&["done"])
                .failed(&["error", "timeout"])
                .filterable(),
        )
}

fn job(name: &str, status: &str) -> serde_json::Value {
    json!({ "name": name, "price": 1, "status": status })
}

#[tokio::test]
async fn tells_the_interface_each_values_state() {
    let app = app_with(jobs()).await;
    let meta = app.get("/admin/api/meta").await.1;
    let field = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "status")
        .unwrap()
        .clone();
    assert_eq!(field["kind"], "status", "{field}");
    assert_eq!(
        field["states"],
        json!({
            "queued": "neutral",
            "in_progress": "loading",
            "done": "success",
            "error": "failed",
            "timeout": "failed",
        }),
    );
    let labels: Vec<&str> = field["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["Queued", "In progress", "Done", "Error", "Timeout"]
    );
}

#[tokio::test]
async fn takes_only_the_values_it_names() {
    let app = app_with(jobs()).await;
    let (status, body) = app.post(PRODUCTS, job("a", "in_progress")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["status"], "in_progress");

    for wrong in [json!("finished"), json!("In progress"), json!(""), json!(3)] {
        let (status, body) = app
            .post(
                PRODUCTS,
                json!({ "name": "b", "price": 1, "status": wrong }),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}: {body}");
        assert!(body["errors"]["status"].is_string(), "{body}");
    }
    let (status, body) = app
        .patch(&format!("{PRODUCTS}/1"), json!({ "status": "finished" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, body) = app
        .patch(&format!("{PRODUCTS}/1"), json!({ "status": "error" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn is_filtered_and_exported_by_what_it_reads_as() {
    let resource = jobs().exportable();
    let app = app_with(resource).await;
    for (name, status) in [("a", "done"), ("b", "timeout"), ("c", "in_progress")] {
        let (code, body) = app.post(PRODUCTS, job(name, status)).await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
    }
    let (_, list) = app.get(&format!("{PRODUCTS}?f.status=timeout")).await;
    let names: Vec<&str> = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["b"]);
    let (code, _) = app.get(&format!("{PRODUCTS}?f.status=finished")).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);

    let (code, text) = csv(&app, "").await;
    assert_eq!(code, StatusCode::OK);
    assert!(text.contains("In progress"), "{text}");
    assert!(text.contains("Timeout"), "{text}");
    assert!(!text.contains("in_progress"), "{text}");
}

#[tokio::test]
async fn refuses_a_status_that_makes_no_sense() {
    let ctx = context().await;
    let with = |field: Field| {
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name"))
            .field(field)
    };
    for (field, said) in [
        (Field::status("status"), "needs values"),
        (
            Field::status("status").success(&["a"]).failed(&["a"]),
            "more than once",
        ),
        (Field::status("status").neutral(&[" "]), "can't be blank"),
        (Field::status("price").success(&["1"]), "a text column"),
        (Field::text("status").loading(&["a"]), "are for a `status`"),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(with(field))
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
