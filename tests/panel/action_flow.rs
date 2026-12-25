use activeadmin::Mount;
use activeadmin::{ActionResult, ActiveAdmin, CustomAction, Field, FileAction};
use axum::{http::StatusCode, Router};
use base64::{engine::general_purpose::STANDARD, Engine};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{
    categories, categories_resource, category, context, products_resource, App, PRODUCTS,
};

fn pick() -> CustomAction {
    CustomAction::with_result("select_category", "Select category", |action| async move {
        let category = action.input["category_id"].clone();
        Ok(ActionResult::next(
            "apply_category",
            json!({ "category_id": category }),
        ))
    })
    .field(
        Field::belongs_to("category_id", "categories", "name")
            .required()
            .choices_where(|_| async {
                Condition::all().add(categories::Column::Name.starts_with("Allowed"))
            }),
    )
    .then_action("apply_category")
}

fn apply() -> CustomAction {
    CustomAction::with_result("apply_category", "Apply category", |action| async move {
        let file = &action.files["note"];
        Ok(ActionResult::success(format!(
            "{} / {} / {} / {}",
            action.ids[0],
            action.state["category_id"],
            file.name,
            String::from_utf8_lossy(&file.bytes)
        )))
    })
    .follow_up()
    .field(
        Field::file("note")
            .required()
            .accept(&[".txt"])
            .authorize_files(|_, pid, action| async move {
                pid != "restricted" || action != FileAction::Upload
            }),
    )
}

pub fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(categories_resource())
        .resource(products_resource().action(pick()).action(apply()))
        .authorize(|_, _| async { true })
}

fn launch(id: i64, category: i64) -> Value {
    json!({ "ids": [id], "input": { "category_id": category.to_string() } })
}

fn upload(token: &Value, id: i64, name: &str) -> Value {
    json!({ "ids": [id], "continuation": token, "state": { "category_id": 999 },
        "files": { "note": { "name": name, "data": STANDARD.encode("hello") } } })
}

#[tokio::test]
async fn choices_are_rechecked_and_a_step_keeps_its_owner_state_and_selection() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let allowed = category(&app, "Allowed shelf").await;
    let refused = category(&app, "Other shelf").await;
    let id = app.product("Selected", 1).await;
    let other = app.product("Other", 1).await;
    let first = format!("{PRODUCTS}/actions/select_category");
    let second = format!("{PRODUCTS}/actions/apply_category");
    let (status, options) = app
        .get(&format!("{first}/options/category_id?q=shelf"))
        .await;
    assert_eq!(status, StatusCode::OK, "{options}");
    assert_eq!(
        options,
        json!([{ "id": allowed, "label": "Allowed shelf" }])
    );
    let (status, invalid) = app.post(&first, launch(id, refused)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(invalid["errors"]["category_id"].is_string(), "{invalid}");
    let (status, direct) = app.post(&second, json!({"ids":[id]})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{direct}");

    let (status, reply) = app.post(&first, launch(id, allowed)).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(reply["next"]["action"]["key"], "apply_category");
    assert!(reply["next"].get("state").is_none());
    let token = &reply["next"]["token"];
    assert!(token.is_string());
    let body = upload(token, other, "note.txt");
    assert_eq!(
        app.as_user("visitor", "POST", &second, Some(body.clone()))
            .await
            .0,
        StatusCode::CONFLICT
    );
    let (status, invalid) = app.post(&second, upload(token, other, "note.exe")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(invalid["errors"]["note"].is_string(), "{invalid}");
    let (left, right) = tokio::join!(app.post(&second, body.clone()), app.post(&second, body));
    let (done, replay) = if left.0 == StatusCode::OK {
        (left, right)
    } else {
        (right, left)
    };
    assert_eq!(done.0, StatusCode::OK, "{}", done.1);
    assert_eq!(
        done.1["message"],
        format!("{id} / {allowed} / note.txt / hello")
    );
    assert_eq!(replay.0, StatusCode::CONFLICT, "{}", replay.1);
}

#[tokio::test]
async fn required_and_forbidden_files_cannot_be_replaced_with_a_path() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let category = category(&app, "Allowed shelf").await;
    let id = app.product("Selected", 1).await;
    let first = format!("{PRODUCTS}/actions/select_category");
    let second = format!("{PRODUCTS}/actions/apply_category");
    let (_, reply) = app.post(&first, launch(id, category)).await;
    let token = &reply["next"]["token"];
    for body in [
        json!({ "ids": [], "continuation": token }),
        json!({ "ids": [], "continuation": token, "input": { "note": "/some/existing/file" } }),
    ] {
        let (status, failure) = app.post(&second, body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{failure}");
        assert!(failure["errors"]["note"].is_string(), "{failure}");
    }
    let (_, denied) = app
        .as_user("restricted", "POST", &first, Some(launch(id, category)))
        .await;
    let body = upload(&denied["next"]["token"], id, "note.txt");
    assert_eq!(
        app.as_user("restricted", "POST", &second, Some(body))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn unknown_unreachable_and_background_steps_fail_at_mount() {
    let ctx = context().await;
    for resource in [
        products_resource().action(pick()),
        products_resource().action(apply()),
        products_resource()
            .action(pick().in_background())
            .action(apply()),
        products_resource()
            .action(pick())
            .action(apply().in_background()),
        products_resource().action(
            CustomAction::new("file", "File", |_, _| async { Ok(String::new()) })
                .field(Field::files("files")),
        ),
    ] {
        assert!(ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource())
            .resource(resource)
            .mount(Router::new(), &ctx)
            .is_err());
    }
}
