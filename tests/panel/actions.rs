//! Custom actions.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, CustomAction, Field, Resource, RowControls, View};
use axum::{http::StatusCode, Router};
use sea_orm::ConnectionTrait;
use serde_json::{json, Value};

use crate::support::{
    app_with, categories_resource, categories_with_products, category, context, item,
    products_resource, renamable, App, CATEGORIES, PRODUCTS,
};

/// Products with an action that marks the chosen ones published, and one that
/// always fails.
fn publishable() -> Resource {
    let publish = CustomAction::new("publish", "Publish", |ctx, ids| async move {
        for id in &ids {
            let sql = format!("UPDATE products SET status = 'published' WHERE id = {id}");
            ctx.db
                .execute_unprepared(&sql)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok(format!("Published {}", ids.len()))
    });
    let refuse = CustomAction::new("refuse", "Refuse", |_, _| async {
        Err("Not today".to_string())
    })
    .requires(Action::Delete)
    .confirm();
    products_resource().action(publish).action(refuse)
}

#[tokio::test]
async fn action_groups_keep_their_boundaries_after_permission_filtering() {
    let action = |key| CustomAction::new(key, key, |_, _| async { Ok(String::new()) });
    let app = app_with(
        products_resource()
            .action(action("first").icon("📤"))
            .action_divider()
            .action(action("private").allowed_if(|_, pid| async move { pid == "admin" }))
            .action_divider()
            .action(action("last").icon("box")),
    )
    .await;
    let (_, meta) = app.staff("GET", "/admin/api/meta", None).await;
    let actions = &meta["resources"][0]["actions"];
    assert_eq!(actions.as_array().unwrap().len(), 2);
    assert_eq!(actions[0]["key"], "first");
    assert_eq!(actions[0]["icon"], "📤");
    assert!(actions[0].get("group").is_none());
    assert_eq!(actions[1]["group"], 2);
    assert_eq!(actions[1]["icon"], "box");
}

#[tokio::test]
async fn mount_rejects_action_dividers_without_groups_and_blank_icons() {
    let ctx = context().await;
    let action = |key| CustomAction::new(key, key, |_, _| async { Ok(String::new()) });
    for (resource, message) in [
        (
            products_resource().action_divider().action(action("first")),
            "action_divider",
        ),
        (
            products_resource().action(action("first")).action_divider(),
            "action_divider",
        ),
        (
            products_resource()
                .action(action("first"))
                .action_divider()
                .action_divider()
                .action(action("second")),
            "action_divider",
        ),
        (
            products_resource().action(action("first").icon(" ")),
            "icon",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource())
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[tokio::test]
async fn an_action_runs_on_the_chosen_records_only() {
    let app = app_with(publishable()).await;
    let first = app.product("A", 1).await;
    let second = app.product("B", 1).await;
    let url = format!("{PRODUCTS}/actions/publish");

    let (status, body) = app.post(&url, json!({ "ids": [first, first] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "Published 1");
    let status_of = |id| format!("{PRODUCTS}/{id}");
    assert_eq!(app.get(&status_of(first)).await.1["status"], "published");
    assert_eq!(app.get(&status_of(second)).await.1["status"], "draft");
}

#[tokio::test]
async fn an_action_checks_what_it_is_given() {
    let app = app_with(publishable()).await;
    let id = app.product("A", 1).await;
    let publish = format!("{PRODUCTS}/actions/publish");

    for ids in [json!([]), json!((1..=501).collect::<Vec<_>>())] {
        let (status, _) = app.post(&publish, json!({ "ids": ids })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    // One missing record stops the whole run.
    let (status, _) = app.post(&publish, json!({ "ids": [id, 999] })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let record = app.get(&format!("{PRODUCTS}/{id}")).await.1;
    assert_eq!(record["status"], "draft");

    let (status, _) = app
        .post(&format!("{PRODUCTS}/actions/nope"), json!({ "ids": [id] }))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, body) = app
        .post(
            &format!("{PRODUCTS}/actions/refuse"),
            json!({ "ids": [id] }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["message"], "Not today");
}

#[tokio::test]
async fn actions_follow_permissions() {
    // Staff may update but not delete, so only `publish` is theirs.
    let resource = publishable()
        .authorize(|_, pid, action| async move { pid == "admin" || action != Action::Delete });
    let app = app_with(resource).await;
    let id = app.product("A", 1).await;
    let body = Some(json!({ "ids": [id] }));

    let (_, meta) = app.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(
        meta["resources"][0]["actions"],
        json!([{ "key": "publish", "label": "Publish", "confirm": false, "fields": [] }])
    );
    let refuse = format!("{PRODUCTS}/actions/refuse");
    assert_eq!(
        app.staff("POST", &refuse, body.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let publish = format!("{PRODUCTS}/actions/publish");
    assert_eq!(
        app.staff("POST", &publish, body.clone()).await.0,
        StatusCode::OK
    );
    assert_eq!(
        app.send("POST", &publish, None, body, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn row_controls_use_resource_and_record_permissions() {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .row_controls(RowControls::left().on_hover())
            .resource(categories_with_products())
            .resource(
                publishable()
                    .row_controls(RowControls::right().floating(false))
                    .row_action("publish")
                    .row_action("refuse")
                    .authorize(|_, pid, action| async move {
                        pid == "admin" || action != Action::Delete
                    })
                    .authorize_record(|_, _, action, row| async move {
                        action != Action::Update || row["name"] != "Locked"
                    }),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(
        meta["resources"][0]["row_controls"],
        json!({ "placement": "left", "floating": true, "on_hover": true })
    );
    assert_eq!(
        meta["resources"][1]["row_controls"],
        json!({ "placement": "right", "floating": false, "on_hover": false })
    );
    assert_eq!(meta["resources"][1]["row_actions"], json!(["publish"]));

    let parent = category(&app, "Shelf").await;
    let mut ids = Vec::new();
    for name in ["Open", "Locked"] {
        let (status, row) = app
            .post(
                PRODUCTS,
                json!({
                    "name": name, "price": 10, "status": "draft", "category_id": parent
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        ids.push(row["id"].clone());
    }
    for path in [
        PRODUCTS.to_string(),
        format!("{CATEGORIES}/{parent}/has_many/products/category_id"),
    ] {
        let (status, page) = app.staff("GET", &path, None).await;
        assert_eq!(status, StatusCode::OK);
        let rows = page["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let allowed =
            |name: &str| &rows.iter().find(|row| row["name"] == name).unwrap()["_can"]["actions"];
        assert_eq!(allowed("Open"), &json!(["publish"]));
        assert_eq!(allowed("Locked"), &json!([]));
    }
    let url = format!("{PRODUCTS}/actions/publish");
    let result = app
        .staff("POST", &url, Some(json!({ "ids": [&ids[0]] })))
        .await;
    assert_eq!(result.0, StatusCode::OK);
    assert_eq!(result.1["message"], "Published 1");
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{}", ids[1])).await.1["status"],
        "draft"
    );
}

#[tokio::test]
async fn mount_rejects_invalid_row_actions() {
    let ctx = context().await;
    let action = || CustomAction::new("go", "Go", |_, _| async { Ok(String::new()) });
    for resource in [
        products_resource().row_action("go"),
        products_resource()
            .action(action().standalone())
            .row_action("go"),
        products_resource()
            .action(action().visible_on(View::Show))
            .row_action("go"),
        products_resource()
            .action(action())
            .row_action("go")
            .row_action("go"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource())
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(
            error.contains("`row_action`") && error.contains("`go`"),
            "{error}"
        );
    }
}

#[tokio::test]
async fn refuses_wrong_actions_and_computed_fields() {
    let ctx = context().await;
    let noop = || CustomAction::new("go", "Go", |_, _| async { Ok(String::new()) });
    for resource in [
        categories_resource().action(noop()).action(noop()),
        categories_resource().field(Field::computed("x", |_| Value::Null).sortable()),
        categories_resource().field(Field::computed("x", |_| Value::Null).searchable()),
        categories_resource().field(Field::computed("x", |_| Value::Null).filterable()),
    ] {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource);
        assert!(active_admin.mount(Router::new(), &ctx).is_err());
    }
}

#[tokio::test]
async fn an_action_asks_for_input_and_checks_it() {
    let app = app_with(renamable()).await;
    let id = app.product("Mouse", 1).await;
    let url = format!("{PRODUCTS}/actions/rename");
    let record = format!("{PRODUCTS}/{id}");

    for (input, message) in [
        (json!({}), "Name can't be blank"),
        (json!({ "name": "admin" }), "That name is taken"),
    ] {
        let (status, body) = app.post(&url, json!({ "ids": [id], "input": input })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["errors"], json!({ "name": message }));
    }
    assert_eq!(app.get(&record).await.1["name"], "Mouse");

    let (status, body) = app
        .post(
            &url,
            json!({ "ids": [id], "input": { "name": "Trackball" } }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let renamed = app.get(&record).await.1;
    // The checkbox came through as "no" and the number as its default.
    assert_eq!(renamed["name"], "Trackball false");
    assert_eq!(renamed["price"], 7);

    let (_, meta) = app.get("/admin/api/meta").await;
    let fields = &meta["resources"][0]["actions"][0]["fields"];
    assert_eq!(fields.as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn refuses_a_wrong_title_or_action_input() {
    let ctx = context().await;
    let ask = |field| {
        CustomAction::with_input("go", "Go", |_, _, _| async { Ok(String::new()) }).field(field)
    };
    for resource in [
        categories_resource().title("colour"),
        categories_resource()
            .field(Field::password("name", |p| Ok(p.to_string())))
            .title("name"),
        categories_resource().action(ask(Field::belongs_to("x", "missing", "name"))),
        categories_resource().action(ask(Field::computed("x", |_| Value::Null))),
    ] {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource);
        assert!(active_admin.mount(Router::new(), &ctx).is_err());
    }
}

#[tokio::test]
async fn an_action_knows_who_runs_it() {
    let ctx = context().await;
    let approve = CustomAction::with_context("approve", "Approve", |action| async move {
        assert!(!action.headers.contains_key("authorization"));
        Ok(format!(
            "{} approved {} in {} ({})",
            action.user_pid,
            action.ids.len(),
            action.locale,
            action.headers["content-type"],
        ))
    });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().action(approve))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, row) = app.post(PRODUCTS, item("Mouse", "draft")).await;
    let url = format!("{PRODUCTS}/actions/approve");
    let (status, body) = app.post(&url, json!({ "ids": [row["id"]] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "admin approved 1 in en (application/json)");
}

#[tokio::test]
async fn an_action_is_not_handed_the_second_step() {
    let ctx = context().await;
    let seen = CustomAction::with_context("seen", "Seen", |action| async move {
        let mut names: Vec<_> = action.headers.into_keys().collect();
        names.sort();
        Ok(names.join(","))
    });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().action(seen))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, row) = app.post(PRODUCTS, item("Mouse", "draft")).await;
    let token = loco_rs::auth::jwt::JWT::new(crate::support::SECRET)
        .generate_token(3600, "admin".into(), serde_json::Map::new())
        .unwrap();
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(format!("{PRODUCTS}/actions/seen"))
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .header("x-mfa-token", "proof")
        .body(axum::body::Body::from(
            json!({ "ids": [row["id"]] }).to_string(),
        ))
        .unwrap();
    let response = tower::ServiceExt::oneshot(app.router.clone(), request)
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let said = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(said.contains("content-type"), "{said}");
    assert!(!said.contains("x-mfa-token"), "{said}");
}
