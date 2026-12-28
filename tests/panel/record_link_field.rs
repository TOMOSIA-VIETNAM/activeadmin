use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    self, admin_changes, categories_resource, products, App, CATEGORIES, PRODUCTS,
};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("active"))
        .field(Field::number("category_id").hide_on_index().hide_on_show())
        .exportable()
}

#[tokio::test]
async fn computed_record_link_names_only_reachable_targets_and_exports_titles() {
    let ctx = support::context().await;
    let changes = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity);
    ctx.db.execute(&changes).await.unwrap();
    let categories = categories_resource()
        .title("name")
        .authorize(|_, pid, _| async move { pid != "hidden" })
        .rows(|_, pid| async move {
            if pid == "limited" {
                Rows::None
            } else {
                Rows::All
            }
        });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(categories)
            .resource(
                products().field(
                    Field::record_link("category", "categories", |row| row["category_id"].clone())
                        .open_in_new_tab(),
                ),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (code, category) = app.post(CATEGORIES, json!({"name":"Accessories"})).await;
    assert_eq!(code, StatusCode::CREATED, "{category}");
    let (code, product) = app
        .post(
            PRODUCTS,
            json!({"name":"One","price":5,"category_id":category["id"]}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{product}");
    assert_eq!(product["category"], category["id"]);
    let url = format!("{PRODUCTS}/{}", product["id"]);
    let (code, shown) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{shown}");
    assert_eq!(shown["_labels"]["category"], "Accessories");
    let (_, list) = app.get(PRODUCTS).await;
    assert_eq!(list["rows"][0]["category"], category["id"]);

    for pid in ["hidden", "limited"] {
        let (code, row) = app.send("GET", &url, Some(pid), None, None).await;
        assert_eq!(code, StatusCode::OK, "{row}");
        assert!(
            row["category"].is_null() && row["_labels"]["category"].is_null(),
            "{row}"
        );
    }
    let (code, csv) = support::page(&app, &format!("{PRODUCTS}/export")).await;
    assert_eq!(code, StatusCode::OK, "{csv}");
    assert!(csv.contains("Accessories"), "{csv}");

    for (method, target) in [
        ("POST", PRODUCTS),
        ("PATCH", url.as_str()),
        ("PUT", url.as_str()),
    ] {
        let (code, error) = app
            .send(
                method,
                target,
                Some("admin"),
                Some(json!({"category":null})),
                Some("vi"),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"]["category"]
            .as_str()
            .unwrap()
            .contains("liên kết"));
    }
    let (code, saved) = app
        .patch(&url, json!({"name":"Changed","category_id":999}))
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert!(saved["category"].is_null(), "{saved}");
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(history[0]["changes"]["name"], json!(["One", "Changed"]));
    assert!(history[0]["changes"].get("category").is_none());
    assert_eq!(
        app.get(&format!("{PRODUCTS}/options/category")).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn invalid_record_link_declarations_fail_at_mount() {
    let ctx = support::context().await;
    for field in [
        Field::record_link("bad", "missing", |_| json!(1)),
        Field::record_link("id", "categories", |_| json!(1)),
        Field::record_link("bad", "categories", |_| json!(1)).sortable(),
        Field::text("description").open_in_new_tab(),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products().field(field))
            .resource(categories_resource())
            .mount(Router::new(), &ctx);
        assert!(result.is_err(), "{result:?}");
    }
}
