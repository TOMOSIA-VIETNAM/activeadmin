use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{admin_changes, announcements, context, products, App, PRODUCTS};

fn resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable().sortable())
        .field(Field::number("price").visible_if(|_, pid| async move { pid != "hidden" }))
        .field(Field::text("status").default("draft"))
        .authorize(|_, pid, action| async move { pid != "reader" || action == Action::Read })
        .authorize_record(|_, pid, _, row| async move { pid != "staff" || row["name"] != "Locked" })
}

pub fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(resource().reorderable("price").per_page(3))
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
}

async fn panel() -> (App, sea_orm::DatabaseConnection) {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    (app, ctx.db)
}

fn move_record(ids: &[i64], from: i64, to: i64) -> Value {
    json!({ "ids": ids, "from": from, "to": to, "page": 1, "per_page": 3 })
}

async fn page(app: &App, number: u64) -> Vec<(i64, i64)> {
    let (status, body) = app.get(&format!("{PRODUCTS}?page={number}")).await;
    assert_eq!(status, StatusCode::OK);
    body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["id"].as_i64().unwrap(), row["price"].as_i64().unwrap()))
        .collect()
}

#[tokio::test]
async fn a_move_reuses_positions_keeps_other_pages_and_records_history() {
    let (app, _) = panel().await;
    let third = app.product("Third", 40).await;
    let first = app.product("First", 3).await;
    let second = app.product("Second", 12).await;
    let fourth = app.product("Fourth", 90).await;
    assert_eq!(page(&app, 1).await, [(first, 3), (second, 12), (third, 40)]);
    let url = format!("{PRODUCTS}/reorder");
    let movement = move_record(&[first, second, third], third, first);
    assert_eq!(
        app.post(&url, movement.clone()).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(page(&app, 1).await, [(third, 3), (first, 12), (second, 40)]);
    assert_eq!(page(&app, 2).await, [(fourth, 90)]);
    assert_eq!(app.post(&url, movement).await.0, StatusCode::CONFLICT);
    let (_, history) = app.get(&format!("{PRODUCTS}/{third}/history")).await;
    assert_eq!(history[0]["changes"]["price"], json!([40, 3]), "{history}");
}

#[tokio::test]
async fn permission_denial_cannot_leave_a_partial_move() {
    let (app, _) = panel().await;
    let first = app.product("First", 2).await;
    let second = app.product("Locked", 3).await;
    let third = app.product("Third", 4).await;
    let url = format!("{PRODUCTS}/reorder");
    for pid in ["reader", "staff", "hidden"] {
        let movement = move_record(&[first, second, third], first, third);
        assert_eq!(
            app.as_user(pid, "POST", &url, Some(movement)).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(page(&app, 1).await, [(first, 2), (second, 3), (third, 4)]);
    }
}

#[tokio::test]
async fn legacy_equal_positions_can_be_reordered_across_page_boundaries() {
    let (app, _) = panel().await;
    let first = app.product("First", 0).await;
    let second = app.product("Second", 0).await;
    let third = app.product("Third", 0).await;
    let fourth = app.product("Fourth", 0).await;
    let url = format!("{PRODUCTS}/reorder");
    let (status, body) = app
        .post(&url, move_record(&[first, second, third], second, third))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(page(&app, 1).await, [(first, 1), (third, 2), (second, 3)]);
    assert_eq!(page(&app, 2).await, [(fourth, 4)]);
}

#[tokio::test]
async fn mount_rejects_invalid_position_declarations() {
    let ctx = context().await;
    for declaration in [
        resource().reorderable("unknown"),
        resource().reorderable("name"),
        resource().reorderable("id"),
        resource().reorderable("price").default_sort("name"),
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::number("price").readonly())
            .reorderable("price"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(declaration)
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains("reorderable"), "{error}");
    }
}

#[tokio::test]
async fn database_failure_rolls_back_the_entire_move() {
    let (app, db) = panel().await;
    let first = app.product("First", 2).await;
    let second = app.product("Second", 3).await;
    db.execute_unprepared(
        "CREATE TRIGGER reject_position BEFORE UPDATE OF price ON products
         WHEN OLD.name = 'Second' BEGIN SELECT RAISE(ABORT, 'write refused'); END",
    )
    .await
    .unwrap();
    let (status, _) = app
        .post(
            &format!("{PRODUCTS}/reorder"),
            move_record(&[first, second], second, first),
        )
        .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(page(&app, 1).await, [(first, 2), (second, 3)]);
}

#[tokio::test]
async fn open_panels_are_told_of_the_records_moved() {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    ctx.db
        .execute(&schema.create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let (realtime, announced) = announcements();
    let router = active_admin()
        .realtime_with(realtime)
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let first = app.product("First", 3).await;
    let second = app.product("Second", 12).await;
    announced.take();
    let movement = move_record(&[first, second], second, first);
    let url = format!("{PRODUCTS}/reorder");
    assert_eq!(app.post(&url, movement).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        announced.take(),
        [format!("products/{first}"), format!("products/{second}")]
    );
}
