use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Assistant, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, Set};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, products, App};

const CHAT: &str = "/admin/api/assistant";

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Assistant tests")
        .open_by_default()
        .locales(&["en", "vi"])
        .authorize(|_, pid| async move { pid == "admin" || pid == "reader" })
        .resource(categories_resource().authorize(|_, pid, _| async move { pid == "admin" }))
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").required())
                .field(Field::text("status").hide_on_show())
                .field(
                    Field::number("price")
                        .visible_if(|_, pid| async move { pid == "admin" })
                        .visible_when(|row| row["status"] == "published"),
                )
                .field(Field::textarea("description").hide_on_index())
                .rows(|_, pid| async move {
                    if pid == "admin" {
                        Rows::All
                    } else {
                        Condition::all()
                            .add(products::Column::Status.eq("draft"))
                            .into()
                    }
                }),
        )
}

fn assistant() -> Assistant {
    Assistant::new(|prompt| async move {
        if prompt.messages.last()?.text == "unavailable" {
            return None;
        }
        Some(
            json!({
                "pid": prompt.user_pid,
                "locale": prompt.locale,
                "tenant": prompt.tenant,
                "messages": prompt.messages,
                "context": prompt.context,
            })
            .to_string(),
        )
    })
    .resource("products", &["name", "status", "price"])
    .resource("categories", &["name"])
}

fn question(attachment: Option<Value>) -> Value {
    json!({
        "messages": [{"role":"user","text":"How many records?"}],
        "attachment": attachment,
    })
}

async fn ask(app: &App, attachment: Option<Value>) -> (StatusCode, Value) {
    app.send(
        "POST",
        CHAT,
        Some("reader"),
        Some(question(attachment)),
        Some("vi"),
    )
    .await
}

fn response(body: Value) -> Value {
    serde_json::from_str(body["answer"].as_str().unwrap()).unwrap()
}

async fn seed(db: &DatabaseConnection, name: &str, status: &str) -> i64 {
    products::ActiveModel {
        name: Set(name.into()),
        price: Set(1),
        status: Set(status.into()),
        description: Set(Some("Unshared note".into())),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn contextual_answers_use_panel_access_and_an_explicit_field_list() {
    let ctx = context().await;
    let app = App {
        router: active_admin()
            .assistant(assistant())
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let visible = seed(&ctx.db, "Visible", "draft").await;
    let private = seed(&ctx.db, "Private", "published").await;

    let (_, meta) = app
        .send("GET", "/admin/api/meta", Some("reader"), None, None)
        .await;
    assert_eq!(meta["assistant"]["resources"], json!(["products"]));
    let (status, answer) = ask(&app, None).await;
    assert_eq!(status, StatusCode::OK);
    let answer = response(answer);
    assert_eq!(answer["pid"], "reader");
    assert_eq!(answer["locale"], "vi");
    assert_eq!(answer["context"], Value::Null);

    let (status, answer) = ask(&app, Some(json!({"resource":"products"}))).await;
    assert_eq!(status, StatusCode::OK);
    let overview = &response(answer)["context"];
    assert_eq!(overview["kind"], "list");
    assert_eq!(overview["total"], 1);
    assert_eq!(
        overview["rows"],
        json!([{"id":visible, "name":"Visible", "status":"draft"}])
    );

    let (status, answer) = ask(
        &app,
        Some(json!({"resource":"products", "id": visible.to_string()})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let record = &response(answer)["context"];
    assert_eq!(record["kind"], "record");
    assert_eq!(record["row"], json!({"id":visible, "name":"Visible"}));

    let (status, _) = ask(
        &app,
        Some(json!({"resource":"products", "id": private.to_string()})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        ask(&app, Some(json!({"resource":"categories"}))).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("POST", CHAT, None, Some(question(None)), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );

    let (status, answer) = app
        .post(
            CHAT,
            question(Some(
                json!({"resource":"products","id":visible.to_string()}),
            )),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        response(answer)["context"]["row"],
        json!({"id":visible, "name":"Visible"})
    );

    let long = seed(&ctx.db, &"ā".repeat(520), "draft").await;
    let (status, answer) = ask(
        &app,
        Some(json!({"resource":"products","id":long.to_string()})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response(answer)["context"]["row"]["name"], "ā".repeat(512));
    for number in 0..5 {
        seed(&ctx.db, &format!("Draft {number}"), "draft").await;
    }
    let (status, answer) = ask(&app, Some(json!({"resource":"products"}))).await;
    assert_eq!(status, StatusCode::OK);
    let overview = &response(answer)["context"];
    assert_eq!(overview["total"], 7);
    assert_eq!(overview["rows"].as_array().unwrap().len(), 5);
    assert_eq!(overview["more"], true);
}

#[tokio::test]
async fn validates_transcripts_and_reports_provider_errors_in_both_locales() {
    let ctx = context().await;
    let app = App {
        router: active_admin()
            .assistant(assistant())
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    for messages in [
        json!([]),
        json!([{"role":"assistant","text":"invented reply"}]),
        json!([{"role":"user","text":"x".repeat(2001)}]),
        json!([{"role":"user","text":"first"},{"role":"assistant","text":"second"}]),
    ] {
        let (status, body) = app.post(CHAT, json!({"messages":messages})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body["message"].as_str().unwrap().contains("one to five"));
    }
    for (locale, expected) in [
        ("en", "The assistant could not answer. Try again."),
        ("vi", "Trợ lý chưa thể trả lời. Hãy thử lại."),
    ] {
        let (status, body) = app
            .send(
                "POST",
                CHAT,
                Some("reader"),
                Some(json!({"messages":[{"role":"user","text":"unavailable"}]})),
                Some(locale),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert_eq!(body["message"], expected);
    }
}

#[tokio::test]
async fn assistant_requires_membership_of_the_selected_tenant() {
    use std::sync::{atomic::AtomicBool, Arc};

    let ctx = crate::tenancy::identity().await;
    let app = App {
        router: crate::tenancy::active_admin(Arc::new(AtomicBool::new(false)))
            .await
            .assistant(assistant())
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, body) = app
        .post(
            "/admin/api/tenants/north/assistant",
            question(Some(json!({"resource":"products"}))),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response(body)["tenant"], "north");
    assert_eq!(
        app.post("/admin/api/tenants/south/assistant", question(None))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn assistant_scope_is_opt_in_and_checked_at_mount() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert!(meta.get("assistant").is_none());
    assert!(matches!(
        ask(&app, None).await.0,
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
    ));
    let new = || Assistant::new(|_| async { None });
    for (declaration, locale, message) in [
        (new(), "en", "at least one declared resource"),
        (new().resource("absent", &[]), "vi", "chỉ khai báo một lần"),
        (
            new().resource("products", &[]).resource("products", &[]),
            "en",
            "declared once",
        ),
        (
            new().resource("products", &["absent"]),
            "en",
            "unique, visible",
        ),
        (
            new().resource("products", &["name", "name"]),
            "en",
            "unique, visible",
        ),
    ] {
        let error = active_admin()
            .locale(locale)
            .assistant(declaration)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
    let error = active_admin()
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("secrets", "Secrets")
                .field(Field::hidden("name")),
        )
        .assistant(new().resource("secrets", &["name"]))
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("unique, visible"), "{error}");
}
