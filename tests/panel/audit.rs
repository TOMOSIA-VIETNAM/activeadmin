//! The audit log, and taking back an edit from it.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Change, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, categories_resource, context, documents, products_resource, App, DOCUMENTS,
    PRODUCTS,
};

const LOG: &str = "/admin/api/history";

async fn app(resource: Resource, configure: impl FnOnce(ActiveAdmin) -> ActiveAdmin) -> App {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true });
    App {
        router: configure(active_admin).mount(Router::new(), &ctx).unwrap(),
    }
}

fn open(active_admin: ActiveAdmin) -> ActiveAdmin {
    active_admin.audit_log(|_, _| async { true })
}

async fn log(app: &App, query: &str) -> Value {
    let (status, body) = app.get(&format!("{LOG}{query}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn actions(page: &Value) -> Vec<&str> {
    let entries = page["entries"].as_array().unwrap();
    entries
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect()
}

/// A product whose price went from 1 to 2, and the url of that edit.
async fn edited(app: &App) -> (String, String) {
    let id = app.product("Mouse", 1).await;
    let url = format!("{PRODUCTS}/{id}");
    let (status, body) = app.patch(&url, json!({ "price": 2 })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let entries = app.get(&format!("{url}/history")).await.1;
    let undo = format!("{url}/history/{}/revert", entries[0]["id"]);
    (url, undo)
}

#[tokio::test]
async fn is_closed_until_the_app_opens_it() {
    let closed = app(products_resource(), |active_admin| active_admin).await;
    assert_eq!(closed.get(LOG).await.0, StatusCode::NOT_FOUND);
    assert_eq!(closed.get("/admin/api/meta").await.1["audit_log"], false);

    let some = app(products_resource(), |active_admin| {
        active_admin.audit_log(|_, pid| async move { pid == "admin" })
    })
    .await;
    assert_eq!(some.get(LOG).await.0, StatusCode::OK);
    assert_eq!(some.staff("GET", LOG, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lists_every_resource_and_filters() {
    let app = app(products_resource(), open).await;
    edited(&app).await;
    app.post("/admin/api/resources/categories", json!({ "name": "Red" }))
        .await;

    let all = log(&app, "").await;
    assert_eq!(actions(&all), ["create", "update", "create"]);
    assert_eq!(all["entries"][0]["resource"], "categories");
    assert_eq!(all["entries"][1]["changes"], json!({ "price": [1, 2] }));
    assert_eq!(all["entries"][1]["revertible"], true);
    assert_eq!(all["next"], Value::Null);

    assert_eq!(
        actions(&log(&app, "?resource=products").await),
        ["update", "create"]
    );
    assert_eq!(actions(&log(&app, "?action=update").await), ["update"]);
    assert_eq!(actions(&log(&app, "?user=admin").await).len(), 3);
    assert!(actions(&log(&app, "?user=nobody").await).is_empty());
    assert!(actions(&log(&app, "?to=2000-01-01").await).is_empty());
    assert_eq!(actions(&log(&app, "?from=2000-01-01").await).len(), 3);
}

#[tokio::test]
async fn pages_without_repeating_or_skipping() {
    let app = app(products_resource(), open).await;
    for n in 0..30 {
        app.product(&format!("P{n}"), 1).await;
    }
    let first = log(&app, "").await;
    let rest = log(&app, &format!("?before={}", first["next"])).await;
    let ids: Vec<i64> = [&first, &rest]
        .into_iter()
        .flat_map(|page| page["entries"].as_array().unwrap())
        .map(|e| e["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, (1..=30).rev().collect::<Vec<_>>());
    assert_eq!(rest["next"], Value::Null);
}

#[tokio::test]
async fn says_nothing_about_resources_or_rows_the_viewer_cannot_read() {
    let resource = products_resource()
        .authorize(|_, pid, _| async move { pid != "stranger" })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Rows::None
            }
        });
    let app = app(resource, open).await;
    edited(&app).await;
    assert_eq!(actions(&log(&app, "").await), ["update", "create"]);
    let (status, theirs) = app.staff("GET", LOG, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(theirs["entries"], json!([]), "{theirs}");
}

#[tokio::test]
async fn a_record_rule_hides_the_events_of_records_it_refuses_and_of_deleted_ones() {
    let resource = products_resource().authorize_record(|_, _, action, record| async move {
        action != Action::Read || record["name"] != "Secret"
    });
    let app = app(resource, open).await;
    app.product("Secret", 1).await;
    let id = app.product("Plain", 1).await;
    assert_eq!(log(&app, "").await["entries"].as_array().unwrap().len(), 1);
    app.delete(&format!("{PRODUCTS}/{id}")).await;
    assert_eq!(log(&app, "").await["entries"], json!([]));
}

#[tokio::test]
async fn what_a_deleted_record_held_is_kept_only_when_asked_for() {
    for keep in [false, true] {
        let app = app(products_resource(), |active_admin| {
            let active_admin = open(active_admin);
            if keep {
                active_admin.keep_deleted_values()
            } else {
                active_admin
            }
        })
        .await;
        let id = app.product("Mouse", 7).await;
        app.delete(&format!("{PRODUCTS}/{id}")).await;
        let page = log(&app, "?action=delete").await;
        let entry = &page["entries"][0];
        assert_eq!(entry["exists"], false);
        if keep {
            assert_eq!(entry["changes"]["name"], json!(["Mouse", null]));
            assert_eq!(entry["changes"]["price"], json!([7, null]));
        } else {
            assert_eq!(entry["changes"], json!({}));
        }
    }
}

#[tokio::test]
async fn a_deleted_password_is_not_kept() {
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(Field::password("attachment", |plain| {
            Ok(format!("hashed {plain}"))
        }));
    let app = app(resource, |active_admin| {
        open(active_admin).keep_deleted_values()
    })
    .await;
    let (_, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": "first" }))
        .await;
    app.delete(&format!("{DOCUMENTS}/{}", row["id"])).await;
    let page = log(&app, "?action=delete").await;
    assert_eq!(page["entries"][0]["changes"]["attachment"], Value::Null);
    assert!(!page.to_string().contains("hashed"), "{page}");
}

#[tokio::test]
async fn undoes_an_edit_and_records_that() {
    let app = app(products_resource(), open).await;
    let (url, undo) = edited(&app).await;
    let (status, body) = app.post(&undo, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(app.get(&url).await.1["price"], 1);
    let page = log(&app, "").await;
    assert_eq!(actions(&page), ["revert", "update", "update", "create"]);
    assert_eq!(page["entries"][1]["changes"], json!({ "price": [2, 1] }));
}

#[tokio::test]
async fn refuses_to_undo_over_a_later_edit() {
    let app = app(products_resource(), open).await;
    let (url, undo) = edited(&app).await;
    app.patch(&url, json!({ "price": 3 })).await;
    let (status, body) = app.post(&undo, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(app.get(&url).await.1["price"], 3);
}

#[tokio::test]
async fn a_later_edit_of_another_field_does_not_get_in_the_way() {
    let app = app(products_resource(), open).await;
    let (url, undo) = edited(&app).await;
    app.patch(&url, json!({ "name": "Trackball" })).await;
    assert_eq!(app.post(&undo, Value::Null).await.0, StatusCode::OK);
    let row = app.get(&url).await.1;
    assert_eq!(
        (&row["name"], &row["price"]),
        (&json!("Trackball"), &json!(1))
    );
}

#[tokio::test]
async fn undoing_needs_the_right_to_edit() {
    let resource = products_resource()
        .authorize(|_, pid, action| async move { pid == "admin" || action == Action::Read });
    let app = app(resource, open).await;
    let (url, undo) = edited(&app).await;
    let (_, theirs) = app.staff("GET", &format!("{url}/history"), None).await;
    assert_eq!(theirs[0]["revertible"], false);
    assert_eq!(
        app.staff("POST", &undo, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.get(&url).await.1["price"], 2);
}

#[tokio::test]
async fn an_event_of_another_record_is_not_found() {
    let app = app(products_resource(), open).await;
    let (_, undo) = edited(&app).await;
    let other = app.product("Keyboard", 2).await;
    let event = undo.split('/').rev().nth(1).unwrap();
    let url = format!("{PRODUCTS}/{other}/history/{event}/revert");
    assert_eq!(app.post(&url, Value::Null).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_password_change_cannot_be_undone() {
    let resource = Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
        .field(Field::text("name"))
        .field(Field::password("attachment", |plain| {
            Ok(format!("hashed {plain}"))
        }));
    let app = app(resource, open).await;
    let (_, row) = app
        .post(DOCUMENTS, json!({ "name": "A", "attachment": "first" }))
        .await;
    let url = format!("{DOCUMENTS}/{}", row["id"]);
    app.patch(&url, json!({ "attachment": "second" })).await;
    let entries = app.get(&format!("{url}/history")).await.1;
    assert_eq!(entries[0]["revertible"], false);
    let undo = format!("{url}/history/{}/revert", entries[0]["id"]);
    let (status, _) = app.post(&undo, Value::Null).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn an_app_records_what_it_changed_itself() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let router = open(
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource())
            .resource(categories_resource())
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true }),
    )
    .mount(Router::new(), &ctx)
    .unwrap();
    let app = App { router };
    let id = app.product("Mouse", 12).await;
    Change::new("products", id, "update")
        .by("price-sync")
        .field("price", 10, 12)
        .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
        .await
        .unwrap();
    let page = log(&app, "?user=price-sync").await;
    assert_eq!(page["entries"][0]["changes"], json!({ "price": [10, 12] }));

    let wrong = Change::new("products", id, "explode")
        .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
        .await;
    assert!(wrong.is_err());
}

#[tokio::test]
async fn needs_a_history_at_mount() {
    let ctx = context().await;
    for (active_admin, reason) in [
        (
            open(ActiveAdmin::new("Test").open_by_default()),
            "audit_log",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .keep_deleted_values(),
            "keep_deleted_values",
        ),
    ] {
        let result = active_admin.mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}
