use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;
use stationmaster::{Action, Field, Resource, Station};

use crate::support::{self, categories, categories_resource, products, App, CATEGORIES, PRODUCTS};

pub fn owner() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("ready"))
        .field(
            Field::belongs_to("category_id", "categories", "name")
                .can_create()
                .choices_where(|_| async {
                    Condition::all().add(categories::Column::Name.ne("Unavailable"))
                })
                .editable_if(|_, pid| async move { pid != "read_only" }),
        )
}

pub fn target() -> Resource {
    categories_resource()
        .authorize(|_, pid, action| async move { action != Action::Create || pid != "no_create" })
}

#[tokio::test]
async fn quick_create_requires_permissions_and_returns_only_offered_new_records() {
    let ctx = support::context().await;
    let app = App {
        router: Station::new("Test")
            .locales(&["en", "vi"])
            .resource(owner())
            .resource(target())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    for pid in ["admin", "no_create", "read_only"] {
        let (code, meta) = app
            .send("GET", "/admin/api/meta", Some(pid), None, None)
            .await;
        assert_eq!(code, StatusCode::OK, "{meta}");
        let field = &meta["resources"][0]["fields"][3];
        assert_eq!(field["can_create"] == true, pid == "admin", "{field}");
    }
    let (code, _) = app
        .send(
            "POST",
            CATEGORIES,
            Some("no_create"),
            Some(json!({"name":"Denied"})),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, good) = app.post(CATEGORIES, json!({"name":"Available"})).await;
    assert_eq!(code, StatusCode::CREATED, "{good}");
    let (code, bad) = app.post(CATEGORIES, json!({"name":"Unavailable"})).await;
    assert_eq!(code, StatusCode::CREATED, "{bad}");
    let (code, selected) = app
        .get(&format!(
            "{PRODUCTS}/options/category_id?created={}",
            good["id"]
        ))
        .await;
    assert_eq!(code, StatusCode::OK, "{selected}");
    assert_eq!(selected, json!([{"id":good["id"],"label":"Available"}]));
    let (code, rejected) = app
        .get(&format!(
            "{PRODUCTS}/options/category_id?created={}",
            bad["id"]
        ))
        .await;
    assert_eq!(code, StatusCode::OK, "{rejected}");
    assert_eq!(rejected, json!([]));
    let (code, saved) = app
        .post(
            PRODUCTS,
            json!({"name":"Product","price":5,"category_id":good["id"]}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{saved}");
    assert_eq!(saved["category_id"], good["id"]);
}

#[tokio::test]
async fn mount_refuses_quick_create_outside_an_editable_belongs_to_form() {
    let ctx = support::context().await;
    for field in [
        Field::text("name").can_create(),
        Field::belongs_to("category_id", "categories", "name")
            .readonly()
            .can_create(),
        Field::belongs_to("category_id", "categories", "name")
            .hide_on_form()
            .can_create(),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(field);
        assert!(Station::new("Test")
            .resource(resource)
            .resource(target())
            .mount(Router::new(), &ctx)
            .is_err());
    }
}
