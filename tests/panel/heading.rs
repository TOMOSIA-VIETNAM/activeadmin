use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, products, App};

const KEY: &str = "heading_contact_information";
const PRODUCTS: &str = "/admin/api/resources/products";

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
}

#[tokio::test]
async fn headings_are_metadata_and_reject_create_or_update_values() {
    let ctx = support::context().await;
    let changes = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity);
    ctx.db.execute(&changes).await.unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(
                products()
                    .field(Field::heading("Contact information").heading_html(
                        "<strong>Contact information</strong><iframe>Remove</iframe>",
                    ))
                    .field(Field::text("status"))
                    .exportable(),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    let heading = &meta["resources"][0]["fields"][2];
    assert_eq!(heading["key"], KEY);
    assert_eq!(heading["kind"], "heading");
    assert_eq!(heading["label"], "Contact information");
    for flag in ["readonly", "on_index", "on_show", "on_form"] {
        assert_eq!(heading[flag], true, "{heading}");
    }
    let html = heading["heading_html"].as_str().unwrap();
    assert!(html.contains("<strong>Contact information</strong>"));
    assert!(!html.contains("iframe"));

    let (code, created) = app
        .post(PRODUCTS, json!({"name":"One","price":5,"status":"active"}))
        .await;
    assert_eq!(code, StatusCode::CREATED, "{created}");
    assert!(created.get(KEY).is_none());
    let url = format!("{PRODUCTS}/{}", created["id"]);
    for (method, target) in [
        ("POST", PRODUCTS),
        ("PATCH", url.as_str()),
        ("PUT", url.as_str()),
    ] {
        for (locale, expected) in [("en", "Contact information"), ("vi", "tiêu đề")] {
            let (code, error) = app
                .send(
                    method,
                    target,
                    Some("admin"),
                    Some(json!({"name":"Wrong","price":5,"status":"active", (KEY): null})),
                    Some(locale),
                )
                .await;
            assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
            assert!(
                error["errors"][KEY].as_str().unwrap().contains(expected),
                "{error}"
            );
        }
    }

    let (code, updated) = app.patch(&url, json!({"name":"Two"})).await;
    assert_eq!(code, StatusCode::OK, "{updated}");
    assert!(updated.get(KEY).is_none());
    let (code, rows) = app.get(PRODUCTS).await;
    assert_eq!(code, StatusCode::OK, "{rows}");
    assert!(rows["rows"][0].is_object() && rows["rows"][0].get(KEY).is_none());
    let (code, csv) = support::page(&app, &format!("{PRODUCTS}/export")).await;
    assert_eq!(code, StatusCode::OK, "{csv}");
    assert!(
        csv.contains("Two") && !csv.contains("Contact information"),
        "{csv}"
    );
    let (code, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(code, StatusCode::OK, "{history}");
    assert_eq!(history[0]["changes"], json!({"name":["One","Two"]}));
}

#[tokio::test]
async fn invalid_headings_fail_to_mount() {
    let ctx = support::context().await;
    for resource in [
        products().field(Field::heading(" ")),
        products().field(Field::heading("Required").required()),
        products().field(Field::heading("Missing content").heading_html(" ")),
        products().field(Field::text("status").heading_html("<strong>Status</strong>")),
        products()
            .field(Field::heading("Contact information"))
            .mobile_card(&[KEY]),
        products().action(
            CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
                .field(Field::heading("Action heading")),
        ),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(result.is_err(), "{result:?}");
    }
}
