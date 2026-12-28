//! Pages of the app's own.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Page};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories_resource, context, page, App};

fn reports() -> Page {
    Page::new("reports", "Reports")
        .icon("📈")
        .group("Shop")
        .load(|request| async move {
            Ok(json!({
                "user": request.user_pid,
                "locale": request.locale,
                "year": request.params.get("year"),
            }))
        })
}

async fn app_with_pages(pages: Vec<Page>) -> App {
    let ctx = context().await;
    let active_admin = pages.into_iter().fold(
        ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(categories_resource())
            .script("activeadmin.page('reports', { render() {} });")
            .authorize(|_, _| async { true }),
        ActiveAdmin::page,
    );
    App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn a_page_is_in_the_menu_and_gets_its_data() {
    let app = app_with_pages(vec![reports(), Page::new("help", "Help")]).await;

    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(
        meta["pages"],
        json!([
            { "key": "reports", "label": "Reports", "group": "Shop", "icon": "📈" },
            { "key": "help", "label": "Help", "group": null, "icon": null },
        ])
    );

    let (status, body) = app.get("/admin/api/pages/reports").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"],
        json!({ "user": "admin", "locale": "en", "year": null })
    );
    let (_, body) = app
        .send(
            "GET",
            "/admin/api/pages/reports?year=2026",
            Some("ann"),
            None,
            Some("vi"),
        )
        .await;
    assert_eq!(
        body["data"],
        json!({ "user": "ann", "locale": "vi", "year": "2026" })
    );
    // A page needn't have data.
    assert_eq!(
        app.get("/admin/api/pages/help").await.1,
        json!({ "data": null })
    );
    assert_eq!(
        app.get("/admin/api/pages/nothing").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_page_can_be_for_some_users_only() {
    let secret = reports().authorize(|_, pid| async move { pid == "admin" });
    let app = app_with_pages(vec![secret]).await;
    let url = "/admin/api/pages/reports";

    assert_eq!(app.staff("GET", url, None).await.0, StatusCode::FORBIDDEN);
    let meta = app.staff("GET", "/admin/api/meta", None).await.1;
    assert_eq!(meta["pages"], json!([]));
    assert_eq!(app.get(url).await.0, StatusCode::OK);
    assert_eq!(
        app.send("GET", url, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_failing_page_keeps_the_reason_to_itself() {
    let broken =
        Page::new("reports", "Reports").load(|_| async { Err("no table `secrets`".to_string()) });
    let app = app_with_pages(vec![broken]).await;

    let (status, body) = app.get("/admin/api/pages/reports").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body, json!({ "message": "Couldn't load this page" }));
}

#[tokio::test]
async fn the_script_can_register_pages() {
    let app = app_with_pages(vec![reports()]).await;

    let (status, script) = page(&app, "/admin/custom.js").await;
    assert_eq!(status, StatusCode::OK);
    assert!(script.contains("page(key, page)"), "{script}");
}

#[tokio::test]
async fn refuses_pages_that_cant_work() {
    let ctx = context().await;
    let scripted = || ActiveAdmin::new("Test").open_by_default().script("");
    for active_admin in [
        scripted().page(reports()).page(reports()),
        scripted().page(Page::new("", "Empty")),
        scripted().page(Page::new("a/b", "Slash")),
        // Nothing would draw it.
        ActiveAdmin::new("Test").open_by_default().page(reports()),
    ] {
        assert!(active_admin.mount(Router::new(), &ctx).is_err());
    }
}

mod forms {
    use std::sync::{Arc, Mutex};

    use activeadmin::{Action, Field, PageForm, Resource, Rows};
    use sea_orm::{ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition};

    use super::*;
    use crate::support::products;

    const FORM: &str = "/admin/api/pages/contact/form";

    fn products() -> Resource {
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name").visible_when(|row| row["status"] != "secret"))
            .field(Field::number("price").visible_if(|_, pid| async move { pid == "admin" }))
            .authorize(
                |_, pid, action| async move { pid != "no-resource" || action != Action::Read },
            )
            .rows(|_, pid| async move {
                if pid == "admin" {
                    Rows::All
                } else {
                    Condition::all()
                        .add(products::Column::Name.ne("Private"))
                        .into()
                }
            })
    }

    fn contact(form: PageForm) -> Page {
        Page::new("contact", "Contact")
            .subpage("settings")
            .authorize(|_, _| async { true })
            .form(form)
    }

    #[tokio::test]
    async fn standalone_form_prefill_submission_and_subnavigation_share_access() {
        let received = Arc::new(Mutex::new(Vec::new()));
        let handoff = received.clone();
        let form = PageForm::new(move |request| {
            let handoff = handoff.clone();
            async move {
                handoff.lock().unwrap().push(json!({
                    "user": request.user_pid,
                    "locale": request.locale,
                    "record": request.record_id,
                    "input": request.input
                }));
                Ok(())
            }
        })
        .field(Field::text("subject").required())
        .field(Field::number("quote").visible_if(|_, pid| async move { pid != "no-field" }))
        .field(Field::boolean("copy"))
        .field(
            Field::text("internal")
                .editable_if(|_, pid| async move { pid == "admin" })
                .default("Default"),
        )
        .prefill_from("products", &[("name", "subject"), ("price", "quote")]);
        let ctx = context().await;
        let mut ids = Vec::new();
        for (name, status) in [
            ("Public", "draft"),
            ("A hidden field", "secret"),
            ("Private", "draft"),
        ] {
            let model = products::ActiveModel {
                name: Set(name.into()),
                price: Set(40),
                status: Set(status.into()),
                ..Default::default()
            }
            .insert(&ctx.db)
            .await
            .unwrap();
            ids.push(model.id);
        }
        let [public, secret, private] = ids[..] else {
            unreachable!()
        };
        let app = App {
            router: ActiveAdmin::new("Test")
                .open_by_default()
                .locales(&["en", "vi"])
                .authorize(|_, _| async { true })
                .resource(products())
                .page(contact(form))
                .page(
                    Page::new("settings", "Settings")
                        .authorize(|_, pid| async move { pid != "no-page" }),
                )
                .mount(Router::new(), &ctx)
                .unwrap(),
        };
        let meta = app.get("/admin/api/meta").await.1;
        assert_eq!(meta["pages"][0]["parent"], "settings");
        assert_eq!(meta["pages"][0]["form"], true);
        assert_eq!(meta["pages"][1]["navigation"], true);
        let (_, denied) = app
            .send("GET", "/admin/api/meta", Some("no-page"), None, None)
            .await;
        assert_eq!(denied["pages"], json!([]));

        let public_form = format!("{FORM}?record={public}");
        let (status, body) = app.get(&public_form).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["fields"][0]["default"], "Public");
        assert_eq!(body["fields"][1]["default"], 40);
        let (_, staff) = app.staff("GET", &public_form, None).await;
        assert_eq!(staff["fields"][0]["default"], "Public");
        assert!(staff["fields"][1]["default"].is_null());
        assert_eq!(staff["fields"][3]["readonly"], true);
        let (_, conditional) = app
            .staff("GET", &format!("{FORM}?record={secret}"), None)
            .await;
        assert!(conditional["fields"][0]["default"].is_null());
        assert!(!conditional.to_string().contains("A hidden field"));
        let (_, omitted) = app
            .send("GET", &public_form, Some("no-field"), None, None)
            .await;
        assert!(omitted["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|field| field["key"] != "quote"));

        assert_eq!(
            app.send("GET", FORM, None, None, None).await.0,
            StatusCode::UNAUTHORIZED
        );
        for method in ["GET", "POST"] {
            assert_eq!(
                app.send(method, &public_form, Some("no-page"), Some(json!({})), None)
                    .await
                    .0,
                StatusCode::FORBIDDEN
            );
            assert_eq!(
                app.send(
                    method,
                    &public_form,
                    Some("no-resource"),
                    Some(json!({})),
                    None
                )
                .await
                .0,
                StatusCode::FORBIDDEN
            );
            assert_eq!(
                app.staff(method, &format!("{FORM}?record={private}"), Some(json!({})))
                    .await
                    .0,
                StatusCode::NOT_FOUND
            );
        }
        let (status, invalid) = app
            .staff("POST", &public_form, Some(json!({"quote":"bad"})))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
        assert!(invalid["errors"]["subject"].is_string());
        assert!(invalid["errors"]["quote"].is_string());
        assert!(received.lock().unwrap().is_empty());

        let (status, saved) = app
            .send(
                "POST",
                &public_form,
                Some("no-field"),
                Some(json!({
                    "subject":"Hello", "internal":"forged", "quote":999, "extra":"discard"
                })),
                Some("vi"),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        assert_eq!(saved["message"], "Đã gửi biểu mẫu.");
        assert_eq!(
            received.lock().unwrap().as_slice(),
            &[json!({
                "user":"no-field", "locale":"vi", "record":public,
                "input":{"subject":"Hello", "copy":false}
            })]
        );
    }

    #[tokio::test]
    async fn plain_forms_submit_without_a_record_and_hide_handler_failures() {
        let ctx = context().await;
        let form = PageForm::new(|request| async move {
            assert_eq!(request.record_id, None);
            assert_eq!(request.input["text"], "Hello");
            Err("DB statement with internal data".into())
        })
        .field(Field::text("text"));
        let app = App {
            router: ActiveAdmin::new("Test")
                .open_by_default()
                .authorize(|_, _| async { true })
                .page(
                    Page::new("contact", "Contact")
                        .authorize(|_, _| async { true })
                        .form(form),
                )
                .mount(Router::new(), &ctx)
                .unwrap(),
        };
        assert_eq!(app.get(FORM).await.0, StatusCode::OK);
        assert_eq!(
            app.get(&format!("{FORM}?record=1")).await.0,
            StatusCode::NOT_FOUND
        );
        let (status, body) = app.post(FORM, json!({"text": "Hello"})).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({"message": "Couldn't submit this form."}));
    }

    #[tokio::test]
    async fn rejects_bad_page_forms_and_navigation_at_mount() {
        let ctx = context().await;
        let form = || PageForm::new(|_| async { Ok(()) });
        let root = || Page::new("settings", "Settings");
        let plain = || form().field(Field::text("subject"));
        let active_admin = || {
            ActiveAdmin::new("Test")
                .open_by_default()
                .locale("vi")
                .resource(products())
        };
        for (broken, expected) in [
            (
                active_admin().page(root().form(plain())),
                "quy tắc phân quyền",
            ),
            (
                active_admin().page(root().authorize(|_, _| async { true }).form(form())),
                "trường có thể chỉnh sửa",
            ),
            (
                active_admin()
                    .page(root())
                    .page(contact(form().field(Field::file("upload")))),
                "upload",
            ),
            (
                active_admin()
                    .page(root())
                    .page(contact(plain().field(Field::text("subject")))),
                "subject",
            ),
            (
                active_admin().page(root()).page(contact(
                    plain().prefill_from("products", &[("price", "subject")]),
                )),
                "ánh xạ",
            ),
            (active_admin().page(contact(plain())), "trang gốc"),
            (
                active_admin()
                    .page(root().subpage("contact"))
                    .page(contact(plain())),
                "trang gốc",
            ),
        ] {
            let error = broken.mount(Router::new(), &ctx).unwrap_err().to_string();
            assert!(error.to_lowercase().contains(expected), "{error}");
        }
    }
}
