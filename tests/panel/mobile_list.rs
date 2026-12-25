//! Responsive lists use the same permissions and write path as the table.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Breakpoint, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{admin_changes, context, names, products, App, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(
            Field::text("name")
                .sortable()
                .searchable()
                .inline_editable(),
        )
        .field(Field::number("price").visible_from(Breakpoint::Md))
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")]).filterable(),
        )
        .field(Field::textarea("description"))
}

#[tokio::test]
async fn sends_card_fields_in_order_and_only_if_visible() {
    let ctx = context().await;
    let resource = products()
        .field(Field::datetime("created_at").visible_if(|_, pid| async move { pid == "admin" }))
        .mobile_card(&["price", "name", "created_at"]);
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    for (user, keys) in [
        ("admin", json!(["price", "name", "created_at"])),
        ("staff", json!(["price", "name"])),
    ] {
        let (status, meta) = app.as_user(user, "GET", "/admin/api/meta", None).await;
        assert_eq!(status, StatusCode::OK);
        let resource = &meta["resources"][0];
        assert_eq!(resource["mobile_card"], keys);
        assert_eq!(resource["fields"][1]["visible_from"], "md");
    }
}

#[tokio::test]
async fn card_lists_share_row_access_and_inline_edits_keep_history() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let resource = products()
        .mobile_card(&["name", "price"])
        .authorize(|_, pid, action| async move {
            pid == "admin" || (pid == "staff" && action == Action::Read)
        })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all().add(products::Column::Price.lt(10)).into()
            }
        });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let mouse = app.product("Mouse", 1).await;
    let keyboard = app.product("Keyboard", 20).await;
    let list = app.as_user("staff", "GET", PRODUCTS, None).await.1;
    assert_eq!(names(&list), ["Mouse"]);
    let url = format!("{PRODUCTS}/{mouse}");
    let edit = json!({ "name": "Trackpad" });
    assert_eq!(
        app.as_user("staff", "PATCH", &url, Some(edit.clone()))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let hidden_url = format!("{PRODUCTS}/{keyboard}");
    assert_eq!(
        app.as_user("staff", "GET", &hidden_url, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.patch(&url, edit).await.0, StatusCode::OK);
    let (status, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(history[0]["changes"]["name"], json!(["Mouse", "Trackpad"]));
}

#[tokio::test]
async fn refuses_invalid_card_fields_and_breakpoints_at_mount() {
    let ctx = context().await;
    for (resource, why) in [
        (products().mobile_card(&[]), "needs at least one list field"),
        (
            products().mobile_card(&["missing"]),
            "field `missing` is not a list column",
        ),
        (
            products().mobile_card(&["description"]),
            "field `description` is not a list column",
        ),
        (
            products().mobile_card(&["name", "name"]),
            "lists field `name` twice",
        ),
        (
            products().field(
                Field::datetime("created_at")
                    .hide_on_index()
                    .visible_from(Breakpoint::Lg),
            ),
            "field `created_at` needs to be a list column to use `visible_from`",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}
