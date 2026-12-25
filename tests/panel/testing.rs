//! The helpers exercise the same mounted routes and Loco authentication as
//! consumers of the library.

use activeadmin::Mount;
use activeadmin::{
    testing::{ActionRequest, Client},
    ActiveAdmin, CustomAction, Field, Id, Rows,
};
use axum::{http::StatusCode, Router};
use loco_rs::config::{JWTLocation, JWTLocationConfig};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Map, Value};

use crate::support::{categories_resource, context, products, products_resource};

fn active_admin() -> ActiveAdmin {
    let action = CustomAction::with_context("publish", "Publish", |action| async move {
        Ok(format!(
            "{} published {} with {}",
            action.user_pid, action.ids[0], action.input["note"],
        ))
    })
    .field(Field::text("note").required())
    .confirm_text("PUBLISH")
    .allowed_if(|_, pid| async move { pid == "admin" });

    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(categories_resource())
        .resource(
            products_resource()
                .action(action)
                .rows(|_, pid| async move {
                    if pid == "admin" {
                        Rows::All
                    } else {
                        Condition::all().add(products::Column::Price.lt(100)).into()
                    }
                }),
        )
        .authorize(|_, pid| async move { pid == "admin" || pid == "staff" })
}

#[tokio::test]
async fn client_mount_uses_the_configured_base() {
    let ctx = context().await;
    let client = Client::mount(active_admin().path("/staff/office/"), &ctx)
        .unwrap()
        .as_user("admin");
    let (status, _) = client.list("categories", &[]).await.unwrap();
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn client_uses_mounted_list_create_and_action_routes() {
    let ctx = context().await;
    let client = Client::mount(active_admin(), &ctx).unwrap();
    let admin = client.clone().as_user("admin");
    let staff = client.clone().as_user("staff");
    let create = |name, price| json!({ "name": name, "price": price, "status": "draft" });
    for (name, price) in [("Mouse & keyboard", 10), ("Private", 100)] {
        let (status, _) = admin.create("products", create(name, price)).await.unwrap();
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, visible) = staff
        .list("products", &[("q", "Mouse & keyboard")])
        .await
        .unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(visible["total"], 1);
    assert_eq!(visible["rows"][0]["name"], "Mouse & keyboard");
    assert_eq!(staff.list("products", &[]).await.unwrap().1["total"], 1);
    assert_eq!(admin.list("products", &[]).await.unwrap().1["total"], 2);
    assert_eq!(
        client.list("products", &[]).await.unwrap().0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .as_user("stranger")
            .list("products", &[])
            .await
            .unwrap()
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        admin.create("products", json!({})).await.unwrap().0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, body) = admin.create("products", json!([])).await.unwrap();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.is_string());

    let id: Id = serde_json::from_value(visible["rows"][0]["id"].clone()).unwrap();
    let ids = [id];
    let input = || Map::from_iter([("note".to_string(), json!("ready"))]);
    let action = || ActionRequest {
        ids: &ids,
        input: input(),
        confirmation: "PUBLISH",
    };
    let (status, response) = admin.action("products", "publish", action()).await.unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        response["message"],
        format!("admin published {id} with \"ready\"")
    );
    assert_eq!(
        staff
            .action("products", "publish", action())
            .await
            .unwrap()
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, response) = admin
        .action(
            "products",
            "publish",
            ActionRequest {
                confirmation: "",
                ..action()
            },
        )
        .await
        .unwrap();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(response["errors"]["_confirmation"].is_string());
}

#[tokio::test]
async fn client_respects_loco_token_locations_and_requested_language() {
    let mut ctx = context().await;
    for location in [
        JWTLocationConfig::Single(JWTLocation::Cookie {
            name: "panel_token".into(),
        }),
        JWTLocationConfig::Multiple(vec![
            JWTLocation::Query {
                name: "panel token".into(),
            },
            JWTLocation::Bearer,
        ]),
    ] {
        ctx.config
            .auth
            .as_mut()
            .unwrap()
            .jwt
            .as_mut()
            .unwrap()
            .location = Some(location);
        let router = active_admin().mount(Router::new(), &ctx).unwrap();
        let client = Client::new(router, &ctx).as_user("admin");
        let (status, list) = client.list("products", &[("q", "a+b & c")]).await.unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list["total"], 0);
        let (status, english) = client.create("products", json!({})).await.unwrap();
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let (status, vietnamese) = client
            .locale("vi")
            .create("products", json!({}))
            .await
            .unwrap();
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(vietnamese["errors"]["name"]
            .as_str()
            .unwrap()
            .contains("không được để trống"));
        assert_ne!(english["errors"]["name"], vietnamese["errors"]["name"]);
    }
}

#[tokio::test]
async fn setup_returns_mount_errors_and_localizes_client_errors() {
    let mut ctx = context().await;
    let wrong = ActiveAdmin::new("Test").open_by_default().per_page(0);
    let error = Client::mount(wrong, &ctx)
        .err()
        .expect("unexpectedly mounted");
    assert!(error.to_string().contains("per_page"), "{error}");

    ctx.config.auth = None;
    let client = Client::mount(active_admin(), &ctx).unwrap();
    let (status, _) = client.list("products", &[]).await.unwrap();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for (locale, expected) in [
        ("en", "Set up Loco JWT authentication"),
        ("vi", "Hãy thiết lập xác thực JWT"),
    ] {
        let error = client
            .clone()
            .locale(locale)
            .as_user("admin")
            .list("products", &[])
            .await
            .unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
    let response = Client::new(Router::new(), &ctx)
        .list("products", &[])
        .await
        .unwrap();
    assert_eq!(response, (StatusCode::NOT_FOUND, Value::Null));
}
