//! Crate-provided declarations use the panel's normal APIs.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Csp, Field, Menu, MenuTarget, Plugin, Resource};
use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    Router,
};
use serde_json::json;
use tower::ServiceExt;

use crate::support::{categories, context, App};

pub(super) struct Catalog;

impl Plugin for Catalog {
    fn name(&self) -> &str {
        "catalog"
    }

    fn register(&self, active_admin: ActiveAdmin) -> ActiveAdmin {
        active_admin
            .register_field(
                "catalog-badge",
                include_str!("../../examples/badge-plugin/src/badge.js"),
            )
            .register_view_type(
                "catalog-list",
                "Compact list",
                include_str!("../../examples/badge-plugin/src/list.js"),
            )
            .extend_style(include_str!("../../examples/badge-plugin/src/badge.css"))
            .extend_menu(
                Menu::new()
                    .link("Catalog guide", "/guide", MenuTarget::Here)
                    .visible(|_, pid| async move { pid == "admin" }),
            )
    }
}

pub(super) fn with_catalog() -> ActiveAdmin {
    ActiveAdmin::new("Shop")
        .open_by_default()
        .plugin(Catalog)
        .csp(Csp::strict())
        .locales(&["en", "vi"])
        .resource(
            Resource::new::<categories::Entity, categories::ActiveModel>(
                "categories",
                "Categories",
            )
            .title("name")
            .field(
                Field::text("name")
                    .required()
                    .registered_component("catalog-badge"),
            )
            .view_type("catalog-list"),
        )
        .authorize(|_, _| async { true })
}

async fn get(app: &App, path: &str) -> (StatusCode, String, String) {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let mime = parts
        .headers
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .into();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    (
        parts.status,
        mime,
        String::from_utf8(body.to_vec()).unwrap(),
    )
}

#[tokio::test]
async fn plugin_supplies_renderers_menu_and_assets_without_replacing_the_hosts() {
    let ctx = context().await;
    let app = App {
        router: with_catalog()
            .path("/backoffice")
            .style(".example-text-badge {border-radius: 1px}")
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, meta) = app.get("/backoffice/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        meta["resources"][0]["fields"][0]["component"],
        "catalog-badge"
    );
    assert_eq!(
        meta["resources"][0]["custom_views"]["items"][0]["key"],
        "catalog-list"
    );
    assert_eq!(meta["resources"][0]["in_menu"], true);
    assert!(meta.get("menu").is_none());
    assert_eq!(meta["menu_extension"][0]["href"], "/guide");
    assert_eq!(
        app.staff("GET", "/backoffice/api/meta", None).await.1["menu_extension"],
        json!([])
    );

    let (status, _, html) = get(&app, "/backoffice/categories").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("/backoffice/custom.js"));
    assert!(html.contains("/backoffice/custom.css"));
    let (status, mime, script) = get(&app, "/backoffice/custom.js").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mime, "text/javascript; charset=utf-8");
    assert!(script.contains("activeadmin.field(\"catalog-badge\""));
    assert!(script.contains("activeadmin.view(\"catalog-list\""));
    let (status, mime, css) = get(&app, "/backoffice/custom.css").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mime, "text/css; charset=utf-8");
    assert!(css.find("9999px").unwrap() < css.find("1px}").unwrap());

    let path = "/backoffice/api/resources/categories";
    assert_eq!(
        app.post(path, json!({"name": ""})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        app.post(path, json!({"name": "Garden"})).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn plugin_entries_append_to_the_explicit_menu() {
    let app = App {
        router: with_catalog()
            .menu(Menu::new().section("Shop", |section| section.resource("categories")))
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["menu"][0]["items"][0]["resource"], "categories");
    assert_eq!(meta["menu"][1]["label"], "Catalog guide");
    assert!(meta.get("menu_extension").is_none());
}

#[tokio::test]
async fn invalid_plugins_and_missing_registrations_fail_at_boot() {
    struct Invalid;
    impl Plugin for Invalid {
        fn name(&self) -> &str {
            "Invalid Name"
        }
        fn register(&self, active_admin: ActiveAdmin) -> ActiveAdmin {
            active_admin
        }
    }
    let ctx = context().await;
    for (active_admin, expected) in [
        (
            ActiveAdmin::new("Shop").open_by_default().plugin(Invalid),
            "Plugin name Invalid Name",
        ),
        (
            with_catalog().plugin(Catalog).locale("vi"),
            "Plugin catalog được cài nhiều lần",
        ),
        (
            with_catalog().register_field("catalog-badge", "{}"),
            "Registered field catalog-badge",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .register_field("blank", " "),
            "Registered field blank",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .register_view_type("empty", "Empty", "")
                .locale("vi"),
            "Kiểu hiển thị đăng ký empty",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .register_view_type("table", "Table", "{}"),
            "admin view type `table`",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .extend_style("div { color blue; }"),
            "Invalid stylesheet",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .extend_menu(Menu::new().link("Bad", "//outside.test", MenuTarget::Here)),
            "menu",
        ),
        (
            ActiveAdmin::new("Shop")
                .open_by_default()
                .script("window.someOtherScript = true;")
                .resource(
                    Resource::new::<categories::Entity, categories::ActiveModel>(
                        "categories",
                        "Categories",
                    )
                    .field(Field::text("name").registered_component("missing")),
                ),
            "needs the registered component missing",
        ),
    ] {
        let error = active_admin.mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}
