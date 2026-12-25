//! Resource pages under an embed prefix, without the panel chrome.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Csp, Rows};
use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    Router,
};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::json;
use tower::ServiceExt;

use crate::support::{
    admin_changes, categories_resource, context, products, products_resource, App, PRODUCTS,
};

async fn fetch(app: &App, url: &str) -> (StatusCode, axum::http::HeaderMap, String) {
    let request = Request::builder().uri(url).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, String::from_utf8(body.to_vec()).unwrap())
}

async fn panel(active_admin: ActiveAdmin) -> App {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let router = active_admin
        .resource(products_resource())
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, pid| async move { pid == "admin" || pid == "ann" })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

#[tokio::test]
async fn embed_pages_drop_the_frame_denial_and_keep_the_rest_of_the_panel_closed() {
    let app = panel(
        ActiveAdmin::new("Test")
            .open_by_default()
            .embed_route("/embed")
            .embed_ancestors(&["'self'", "https://shop.example"])
            .csp(Csp::strict()),
    )
    .await;

    let (status, headers, page) = fetch(&app, "/admin/embed/products?f.status=draft").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("data-activeadmin-embed=\"embed\""), "{page}");
    assert!(headers.get(header::X_FRAME_OPTIONS).is_none());
    let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(
        policy.contains("frame-ancestors 'self' https://shop.example"),
        "{policy}"
    );
    assert!(!policy.contains("frame-ancestors 'none'"), "{policy}");

    let (status, headers, page) = fetch(&app, "/admin/products").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    assert!(page.contains("data-activeadmin-embed=\"embed\""), "{page}");
}

#[tokio::test]
async fn embed_pages_name_their_ancestors_even_without_a_full_policy() {
    let app = panel(
        ActiveAdmin::new("Test")
            .open_by_default()
            .embed_route("/embed"),
    )
    .await;
    let (_, headers, _) = fetch(&app, "/admin/embed/products").await;
    assert!(headers.get(header::X_FRAME_OPTIONS).is_none());
    assert_eq!(
        headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap(),
        "frame-ancestors 'self'"
    );

    let (_, headers, _) = fetch(&app, "/admin/products").await;
    assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_none());
}

#[tokio::test]
async fn embed_pages_still_require_sign_in_and_the_same_rules() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let drafts = Condition::all().add(products::Column::Status.eq("draft"));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .embed_route("/embed")
        .resource(products_resource().rows(move |_, pid| {
            let drafts = drafts.clone();
            async move {
                if pid == "ann" {
                    Rows::Where(drafts)
                } else {
                    Rows::All
                }
            }
        }))
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, pid| async move { pid == "admin" || pid == "ann" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };

    let request = Request::builder()
        .uri("/admin/api/meta")
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let (status, _, _) = fetch(&app, "/admin/embed/products").await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = app.as_user("staff", "GET", "/admin/api/meta", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    app.product("Draft", 1).await;
    let (status, published) = app
        .post(
            PRODUCTS,
            json!({ "name": "Shown", "price": 2, "status": "published" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{published}");

    let (status, list) = app.as_user("ann", "GET", PRODUCTS, None).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let names: Vec<_> = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Draft"]);

    let id = published["id"].as_i64().unwrap();
    let url = format!("{PRODUCTS}/{id}");
    app.patch(&url, json!({ "price": 3 })).await;
    let (status, entries) = app.get(&format!("{url}/history")).await;
    assert_eq!(status, StatusCode::OK, "{entries}");
    let actions: Vec<_> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["update", "create"]);

    let (status, meta) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK, "{meta}");
    assert_eq!(meta["embed"], "embed");
}

#[tokio::test]
async fn refuses_a_bad_embed_declaration() {
    let ctx = context().await;
    for (active_admin, says) in [
        (
            ActiveAdmin::new("Test").open_by_default().embed_route(""),
            "embed_route",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .embed_route("/embed/products"),
            "embed_route",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .embed_route("/api"),
            "embed_route",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .resource(products_resource())
                .resource(categories_resource())
                .embed_route("/products"),
            "resource",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .embed_ancestors(&["'self'"]),
            "embed_ancestors",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .embed_route("/embed")
                .embed_ancestors(&["*"]),
            "embed_ancestors",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .embed_route("/embed")
                .embed_ancestors(&["https://shop.example;"]),
            "embed_ancestors",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .embed_route("/embed")
                .embed_ancestors(&[]),
            "embed_ancestors",
        ),
    ] {
        let error = active_admin
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains(says), "{error}");
    }
}
