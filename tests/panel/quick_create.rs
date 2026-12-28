use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, AssocAction, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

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

#[tokio::test]
async fn related_creation_uses_the_normal_writer_and_reloads_the_parent_list() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(owner())
            .resource(
                target()
                    .has_many("products", "category_id")
                    .authorize_association(|_, pid, action| async move {
                        pid != "staff" || action != AssocAction::Create
                    }),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &support::context().await)
            .unwrap(),
    };
    for (pid, locale, title, allowed) in [
        (
            "admin",
            "en",
            "New record in %{resource} for %{parent}",
            true,
        ),
        ("staff", "vi", "Tạo %{resource} cho %{parent}", false),
    ] {
        let (_, meta) = app
            .send("GET", "/admin/api/meta", Some(pid), None, None)
            .await;
        let parent = meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["name"] == "categories")
            .unwrap();
        assert_eq!(parent["has_many"][0]["can"]["create"], allowed);
        let (_, catalog) = app
            .send("GET", "/admin/api/locale", None, None, Some(locale))
            .await;
        assert_eq!(catalog["messages"]["quick_create.related_title"], title);
    }

    let (status, parent) = app.post(CATEGORIES, json!({"name":"Accessories"})).await;
    assert_eq!(status, StatusCode::CREATED, "{parent}");
    let list_url = format!(
        "{CATEGORIES}/{}/has_many/products/category_id",
        parent["id"]
    );
    let (_, empty) = app.get(&list_url).await;
    assert_eq!(empty["rows"], json!([]));

    let (status, invalid) = app
        .post(PRODUCTS, json!({"category_id":parent["id"]}))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
    let (status, row) = app
        .post(
            PRODUCTS,
            json!({"name":"Mouse", "price":5, "category_id":parent["id"]}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["category_id"], parent["id"]);
    let (status, list) = app.get(&list_url).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["rows"][0]["id"], row["id"]);
}

pub fn target() -> Resource {
    categories_resource()
        .authorize(|_, pid, action| async move { action != Action::Create || pid != "no_create" })
}

#[tokio::test]
async fn quick_create_requires_permissions_and_returns_only_offered_new_records() {
    let ctx = support::context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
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
        assert!(ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(target())
            .mount(Router::new(), &ctx)
            .is_err());
    }
}
