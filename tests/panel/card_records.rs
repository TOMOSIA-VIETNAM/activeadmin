//! Dashboard tables and lists through the mounted panel.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Card, CardRow, Density, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{categories_resource, category, context, products, App, PRODUCTS};

const DASHBOARD: &str = "/admin/api/dashboard";

fn resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(
            Field::text("name")
                .format(|value, _| value.as_str().unwrap_or_default().to_uppercase()),
        )
        .field(Field::number("price").visible_if(|_, user| async move { user == "admin" }))
        .field(Field::text("status"))
        .field(Field::textarea("description"))
        .field(Field::belongs_to("category_id", "categories", "name"))
        .default_sort("name")
        .list_where(|| Condition::all().add(products::Column::Name.not_like("Archived%")))
        .rows(|_, user| async move {
            if user == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(products::Column::Status.eq("published"))
                    .into()
            }
        })
        .authorize(|_, user, _| async move { user != "guest" })
}

fn card<'a>(body: &'a Value, key: &str) -> &'a Value {
    body["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["key"] == key)
        .unwrap_or(&Value::Null)
}

async fn app(cards: impl IntoIterator<Item = Card>) -> App {
    let ctx = context().await;
    let mut active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(resource())
        .resource(categories_resource())
        .authorize(|_, _| async { true });
    for card in cards {
        active_admin = active_admin.card(card);
    }
    App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    }
}

