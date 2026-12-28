use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{self, categories, products, App, CATEGORIES, PRODUCTS};

pub fn parent() -> Resource {
    Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
        .field(Field::text("name"))
        .has_one("products", "category_id")
        .rows(|_, pid| async move {
            if pid == "no_parent" {
                Rows::None
            } else {
                Rows::All
            }
        })
}

pub fn child() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Product")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("ready"))
        .field(
            Field::belongs_to("category_id", "categories", "name")
                .unique()
                .visible_if(|_, pid| async move { pid != "no_key" }),
        )
        .authorize(|_, pid, action| async move {
            pid != "no_child" && (pid != "reader" || action == Action::Read)
        })
        .rows(|_, pid| async move {
            if pid == "limited" {
                Rows::None
            } else {
                Rows::All
            }
        })
}

#[tokio::test]
async fn singular_panels_show_the_child_and_offer_creation_only_for_an_empty_link() {
    let ctx = support::context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(parent())
            .resource(child())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, category) = app.post(CATEGORIES, json!({"name":"Devices"})).await;
    let id = &category["id"];
    let url = format!("{CATEGORIES}/{id}/has_one/products/category_id");
    let (code, empty) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{empty}");
    assert_eq!(empty, json!({"record":null,"can_create":true}));
    let (_, reader) = app.send("GET", &url, Some("reader"), None, None).await;
    assert_eq!(reader, json!({"record":null,"can_create":false}));

    let (code, child) = app
        .post(
            PRODUCTS,
            json!({"name":"Laptop","price":99,"category_id":id}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{child}");
    let (code, shown) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{shown}");
    assert_eq!(shown["record"]["name"], "Laptop");
    assert_eq!(shown["can_create"], false);
    let (code, duplicate) = app
        .post(
            PRODUCTS,
            json!({"name":"Other","price":20,"category_id":id}),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{duplicate}");
    assert!(duplicate["errors"]["category_id"].is_string());

    for pid in ["no_parent", "no_child", "no_key"] {
        let (code, _) = app.send("GET", &url, Some(pid), None, None).await;
        assert!(
            matches!(code, StatusCode::NOT_FOUND | StatusCode::FORBIDDEN),
            "{pid}: {code}"
        );
    }
    let (code, limited) = app.send("GET", &url, Some("limited"), None, None).await;
    assert_eq!(code, StatusCode::OK, "{limited}");
    assert_eq!(limited, json!({"record":null,"can_create":false}));
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["has_one"][0],
        json!({"resource":"products","key":"category_id"})
    );
}

#[tokio::test]
async fn invalid_has_one_declarations_fail_at_mount() {
    let ctx = support::context().await;
    for resource in [
        parent().has_one("products", "category_id"),
        parent().has_one("products", "unknown"),
        parent().has_many("products", "category_id"),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(child())
            .mount(Router::new(), &ctx);
        assert!(result.is_err(), "{result:?}");
    }
    let nonunique =
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::belongs_to("category_id", "categories", "name"));
    assert!(ActiveAdmin::new("Test")
        .open_by_default()
        .resource(parent())
        .resource(nonunique)
        .mount(Router::new(), &ctx)
        .is_err());
}
