use activeadmin::Mount;
use activeadmin::{ActiveAdmin, AssocAction, Field, Nested, Resource};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{
    categories_resource, context, products, products_resource, App, CATEGORIES, PRODUCTS,
};

fn allows(pid: &str, action: AssocAction) -> bool {
    !matches!(
        (pid, action),
        ("blind", _)
            | ("no_view", AssocAction::View)
            | ("no_create", AssocAction::Create)
            | ("no_attach", AssocAction::Attach)
            | ("no_detach", AssocAction::Detach)
            | ("no_destroy", AssocAction::Destroy)
    )
}

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            categories_resource()
                .title("name")
                .has_many_attachable("products", "category_id")
                .nested(Nested::on_form().limit(5))
                .authorize_association(|_, pid, action| async move { allows(&pid, action) }),
        )
        .resource(products_resource().title("name"))
        .authorize(|_, _| async { true })
}

fn open() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            categories_resource()
                .has_many("products", "category_id")
                .authorize_association(|_, _, _| async { true }),
        )
        .resource(products_resource())
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    App {
        router: active_admin()
            .mount(Router::new(), &context().await)
            .unwrap(),
    }
}

fn categories_meta(meta: &Value) -> &Value {
    meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["name"] == "categories")
        .unwrap()
}

fn child(name: &str) -> Value {
    json!({ "values": { "name": name, "price": 1, "status": "draft" } })
}

#[tokio::test]
async fn authorize_association_must_follow_an_association() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().authorize_association(|_, _, _| async { true }))
        .authorize(|_, _| async { true });
    let error = active_admin
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("authorize_association must follow a has_many or has_one"),
        "{error}"
    );
}

#[tokio::test]
async fn a_refused_view_is_a_missing_association() {
    let app = app().await;
    let (code, meta) = app.as_user("blind", "GET", "/admin/api/meta", None).await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    assert_eq!(categories_meta(&meta)["has_many"], json!([]));

    let (_, parent) = app.post(CATEGORIES, json!({"name": "Tools"})).await;
    let related = format!(
        "{CATEGORIES}/{}/has_many/products/category_id",
        parent["id"]
    );
    let (code, _) = app.as_user("no_view", "GET", &related, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = app
        .as_user("no_view", "PUT", &format!("{related}/members/1"), None)
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);

    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    assert_eq!(
        categories_meta(&meta)["has_many"][0]["can"],
        json!({"create": true, "attach": true, "detach": true, "destroy": true})
    );
}

#[tokio::test]
async fn attach_and_detach_follow_the_association_rule() {
    let app = app().await;
    let (_, parent) = app.post(CATEGORIES, json!({"name": "Tools"})).await;
    let product = app.product("Mouse", 5).await;
    let related = format!(
        "{CATEGORIES}/{}/has_many/products/category_id",
        parent["id"]
    );
    let member = format!("{related}/members/{product}");

    let (code, meta) = app
        .as_user("no_attach", "GET", "/admin/api/meta", None)
        .await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    assert_eq!(
        categories_meta(&meta)["has_many"][0]["can"],
        json!({"create": true, "attach": false, "detach": true, "destroy": true})
    );
    let (code, error) = app.as_user("no_attach", "PUT", &member, None).await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{error}");
    let (code, error) = app
        .as_user("no_attach", "GET", &format!("{related}/options"), None)
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{error}");

    let (code, error) = app.send("PUT", &member, Some("admin"), None, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{error}");
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{product}")).await.1["category_id"],
        parent["id"]
    );

    let (_, meta) = app
        .as_user("no_detach", "GET", "/admin/api/meta", None)
        .await;
    assert_eq!(
        categories_meta(&meta)["has_many"][0]["can"]["detach"],
        false
    );
    let (code, error) = app.as_user("no_detach", "DELETE", &member, None).await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{error}");
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{product}")).await.1["category_id"],
        parent["id"]
    );
}

#[tokio::test]
async fn create_and_destroy_narrow_the_panel_without_taking_the_childs_pages() {
    let app = app().await;
    let (code, meta) = app
        .as_user("no_create", "GET", "/admin/api/meta", None)
        .await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    assert_eq!(
        categories_meta(&meta)["has_many"][0]["can"]["create"],
        false
    );

    let body = json!({"name": "Order", "_nested": [{
        "resource": "products",
        "key": "category_id",
        "rows": [child("Nested")]
    }]});
    let (code, error) = app
        .as_user("no_create", "POST", CATEGORIES, Some(body.clone()))
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{error}");
    let (code, made) = app
        .as_user(
            "no_create",
            "POST",
            PRODUCTS,
            Some(json!({"name": "Direct", "price": 1, "status": "draft"})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{made}");

    let (code, parent) = app.post(CATEGORIES, body).await;
    assert_eq!(code, StatusCode::CREATED, "{parent}");
    let parent_url = format!("{CATEGORIES}/{}", parent["id"]);
    let (code, children) = app
        .get(&format!(
            "{parent_url}/has_many/products/category_id/nested"
        ))
        .await;
    assert_eq!(code, StatusCode::OK, "{children}");
    let id = children["rows"][0]["id"].clone();
    let removal = json!({"name": "Order", "_nested": [{
        "resource": "products",
        "key": "category_id",
        "rows": [{ "id": id, "delete": true }]
    }]});
    let (code, error) = app
        .as_user("no_destroy", "PUT", &parent_url, Some(removal))
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{error}");
    assert_eq!(app.get(&format!("{PRODUCTS}/{id}")).await.0, StatusCode::OK);

    let (code, _) = app
        .as_user("no_destroy", "DELETE", &format!("{PRODUCTS}/{id}"), None)
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn an_association_rule_cannot_grant_attach() {
    let ctx = context().await;
    let app = App {
        router: open().mount(Router::new(), &ctx).unwrap(),
    };
    let (_, parent) = app.post(CATEGORIES, json!({"name": "Tools"})).await;
    let product = app.product("Mouse", 5).await;
    let member = format!(
        "{CATEGORIES}/{}/has_many/products/category_id/members/{product}",
        parent["id"]
    );
    let (code, _) = app.send("PUT", &member, Some("admin"), None, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (_, meta) = app.get("/admin/api/meta").await;
    let association = &categories_meta(&meta)["has_many"][0];
    assert!(association.get("attachable").is_none());
    assert_eq!(association["can"]["attach"], true);
}

#[tokio::test]
async fn a_has_one_panel_uses_the_same_rule() {
    let ctx = context().await;
    let parent = categories_resource()
        .has_one("products", "category_id")
        .authorize_association(|_, pid, action| async move {
            pid != "blind" && (pid != "no_create" || action != AssocAction::Create)
        });
    let child = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("ready"))
        .field(Field::belongs_to("category_id", "categories", "name").unique());
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(parent)
            .resource(child)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, category) = app.post(CATEGORIES, json!({"name": "Devices"})).await;
    let url = format!(
        "{CATEGORIES}/{}/has_one/products/category_id",
        category["id"]
    );
    let (code, _) = app.as_user("blind", "GET", &url, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (_, hidden) = app.as_user("blind", "GET", "/admin/api/meta", None).await;
    assert_eq!(categories_meta(&hidden)["has_one"], json!([]));

    let (code, empty) = app.as_user("no_create", "GET", &url, None).await;
    assert_eq!(code, StatusCode::OK, "{empty}");
    assert_eq!(empty["can_create"], false);
    let (code, open) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{open}");
    assert_eq!(open["can_create"], true);
}
