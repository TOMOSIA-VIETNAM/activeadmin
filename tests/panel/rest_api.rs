//! A client credential limits the versioned API in addition to panel rules.

use activeadmin::Mount;
use std::sync::{atomic::AtomicBool, Arc};

use activeadmin::{Action, ActiveAdmin, Field, Resource, RestApi, RestToken, Rows};
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use loco_rs::auth::jwt::JWT;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::{
    mfa::admin_mfa,
    support::{categories_resource, context, item, products, SECRET},
    tenancy,
};

const ALL: &[Action] = &[Action::Read, Action::Create, Action::Update, Action::Delete];
const READ: &[Action] = &[Action::Read];
const BASE: &str = "/backoffice/api/v1";
const PRODUCTS: &str = "/backoffice/api/v1/resources/products";

fn credentials() -> RestApi {
    RestApi::new(|_, token| async move {
        let identity = match token.as_str() {
            "root-token" => RestToken::new("admin").allow("products", ALL),
            "staff-token" => RestToken::new("staff").allow("products", ALL),
            "read-token" => RestToken::new("staff").allow("products", READ),
            "no-grants" => RestToken::new("staff"),
            "outsider" => RestToken::new("stranger").allow("products", ALL),
            _ => return None,
        };
        Some(identity.session("verified-session"))
    })
    .resource("products", ALL)
}

