//! Forms filled in a step at a time: each step is checked on its own, and
//! nothing is written until the record is saved.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use activeadmin::{Action, ActiveAdmin, Field, FieldCard, Resource, Rows, Step};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, app_with, categories, categories_resource, context, products, App, PRODUCTS,
};

const BASICS: &str = "/admin/api/resources/products/steps/0";
const PRICING: &str = "/admin/api/resources/products/steps/1";

fn product() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

fn status() -> Field {
    Field::select("status", &[("draft", "Draft"), ("published", "Published")])
}

fn wizard() -> Resource {
    product()
        .step(
            "Basics",
            [
                Field::text("name").unique(),
                Field::belongs_to("category_id", "categories", "name"),
            ],
        )
        .step("Pricing", [Field::number("price"), status()])
}

/// The fields a refusal names.
fn refused(body: &Value) -> Vec<&str> {
    body["errors"]
        .as_object()
        .map(|errors| errors.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

fn item(name: &str) -> Value {
    json!({ "name": name, "price": 5, "status": "draft" })
}

async fn total(app: &App) -> Value {
    app.get(PRODUCTS).await.1["total"].clone()
}

#[tokio::test]
async fn a_step_is_held_to_its_own_fields_and_writes_nothing() {
    let hooked = Arc::new(AtomicUsize::new(0));
    let calls = hooked.clone();
    let app = app_with(wizard().before_save(move |saving| {
        calls.fetch_add(1, Ordering::SeqCst);
        async { Ok(saving) }
    }))
    .await;

    let (status, body) = app.post(BASICS, json!({})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["name"]);

    // Nothing of the next step is asked for yet.
    let (status, body) = app.post(BASICS, json!({ "name": "Mouse" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let (status, body) = app
        .post(PRICING, json!({ "name": "Mouse", "price": "a lot" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused(&body).contains(&"price"), "{body}");
    assert!(refused(&body).contains(&"status"), "{body}");

    let (status, body) = app.post(PRICING, item("Mouse")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    assert_eq!(total(&app).await, 0);
    assert_eq!(hooked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn references_and_unique_values_are_checked_and_saving_checks_again() {
    let app = app_with(wizard()).await;
    let (status, body) = app
        .post(BASICS, json!({ "name": "Mouse", "category_id": 99 }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["category_id"]);

    // A step that passed can be taken before the record is saved.
    let (status, _) = app.post(BASICS, json!({ "name": "Mouse" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let id = app.product("Mouse", 1).await;
    let (status, body) = app.post(BASICS, json!({ "name": "Mouse" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["name"]);
    let (status, _) = app.post(PRODUCTS, item("Mouse")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // A record keeps its own name.
    let url = format!("{BASICS}?record={id}");
    let (status, body) = app.post(&url, item("Mouse")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
}

#[tokio::test]
async fn an_earlier_step_is_checked_again() {
    let app = app_with(wizard()).await;
    let (status, body) = app.post(PRICING, json!({ "price": 1 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused(&body).contains(&"name"), "{body}");
}

#[tokio::test]
async fn a_value_unique_within_a_later_step_waits_for_it() {
    let app = app_with(
        product()
            .step("Basics", [Field::text("name").unique_within("price")])
            .step("Pricing", [Field::number("price"), status()]),
    )
    .await;
    app.product("Mouse", 5).await;
    let (status, body) = app.post(BASICS, json!({ "name": "Mouse" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let (status, body) = app.post(PRICING, item("Mouse")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["name"]);

    // Editing is no different: the price on record may be about to change.
    let id = app.product("Cable", 1).await;
    let edit = format!("?record={id}");
    let (status, body) = app
        .post(&format!("{BASICS}{edit}"), json!({ "name": "Mouse" }))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let (status, body) = app.post(&format!("{PRICING}{edit}"), item("Mouse")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["name"]);
}

#[tokio::test]
async fn record_rules_run_once_the_record_is_whole() {
    let app = app_with(
        product()
            .step("Basics", [Field::text("name")])
            .step("Pricing", [Field::number("price"), status()])
            .validate(|product, errors| {
                // A rule may count on every field having passed.
                if product["price"].as_i64().unwrap() > 10 {
                    errors.add("name", "Too dear for this name");
                }
            }),
    )
    .await;
    let (status, body) = app.post(BASICS, json!({ "name": "Mouse" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let dear = json!({ "name": "Mouse", "price": 20, "status": "draft" });
    let (status, body) = app.post(BASICS, dear.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["name"]);

    let id = app.product("Mouse", 1).await;
    let (status, _) = app.post(&format!("{BASICS}?record={id}"), dear).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn takes_the_permission_the_save_would() {
    let app = app_with(wizard().authorize(|_, pid, action| async move {
        pid == "admin" || action == Action::Read || (pid == "editor" && action == Action::Update)
    }))
    .await;
    let id = app.product("Mouse", 1).await;
    let edit = format!("{BASICS}?record={id}");
    for (user, url, expected) in [
        ("staff", BASICS, StatusCode::FORBIDDEN),
        ("staff", edit.as_str(), StatusCode::FORBIDDEN),
        ("editor", BASICS, StatusCode::FORBIDDEN),
        ("editor", edit.as_str(), StatusCode::NO_CONTENT),
    ] {
        let (status, body) = app.as_user(user, "POST", url, Some(item("New"))).await;
        assert_eq!(status, expected, "{user} {url} {body}");
    }
    assert_eq!(
        app.send("POST", BASICS, None, Some(item("New")), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn keeps_to_the_rows_the_user_reaches() {
    let resource = wizard().rows(|_, pid| async move {
        if pid == "admin" {
            Rows::All
        } else {
            Rows::Where(Condition::all().add(products::Column::Status.eq("draft")))
        }
    });
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource().rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Rows::Where(Condition::all().add(categories::Column::Name.eq("Open")))
            }
        }))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let secret = crate::support::category(&app, "Secret").await;
    let id = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "published" }),
        )
        .await
        .1["id"]
        .clone();

    let url = format!("{BASICS}?record={id}");
    let (status, _) = app
        .as_user("staff", "POST", &url, Some(item("Mouse")))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let chosen = json!({ "name": "New", "category_id": secret });
    let (status, body) = app.as_user("staff", "POST", BASICS, Some(chosen)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["category_id"]);
}

#[tokio::test]
async fn hidden_steps_and_fields_stay_hidden_and_locked_ones_locked() {
    let app = app_with(
        product()
            .step(
                "Basics",
                [
                    Field::text("name").readonly_on_edit(),
                    Field::textarea("description")
                        .visible_if(|_, pid| async move { pid == "admin" }),
                ],
            )
            .step_with(
                Step::new("Pricing")
                    .visible_if(|_, pid| async move { pid == "admin" })
                    .fields([Field::number("price")])
                    .card(FieldCard::new("State").fields([status()])),
            ),
    )
    .await;

    let (_, meta) = app.as_user("staff", "GET", "/admin/api/meta", None).await;
    let products = &meta["resources"][0];
    assert_eq!(products["sections"][0]["step"], true);
    assert_eq!(products["sections"][1], Value::Null);
    let keys: Vec<&str> = products["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["name"]);

    let (status, _) = app.as_user("staff", "POST", PRICING, Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for missing in ["steps/2", "steps/99"] {
        let (status, _) = app.post(&format!("{PRODUCTS}/{missing}"), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    let id = app.product("Mouse", 1).await;
    let url = format!("{BASICS}?record={id}");
    let (status, body) = app.post(&url, json!({ "name": "Renamed" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused(&body), ["name"]);
}

#[tokio::test]
async fn saving_writes_once_and_is_in_the_history() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(wizard())
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    for step in [BASICS, PRICING] {
        let (status, body) = app.post(step, item("Mouse")).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    }
    let id = app.product("Mouse", 1).await;
    assert_eq!(total(&app).await, 1);
    let url = format!("{BASICS}?record={id}");
    let (status, body) = app.post(&url, item("Renamed")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let (_, history) = app.get(&format!("{PRODUCTS}/{id}/history")).await;
    let entries = history
        .as_array()
        .or(history["entries"].as_array())
        .unwrap();
    assert_eq!(entries.len(), 1, "{history}");
}

#[tokio::test]
async fn refuses_steps_that_leave_the_form_in_pieces() {
    let ctx = context().await;
    let steps = || {
        product()
            .step("Basics", [Field::text("name")])
            .step("Pricing", [Field::number("price")])
    };
    for (resource, why) in [
        (
            steps().field(status()),
            "`status` is on the form but in no step",
        ),
        (
            steps().tab("State", [status()]),
            "`status` is on the form but in no step",
        ),
        (
            steps().panel("State", [status()]),
            "`status` is on the form but in no step",
        ),
        (
            steps().field_card(FieldCard::new("State").fields([status()])),
            "`status` is on the form but in no step",
        ),
        (
            steps().sidebar([status()]),
            "`status` is on the form but in no step",
        ),
        (
            steps().step("State", [status().readonly()]),
            "step `State` has no field to show on the form",
        ),
        (
            steps().step("Note", [Field::heading("note")]),
            "step `Note` has no field to show on the form",
        ),
        (
            steps().step_with(Step::new("Empty")),
            "step `Empty` has no field to show on the form",
        ),
        (
            steps().step("Basics", [status()]),
            "`Basics` is added twice",
        ),
        (
            steps()
                .panel("Seen", [Field::datetime("created_at").readonly()])
                .page_header(),
            "`page_header` can't be used with steps",
        ),
        (
            product()
                .step(
                    "Basics",
                    [Field::belongs_to("category_id", "categories", "name")
                        .depends_on(&["status"])
                        .choices_where(|_| async { Condition::all() })],
                )
                .step("State", [status()]),
            "depends on `status`, which is in a later step",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }

    // What the form doesn't draw may stay outside the steps.
    let resource = steps()
        .field(Field::datetime("created_at").readonly())
        .field(Field::textarea("description").hide_on_form());
    let mounted = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx);
    assert!(mounted.is_ok());
}
