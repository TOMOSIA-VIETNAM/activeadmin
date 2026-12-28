//! Resources nobody wrote a rule for: closed, unless the panel is open by
//! default.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Context, Policy, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::roles::admin_roles;
use crate::support::{categories_resource, context, products_resource, App, CATEGORIES, PRODUCTS};

/// Products as given, and categories that everyone may use.
async fn app(products: Resource, configure: impl FnOnce(ActiveAdmin) -> ActiveAdmin) -> App {
    let active_admin = ActiveAdmin::new("Test")
        .resource(products)
        .resource(categories_resource().authorize(|_, _, _| async { true }))
        .authorize(|_, _| async { true })
        .status_page(|_, _| async { true });
    App {
        router: configure(active_admin)
            .mount(Router::new(), &context().await)
            .unwrap(),
    }
}

fn as_is(active_admin: ActiveAdmin) -> ActiveAdmin {
    active_admin
}

async fn menu(app: &App) -> Vec<String> {
    let (status, meta) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK, "{meta}");
    let resources = meta["resources"].as_array().unwrap();
    resources
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn open_by_default_a_resource_without_a_rule_is_open() {
    let app = app(products_resource(), ActiveAdmin::open_by_default).await;
    assert_eq!(menu(&app).await, ["products", "categories"]);
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_resource_without_a_rule_is_left_out_and_refuses_everything() {
    let app = app(products_resource(), as_is).await;
    assert_eq!(menu(&app).await, ["categories"]);
    let record = format!("{PRODUCTS}/1");
    let input = json!({ "name": "Mouse", "price": 1, "status": "draft" });
    for (method, url, body) in [
        ("GET", PRODUCTS, None),
        ("GET", record.as_str(), None),
        ("POST", PRODUCTS, Some(input.clone())),
        ("PATCH", record.as_str(), Some(input.clone())),
        ("DELETE", record.as_str(), None),
    ] {
        let (status, answer) = app.send(method, url, Some("admin"), body, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {url}: {answer}");
    }
    assert_eq!(app.get(CATEGORIES).await.0, StatusCode::OK);
    let (_, found) = app.get("/admin/api/search?q=a").await;
    assert!(!found.to_string().contains("products"), "{found}");
}

#[tokio::test]
async fn a_rule_opens_it_as_far_as_the_rule_says() {
    let products = products_resource().authorize(|_, pid, _| async move { pid == "admin" });
    let app = app(products, as_is).await;
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
    assert_eq!(
        app.staff("GET", PRODUCTS, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn rules_about_rows_or_records_are_not_a_rule_about_who() {
    for products in [
        products_resource().rows(|_, _| async { Rows::All }),
        products_resource().authorize_record(|_, _, _, _| async { true }),
    ] {
        let app = app(products, as_is).await;
        assert_eq!(app.get(PRODUCTS).await.0, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn the_status_page_says_what_is_open_or_closed() {
    let warnings = |app: App| async move {
        let (status, page) = app.get("/admin/api/status").await;
        assert_eq!(status, StatusCode::OK, "{page}");
        page["warnings"].to_string()
    };
    let open = warnings(app(products_resource(), ActiveAdmin::open_by_default).await).await;
    assert!(
        open.contains("for lack of an authorize rule: Products"),
        "{open}"
    );
    let closed = warnings(app(products_resource(), as_is).await).await;
    assert!(closed.contains("have no authorize rule: 1"), "{closed}");
    let ruled = products_resource().authorize(|_, _, _| async { true });
    let fine = warnings(app(ruled, as_is).await).await;
    assert!(!fine.contains("authorize rule"), "{fine}");
}

#[tokio::test]
async fn a_policy_is_a_rule() {
    struct Readers;
    impl Policy for Readers {
        async fn allows(&self, _: &Context, _: &str, action: Action) -> bool {
            action == Action::Read
        }
    }
    let app = app(products_resource().policy(Readers), as_is).await;
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
}

#[tokio::test]
async fn roles_decide_whether_or_not_it_is_open_by_default() {
    for configure in [as_is, ActiveAdmin::open_by_default] {
        let ctx = context().await;
        ctx.db
            .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_roles::Entity))
            .await
            .unwrap();
        let active_admin = ActiveAdmin::new("Test")
            .resource(products_resource())
            .resource(categories_resource())
            .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
            .authorize(|_, _| async { true });
        let router = configure(active_admin).mount(Router::new(), &ctx).unwrap();
        let app = App { router };
        let admins = json!({ "name": "Admins", "superadmin": true, "members": ["admin"] });
        let (status, made) = app.post("/admin/api/roles", admins).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
        assert_eq!(
            app.staff("GET", PRODUCTS, None).await.0,
            StatusCode::FORBIDDEN
        );
    }
}
