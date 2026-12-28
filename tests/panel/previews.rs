//! Read-only previews through the mounted panel.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, AssocAction, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    admin_changes, categories_resource, category, context, csv, products, App, CATEGORIES, PRODUCTS,
};

fn products_with(fields: Vec<Field>) -> Resource {
    fields.into_iter().fold(
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products"),
        Resource::field,
    )
}

#[tokio::test]
async fn row_expansion_loads_permitted_details_and_paged_associations_without_a_write() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let products = products_with(vec![
        Field::text("name"),
        Field::number("price").visible_if(|_, pid| async move { pid == "admin" }),
        Field::text("status").visible_when(|row| row["status"] == "published"),
        Field::belongs_to("category_id", "categories", "name"),
        Field::computed("details", |_| "Expansion only".into())
            .hide_on_index()
            .hide_on_show()
            .hide_on_form(),
    ])
    .expand_row(&["details", "price", "status"])
    .per_page(1)
    .authorize(|_, pid, action| async move { pid != "no_child" || action != Action::Read })
    .rows(|_, pid| async move {
        if pid == "staff" {
            Condition::all()
                .add(products::Column::Name.ne("Restricted"))
                .into()
        } else {
            Rows::All
        }
    });
    let parent = categories_resource()
        .has_many("products", "category_id")
        .expandable_on_index()
        .authorize_association(|_, pid, action| async move {
            pid != "no_association" || action != AssocAction::View
        })
        .rows(|_, pid| async move {
            if pid == "no_parent" {
                Rows::None
            } else {
                Rows::All
            }
        });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(parent)
            .resource(products)
            .authorize(|_, _| async { true })
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let parent = category(&app, "Office").await;
    let other = category(&app, "Other").await;
    let mut ids = Vec::new();
    for (name, category) in [
        ("Visible", parent),
        ("Second", parent),
        ("Restricted", parent),
        ("Elsewhere", other),
    ] {
        let (status, row) = app
            .post(
                PRODUCTS,
                json!({
                    "name": name, "price": 10, "status": "draft", "category_id": category,
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        ids.push(row["id"].as_i64().unwrap());
    }
    let record = format!("{PRODUCTS}/{}", ids[0]);
    let url = format!("{record}/expansion");
    let history = format!("{record}/history");
    let (_, before) = app.get(&history).await;
    for path in [PRODUCTS, &record] {
        assert!(!app.get(path).await.1.to_string().contains("Expansion only"));
    }
    let (_, admin) = app.get(&url).await;
    assert_eq!(admin["row"]["details"], "Expansion only");
    assert_eq!(admin["row"]["price"], 10);
    assert!(admin["row"].get("status").is_none());
    let (_, staff) = app.staff("GET", &url, None).await;
    assert_eq!(staff["row"]["details"], "Expansion only");
    assert!(staff["row"].get("price").is_none());
    assert_eq!(app.get(&history).await.1, before);
    assert_eq!(
        app.staff("GET", &format!("{PRODUCTS}/{}/expansion", ids[2]), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.as_user("no_child", "GET", &url, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("GET", &url, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get(&format!("{CATEGORIES}/{parent}/expansion")).await.0,
        StatusCode::NOT_FOUND
    );

    let related = format!("{CATEGORIES}/{parent}/has_many/products/category_id");
    for (page, name, more) in [(1, "Second", true), (2, "Visible", false)] {
        let (status, list) = app
            .staff("GET", &format!("{related}?page={page}"), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{list}");
        assert_eq!(list["total"], 2);
        assert_eq!(list["rows"][0]["name"], name);
        assert_eq!(list["more"], more);
    }
    for (pid, status) in [
        ("no_association", StatusCode::NOT_FOUND),
        ("no_parent", StatusCode::NOT_FOUND),
        ("no_child", StatusCode::FORBIDDEN),
    ] {
        assert_eq!(app.as_user(pid, "GET", &related, None).await.0, status);
    }
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["has_many"][0]["expandable_on_index"],
        true
    );
    assert_eq!(meta["resources"][1]["expand_row"], true);
    let (_, meta) = app
        .as_user("no_association", "GET", "/admin/api/meta", None)
        .await;
    assert_eq!(meta["resources"][0]["has_many"], json!([]));
}

#[tokio::test]
async fn mount_refuses_invalid_row_expansion() {
    let ctx = context().await;
    for (resource, message) in [
        (
            products_with(vec![Field::text("name")]).expand_row(&["typo"]),
            "declared readable field",
        ),
        (
            products_with(vec![Field::hidden("name")]).expand_row(&["name"]),
            "declared readable field",
        ),
        (
            products_with(vec![Field::text("name")]).expand_row(&["name", "name"]),
            "twice",
        ),
        (
            categories_resource().expandable_on_index(),
            "must follow a has_many",
        ),
        (
            categories_resource()
                .has_many("products", "category_id")
                .expandable_on_index()
                .expandable_on_index(),
            "must follow a has_many",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[tokio::test]
async fn preview_reads_only_selected_fields_after_permissions() {
    let ctx = context().await;
    let resource = products_with(vec![
        Field::preview(),
        Field::text("name").show_on_preview(),
        Field::number("price")
            .show_on_preview()
            .visible_if(|_, pid| async move { pid == "admin" }),
        Field::text("status")
            .show_on_preview()
            .visible_when(|row| row["status"] == "published"),
        Field::belongs_to("category_id", "categories", "name").show_on_preview(),
        Field::computed("details", |_| "Preview only".into())
            .show_on_preview()
            .hide_on_index()
            .hide_on_show()
            .hide_on_form()
            .hide_if_blank(),
        Field::computed("blank", |_| serde_json::Value::Null)
            .show_on_preview()
            .hide_on_index()
            .hide_on_show()
            .hide_on_form()
            .hide_if_blank(),
    ])
    .authorize(|_, pid, action| async move { pid != "visitor" || action != Action::Read })
    .rows(|_, pid| async move {
        if pid == "staff" {
            Condition::all()
                .add(products::Column::Name.ne("Restricted"))
                .into()
        } else {
            Rows::All
        }
    });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(resource)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let tag = category(&app, "Office").await;
    let create = |name| json!({ "name": name, "price": 10, "status": "draft", "category_id": tag });
    let (status, record) = app.post(PRODUCTS, create("Visible")).await;
    assert_eq!(status, StatusCode::CREATED, "{record}");
    let base = format!("{PRODUCTS}/{}", record["id"]);
    let preview = format!("{base}/preview");
    let (status, other) = app.post(PRODUCTS, create("Restricted")).await;
    assert_eq!(status, StatusCode::CREATED, "{other}");

    for (_, regular) in [app.get(PRODUCTS).await, app.get(&base).await] {
        assert!(!regular.to_string().contains("Preview only"));
    }
    let (status, admin) = app.get(&preview).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(admin["row"]["price"], 10);
    assert_eq!(admin["row"]["details"], "Preview only");
    assert_eq!(admin["row"]["_labels"]["category_id"], "Office");
    let (status, staff) = app.staff("GET", &preview, None).await;
    assert_eq!(status, StatusCode::OK);
    for key in ["price", "status", "preview", "blank"] {
        assert!(staff["row"].get(key).is_none(), "{staff}");
        assert!(staff["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|field| field["key"] != key));
    }
    assert_eq!(
        app.staff("GET", &format!("{PRODUCTS}/{}/preview", other["id"]), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.as_user("visitor", "GET", &preview, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("GET", &preview, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn the_control_has_no_value_to_write_export_or_record_in_history() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(
                products_with(vec![
                    Field::preview(),
                    Field::text("name").show_on_preview(),
                    Field::text("status"),
                    Field::number("price"),
                ])
                .exportable(),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let id = app.product("Mouse", 1).await;
    let path = format!("{PRODUCTS}/{id}");
    let (status, error) = app
        .patch(&path, json!({ "name": "Wrong", "preview": true }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        error["errors"]["preview"],
        "The preview does not take a value"
    );
    assert_eq!(app.get(&path).await.1["name"], "Mouse");
    let (status, row) = app.patch(&path, json!({ "name": "Keyboard" })).await;
    assert_eq!(status, StatusCode::OK);
    assert!(row.get("preview").is_none());
    let (status, export) = csv(&app, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        export.contains("Keyboard") && !export.contains("Preview"),
        "{export}"
    );
    let changes = app.get(&format!("{path}/history")).await.1;
    assert_eq!(
        changes[0]["changes"],
        json!({ "name": ["Mouse", "Keyboard"] })
    );
}

#[tokio::test]
async fn mount_rejects_incomplete_or_invalid_preview_declarations() {
    let ctx = context().await;
    for declared in [
        vec![Field::preview()],
        vec![Field::text("name").show_on_preview()],
        vec![
            Field::preview().sortable(),
            Field::text("name").show_on_preview(),
        ],
        vec![
            Field::preview(),
            Field::password("name", |text| Ok(text.to_string())).show_on_preview(),
        ],
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_with(declared))
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(error.contains("preview"), "{error}");
    }

    let singleton =
        Resource::singleton::<products::Entity, products::ActiveModel>("product", "Product")
            .field(Field::preview())
            .field(Field::text("name").show_on_preview());
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(singleton)
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(
        error.contains("singleton") && error.contains("preview"),
        "{error}"
    );
}