pub(super) fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("REST tests")
        .open_by_default()
        .path("/backoffice")
        .locales(&["en", "vi"])
        .authorize(|_, pid| async move { pid == "admin" || pid == "staff" })
        .resource(categories_resource())
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").required())
                .field(Field::number("price").visible_if(|_, pid| async move { pid == "admin" }))
                .field(Field::text("status").hide_on_show())
                .field(Field::textarea("description").hide_on_index())
                .field(Field::belongs_to("category_id", "categories", "name"))
                .rows(|_, pid| async move {
                    if pid == "admin" {
                        Rows::All
                    } else {
                        Condition::all()
                            .add(products::Column::Status.eq("draft"))
                            .into()
                    }
                })
                .authorize(
                    |_, pid, action| async move { pid == "admin" || action != Action::Delete },
                )
                .authorize_record(|_, _, action, row| async move {
                    action != Action::Delete || row["name"] != "Locked"
                })
                .before_save(|mut saving| async move {
                    saving.set("description", format!("written by {}", saving.user_pid));
                    Ok(saving)
                }),
        )
}

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    auth: Option<&str>,
    body: Option<Value>,
    locale: Option<&str>,
) -> (StatusCode, HeaderMap, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = auth {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(locale) = locale {
        request = request.header("x-locale", locale);
    }
    let body = if let Some(body) = body {
        request = request.header(header::CONTENT_TYPE, "application/json");
        Body::from(body.to_string())
    } else {
        Body::empty()
    };
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&body).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn rest_crud_reuses_rows_access_projection_and_write_hooks() {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    ctx.db
        .execute(&schema.create_table_from_entity(crate::support::admin_changes::Entity))
        .await
        .unwrap();
    let app = active_admin().rest_api(credentials())
        .history::<crate::support::admin_changes::Entity, crate::support::admin_changes::ActiveModel>()
        .mount(Router::new(), &ctx).unwrap();
    let root = Some("root-token");
    let staff = Some("staff-token");
    let (status, _, created) = call(
        &app,
        "POST",
        PRODUCTS,
        root,
        Some(item("One", "draft")),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["description"], "written by admin");
    let record = format!("{PRODUCTS}/{}", created["id"]);
    let (status, _, other) = call(
        &app,
        "POST",
        PRODUCTS,
        root,
        Some(item("Private", "published")),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{other}");
    let private = format!("{PRODUCTS}/{}", other["id"]);

    let (status, headers, list) = call(
        &app,
        "GET",
        &format!("{PRODUCTS}?page=1&per_page=20"),
        staff,
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(list["total"], 1);
    assert_eq!(list["rows"][0]["name"], "One");
    assert!(list["rows"][0].get("price").is_none());
    assert!(list["rows"][0].get("description").is_none());
    assert!(list["rows"][0].get("_can").is_none());
    let (_, _, row) = call(&app, "GET", &record, staff, None, None).await;
    assert!(row.get("status").is_none());
    assert_eq!(row["description"], "written by admin");
    assert_eq!(
        call(&app, "GET", &private, staff, None, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &app,
            "PATCH",
            &private,
            staff,
            Some(json!({"name": "Changed"})),
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    let (status, _, body) = call(
        &app,
        "PATCH",
        &record,
        staff,
        Some(json!({"price": 99, "_nested": {}})),
        Some("vi"),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["errors"]["price"]
        .as_str()
        .unwrap()
        .contains("Không thể ghi"));
    assert!(body["errors"]["_nested"].is_string());
    let (status, _, body) = call(
        &app,
        "PATCH",
        &record,
        staff,
        Some(json!({"name": "Locked"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["description"], "written by staff");
    assert_eq!(
        call(&app, "DELETE", &record, staff, None, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "DELETE", &record, root, None, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            &app,
            "PATCH",
            &record,
            Some("read-token"),
            Some(json!({"name": "No"})),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            &app,
            "PATCH",
            &record,
            root,
            Some(json!({"name": "Unlocked"})),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "DELETE", &record, root, None, None).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "GET", &record, root, None, None).await.0,
        StatusCode::NOT_FOUND
    );

    let jwt = JWT::new(SECRET)
        .generate_token(3600, "admin".into(), Default::default())
        .unwrap();
    let original = format!("/backoffice/api/resources/products/{}/history", other["id"]);
    let (status, _, history) = call(&app, "GET", &original, Some(&jwt), None, None).await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert!(!history.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn patch_requires_the_version_advertised_in_openapi() {
    let ctx = context().await;
    let app = ActiveAdmin::new("Versioned products")
        .open_by_default()
        .path("/backoffice")
        .authorize(|_, _| async { true })
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name"))
                .field(Field::text("status"))
                .lock_version("price"),
        )
        .rest_api(credentials())
        .mount(Router::new(), &ctx)
        .unwrap();
    let auth = Some("root-token");
    let (status, _, created) = call(
        &app,
        "POST",
        PRODUCTS,
        auth,
        Some(json!({"name": "One", "status": "draft"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let record = format!("{PRODUCTS}/{}", created["id"]);
    let version = &created["_version"];
    let (status, _, body) = call(
        &app,
        "PATCH",
        &record,
        auth,
        Some(json!({"name": "Missing"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["message"]
        .as_str()
        .unwrap()
        .contains("someone else changed"));
    let (status, _, updated) = call(
        &app,
        "PATCH",
        &record,
        auth,
        Some(json!({"name": "Updated", "_version": version})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_ne!(&updated["_version"], version);
    let (status, _, _) = call(
        &app,
        "PATCH",
        &record,
        auth,
        Some(json!({"name": "Stale", "_version": version})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, _, spec) = call(
        &app,
        "GET",
        &format!("{BASE}/openapi.json"),
        auth,
        None,
        None,
    )
    .await;
    let request_body = &spec["paths"]["/resources/products/{id}"]["patch"]["requestBody"];
    assert_eq!(
        request_body["content"]["application/json"]["schema"]["required"],
        json!(["_version"])
    );
}

#[tokio::test]
async fn contracts_and_credentials_are_scoped_and_uncached() {
    let ctx = context().await;
    let off = active_admin().mount(Router::new(), &ctx).unwrap();
    let schema = format!("{BASE}/openapi.json");
    assert_eq!(
        call(&off, "GET", &schema, Some("root-token"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    let app = active_admin()
        .rest_api(credentials())
        .mount(Router::new(), &ctx)
        .unwrap();
    let (status, headers, _) = call(&app, "GET", &schema, None, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(headers[header::WWW_AUTHENTICATE], "Bearer");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let jwt = JWT::new(SECRET)
        .generate_token(3600, "admin".into(), Default::default())
        .unwrap();
    assert_eq!(
        call(&app, "GET", PRODUCTS, Some(&jwt), None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/backoffice/api/meta",
            Some("root-token"),
            None,
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, "GET", PRODUCTS, Some("outsider"), None, None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, _, body) = call(&app, "GET", PRODUCTS, Some("no-grants"), None, Some("vi")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body["message"]
        .as_str()
        .unwrap()
        .contains("không cấp quyền"));
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("{BASE}/resources/categories"),
            Some("root-token"),
            None,
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("{PRODUCTS}?trashed=1"),
            Some("root-token"),
            None,
            None
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    let (status, _, spec) = call(&app, "GET", &schema, Some("read-token"), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(spec["openapi"], "3.1.1");
    assert_eq!(spec["servers"][0]["url"], BASE);
    let paths = spec["paths"].as_object().unwrap();
    assert_eq!(paths.len(), 2);
    assert!(paths["/resources/products"].get("post").is_none());
    let show = &paths["/resources/products/{id}"];
    assert!(show.get("patch").is_none());
    let properties =
        &show["get"]["responses"]["200"]["content"]["application/json"]["schema"]["properties"];
    assert!(properties.get("price").is_none());
    assert!(properties.get("status").is_none());
    assert!(properties.get("description").is_some());

    let (_, _, vietnamese) = call(&app, "GET", &schema, Some("read-token"), None, Some("vi")).await;
    assert_eq!(
        vietnamese["paths"]["/resources/products"]["get"]["responses"]["200"]["description"],
        "Trang bản ghi"
    );

    let (_, _, spec) = call(&app, "GET", &schema, Some("root-token"), None, None).await;
    assert!(spec["paths"]["/resources/products"]["post"]["requestBody"].is_object());
    assert!(spec["paths"]["/resources/products/{id}"]["delete"]["responses"]["204"].is_object());
}

#[tokio::test]
async fn tenant_binding_and_membership_are_both_required() {
    let ctx = tenancy::identity().await;
    let api = RestApi::new(|_, token| async move {
        match token.as_str() {
            "north-token" => Some(
                RestToken::new("staff")
                    .tenant("north")
                    .allow("products", READ),
            ),
            "south-token" => Some(
                RestToken::new("staff")
                    .tenant("south")
                    .allow("products", READ),
            ),
            _ => None,
        }
    })
    .resource("products", READ);
    let app = tenancy::active_admin(Arc::new(AtomicBool::new(true)))
        .await
        .rest_api(api)
        .mount(Router::new(), &ctx)
        .unwrap();
    let north = "/admin/api/v1/tenants/north/resources/products";
    let south = "/admin/api/v1/tenants/south/resources/products";
    assert_eq!(
        call(&app, "GET", north, Some("north-token"), None, None)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "GET", south, Some("north-token"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, "GET", south, Some("south-token"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/admin/api/v1/resources/products",
            Some("north-token"),
            None,
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_token_does_not_replace_the_panels_mfa_gate() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_mfa::Entity))
        .await
        .unwrap();
    let app = active_admin()
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .require_mfa()
        .rest_api(credentials())
        .mount(Router::new(), &ctx)
        .unwrap();
    let (status, _, body) = call(&app, "GET", PRODUCTS, Some("root-token"), None, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["mfa"], "setup");
}

#[tokio::test]
async fn mount_rejects_invalid_rest_declarations() {
    let ctx = context().await;
    let api = || RestApi::new(|_, _| async { None });
    for (api, locale, message) in [
        (api(), "en", "needs at least one exposed resource"),
        (api().resource("{products}", READ), "en", "needs a URL name"),
        (
            api().resource("unknown", READ),
            "vi",
            "chỉ khai báo một lần",
        ),
        (
            api().resource("products", &[Action::Update]),
            "en",
            "needs Read",
        ),
        (
            credentials().resource("products", READ),
            "en",
            "must name a registered resource once",
        ),
        (
            api().resource("products", &[Action::Read, Action::Read]),
            "en",
            "unique, supported operations",
        ),
    ] {
        let error = active_admin()
            .locale(locale)
            .rest_api(api)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[tokio::test]
async fn open_panels_are_told_of_what_the_api_writes() {
    let (realtime, announced) = crate::support::announcements();
    let app = active_admin()
        .rest_api(credentials())
        .realtime_with(realtime)
        .mount(Router::new(), &context().await)
        .unwrap();
    let (status, _, created) = call(
        &app,
        "POST",
        PRODUCTS,
        Some("root-token"),
        Some(item("One", "draft")),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(announced.take(), [format!("products/{}", created["id"])]);
}