async fn create(app: &App, name: &str, status: &str, category: Option<i64>) -> i64 {
    let (status, body) = app.post(PRODUCTS, json!({
        "name": name, "status": status, "price": 10, "category_id": category, "description": "not on this card"
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn list_uses_resource_order_fields_formatting_and_read_rules() {
    let app = app([Card::list(
        "recent",
        "Recent",
        "products",
        &["category_id", "name", "price"],
        2,
    )])
    .await;
    let shelf = category(&app, "Shelf").await;
    for (name, status) in [
        ("Zebra", "published"),
        ("Mouse", "published"),
        ("Archived", "published"),
        ("Apple", "draft"),
    ] {
        create(&app, name, status, Some(shelf)).await;
    }
    let (_, admin) = app.get(DASHBOARD).await;
    let list = &card(&admin, "recent")["data"]["list"];
    assert_eq!(list["fields"], json!(["category_id", "name", "price"]));
    assert_eq!(list["rows"].as_array().unwrap().len(), 2);
    assert_eq!(list["rows"][0]["name"], "Apple");
    assert_eq!(list["rows"][1]["name"], "Mouse");
    assert_eq!(list["rows"][0]["_formatted"]["name"], "APPLE");
    assert_eq!(list["rows"][0]["_labels"]["category_id"], "Shelf");
    assert!(!list.to_string().contains("not on this card"));

    let (_, staff) = app.as_user("staff", "GET", DASHBOARD, None).await;
    let list = &card(&staff, "recent")["data"]["list"];
    assert_eq!(list["fields"], json!(["category_id", "name"]));
    assert_eq!(list["rows"][0]["name"], "Mouse");
    assert_eq!(list["rows"][1]["name"], "Zebra");
    assert!(!list.to_string().contains("price"));
    let id = list["rows"][0]["id"].as_i64().unwrap();
    assert_eq!(
        app.as_user("staff", "GET", &format!("{PRODUCTS}/{id}"), None)
            .await
            .0,
        StatusCode::OK
    );

    let (_, guest) = app.as_user("guest", "GET", DASHBOARD, None).await;
    assert_eq!(guest["cards"], json!([]));
    let (_, meta) = app.as_user("guest", "GET", "/admin/api/meta", None).await;
    assert_eq!(meta["dashboard"], false);
}

#[tokio::test]
async fn table_checks_links_and_keeps_failed_cards_independent() {
    let app = app([
        Card::table(
            "table",
            "Sales",
            &[("product", "Product"), ("total", "Total")],
            |_| async {
                Ok(vec![
                    CardRow::new([json!("Public"), json!(50)]).record(1),
                    CardRow::new([json!("Private draft"), json!(90)]).record(2),
                    CardRow::new([json!("Deleted"), json!(100)]).record(3),
                    CardRow::new([json!("Summary"), json!(false)]),
                ])
            },
        )
        .row_links("products")
        .density(Density::Tight),
        Card::table("empty", "Empty", &[("name", "Name")], |_| async {
            Ok(vec![])
        }),
        Card::table("broken", "Broken", &[("name", "Name")], |_| async {
            Ok(vec![CardRow::new(["one", "too many"])])
        }),
        Card::list("blank", "Blank", "categories", &["name"], 3).empty_message("No categories yet"),
    ])
    .await;
    for (name, status) in [
        ("Public", "published"),
        ("Private draft", "draft"),
        ("Deleted", "published"),
    ] {
        create(&app, name, status, None).await;
    }
    assert_eq!(
        app.delete(&format!("{PRODUCTS}/3")).await.0,
        StatusCode::NO_CONTENT
    );

    for (lang, empty) in [
        ("en", "No records found."),
        ("vi", "Không tìm thấy bản ghi."),
    ] {
        let (status, staff) = app
            .send("GET", DASHBOARD, Some("staff"), None, Some(lang))
            .await;
        assert_eq!(status, StatusCode::OK);
        let table = &card(&staff, "table")["data"]["table"];
        assert_eq!(table["headers"], json!(["Product", "Total"]));
        assert_eq!(table["resource"], "products");
        assert_eq!(table["density"], "tight");
        assert_eq!(
            table["rows"],
            json!([
                { "cells": ["Public", 50], "record": 1 },
                { "cells": ["Summary", false], "record": null }
            ])
        );
        assert_eq!(card(&staff, "empty")["data"]["table"]["empty"], empty);
        assert_eq!(
            card(&staff, "blank")["data"]["list"]["empty"],
            "No categories yet"
        );
        assert!(card(&staff, "broken")["error"].is_string());
        assert!(!staff.to_string().contains("one scalar cell"));
    }
    let (_, guest) = app.as_user("guest", "GET", DASHBOARD, None).await;
    assert!(card(&guest, "table").is_null());
    let (_, admin) = app.get(DASHBOARD).await;
    assert_eq!(
        card(&admin, "table")["data"]["table"]["rows"][1]["record"],
        2
    );
}

#[tokio::test]
async fn dashboard_layout_starts_groups_at_the_first_visible_card() {
    let ctx = context().await;
    let value = |key| Card::value(key, key, |_| async { Ok(5) });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .card(value("overview"))
            .card_divider("Sales")
            .card(value("gross").authorize(|_, pid| async move { pid == "admin" }))
            .card(value("net").size(3, 2).display_header(false))
            .card_divider("Internal")
            .card(value("margin").authorize(|_, pid| async move { pid == "admin" }))
            .card_divider("Support")
            .card(value("tickets"))
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, body) = app.staff("GET", DASHBOARD, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["cards"],
        json!([
            { "key": "overview", "label": "overview", "data": { "value": 5 } },
            { "key": "net", "label": "net", "divider": "Sales", "size": { "cols": 3, "rows": 2 },
              "display_header": false, "data": { "value": 5 } },
            { "key": "tickets", "label": "tickets", "divider": "Support", "data": { "value": 5 } }
        ])
    );
    let (_, admin) = app.get(DASHBOARD).await;
    assert_eq!(card(&admin, "gross")["divider"], "Sales");
    assert!(card(&admin, "net").get("divider").is_none());
    assert_eq!(card(&admin, "margin")["divider"], "Internal");
}

#[tokio::test]
async fn refuses_empty_dividers_and_out_of_range_card_sizes_at_mount() {
    let ctx = context().await;
    let active_admin = || ActiveAdmin::new("Test").open_by_default();
    let card = || Card::value("sales", "Sales", |_| async { Ok(5) });
    for (active_admin, reason) in [
        (active_admin().card(card().size(0, 1)), "`size`"),
        (active_admin().card(card().size(5, 1)), "`size`"),
        (active_admin().card(card().size(1, 0)), "`size`"),
        (active_admin().card(card().size(1, 13)), "`size`"),
        (
            active_admin().card_divider(" ").card(card()),
            "needs a label",
        ),
        (
            active_admin().card(card()).card_divider("Sales"),
            "needs at least one card",
        ),
        (
            active_admin()
                .card_divider("Sales")
                .card_divider("Returns")
                .card(card()),
            "needs at least one card",
        ),
    ] {
        let error = active_admin
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[tokio::test]
async fn refuses_invalid_table_and_list_declarations_at_mount() {
    let ctx = context().await;
    fn table(headers: &[(&str, &str)]) -> Card {
        Card::table("table", "Table", headers, |_| async { Ok(vec![]) })
    }
    for (card, reason) in [
        (table(&[]), "needs at least one header"),
        (
            table(&[("name", "Name"), ("name", "Name")]),
            "needs a unique key",
        ),
        (table(&[("name", " ")]), "needs a label"),
        (
            table(&[("name", "Name")]).row_links("missing"),
            "resource `missing` is not registered",
        ),
        (
            Card::list("list", "List", "products", &["name"], 0),
            "needs a limit",
        ),
        (
            Card::list("list", "List", "products", &[], 2),
            "needs at least one field",
        ),
        (
            Card::list("list", "List", "products", &["name", "name"], 2),
            "names field `name` twice",
        ),
        (
            Card::list("list", "List", "products", &["description"], 2),
            "is not an index field",
        ),
        (
            Card::list("list", "List", "products", &["name"], 2).row_links("products"),
            "only a table card uses `row_links`",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource())
            .resource(categories_resource())
            .card(card)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(reason), "{reason}: {error}");
    }
}
