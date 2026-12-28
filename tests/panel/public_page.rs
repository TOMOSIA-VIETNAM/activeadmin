use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories, categories_resource, context, App, CATEGORIES};

#[tokio::test]
async fn exposes_descriptions_and_builds_links_from_visible_record_fields() {
    let category =
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
            .field(Field::text("name").visible_if(|_, pid| async move { pid == "admin" }))
            .description("Browse the catalog")
            .public_url(|record| match record["name"].as_str()? {
                "Tools" => Some("/catalog/tools?sort=name#items".to_string()),
                _ => Some("//example.org".to_string()),
            });
    let app = App {
        router: ActiveAdmin::new("Public pages")
            .open_by_default()
            .resource(category)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    assert_eq!(
        app.get("/admin/api/meta").await.1["resources"][0]["description"],
        "Browse the catalog"
    );
    let (status, row) = app.post(CATEGORIES, json!({ "name": "Tools" })).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(row.get("_public_url").is_none());
    let path = format!("{CATEGORIES}/{}", row["id"]);
    assert_eq!(
        app.get(&path).await.1["_public_url"],
        "/catalog/tools?sort=name#items"
    );
    assert!(app
        .staff("GET", &path, None)
        .await
        .1
        .get("_public_url")
        .is_none());
    assert!(app.get(CATEGORIES).await.1["rows"][0]
        .get("_public_url")
        .is_none());
    assert_eq!(
        app.patch(&path, json!({ "name": "Other" })).await.0,
        StatusCode::OK
    );
    assert!(app.get(&path).await.1.get("_public_url").is_none());
}

#[tokio::test]
async fn checks_static_declarations_at_mount() {
    let ctx = context().await;
    for resource in [
        categories_resource().description(" "),
        categories_resource().public_path("//example.org"),
        categories_resource().public_path("/\\example.org"),
        categories_resource().public_path("https://"),
        categories_resource().public_path("javascript:alert(1)"),
    ] {
        let Err(error) = ActiveAdmin::new("Public pages")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
        else {
            panic!("mounted invalid declaration");
        };
        let message = error.to_string();
        assert!(
            message.contains("description") || message.contains("public_path"),
            "{message}"
        );
    }
    let app = App {
        router: ActiveAdmin::new("Public pages")
            .open_by_default()
            .resource(categories_resource().public_path("https://example.org/catalog"))
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, row) = app.post(CATEGORIES, json!({ "name": "Tools" })).await;
    assert_eq!(
        app.get(&format!("{CATEGORIES}/{}", row["id"])).await.1["_public_url"],
        "https://example.org/catalog"
    );
}
