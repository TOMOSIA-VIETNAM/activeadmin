use activeadmin::Context;
use activeadmin::{ActiveAdmin, Identity};
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Method, Request, StatusCode},
    Router,
};
use loco_rs::auth::jwt::JWT;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::support::{categories_resource, context, products_resource, SECRET};

const META: &str = "/admin/api/meta";
const CATEGORIES: &str = "/admin/api/resources/categories";

async fn resolve(_: Context, headers: HeaderMap) -> Option<Identity> {
    // The fixture stands in for a lookup of unexpired sessions in the host app.
    let session = headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|cookie| cookie.trim().strip_prefix("host_session="))?;
    match session {
        "session-one" | "session-two" => Some(Identity::session("admin", session)),
        "staff" => Some(Identity::session("staff", session)),
        "missing-session-id" => Some("admin".to_string().into()),
        _ => None,
    }
}

pub(super) fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Host panel")
        .locales(&["en", "vi"])
        .authenticate(resolve)
        .auth_paths("/sign-in", "/sign-out")
        .authorize(|_, pid| async move { pid == "admin" })
        .resource(categories_resource())
        .resource(products_resource())
}

async fn call(
    router: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let body = body.map_or_else(Body::empty, |value| Body::from(value.to_string()));
    let response = router
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn custom_sessions_authenticate_and_apply_the_same_access_rules() {
    let mut ctx = context().await;
    ctx.config.auth = None;
    let panel = active_admin().mount(Router::new(), &ctx).unwrap();
    for (cookie, expected) in [
        ("host_session=session-one", StatusCode::OK),
        ("host_session=expired", StatusCode::UNAUTHORIZED),
        ("host_session=staff", StatusCode::FORBIDDEN),
        ("unrelated=session-one", StatusCode::UNAUTHORIZED),
    ] {
        let (status, headers, _) =
            call(&panel, Method::GET, META, &[("cookie", cookie)], None).await;
        assert_eq!(status, expected);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    }

    let (status, _, locale) = call(&panel, Method::GET, "/admin/api/locale", &[], None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        locale["auth"],
        json!({"login":"/sign-in","logout":"/sign-out"})
    );
    assert_eq!(
        locale["messages"]["login.host_sign_in"],
        "Continue to sign in"
    );
    let (_, _, vi) = call(
        &panel,
        Method::GET,
        "/admin/api/locale",
        &[("x-locale", "vi")],
        None,
    )
    .await;
    assert_eq!(vi["messages"]["login.host_sign_in"], "Tiếp tục đăng nhập");

    // A custom authenticator returning None never falls back to the Loco JWT.
    let jwt_ctx = context().await;
    let default = crate::support::active_admin()
        .mount(Router::new(), &jwt_ctx)
        .unwrap();
    let custom = active_admin().mount(Router::new(), &jwt_ctx).unwrap();
    let token = JWT::new(SECRET)
        .generate_token(3600, "admin".into(), Default::default())
        .unwrap();
    let bearer = format!("Bearer {token}");
    for (router, status) in [
        (&default, StatusCode::OK),
        (&custom, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(
            call(
                router,
                Method::GET,
                META,
                &[("authorization", &bearer)],
                None
            )
            .await
            .0,
            status
        );
    }
}

#[tokio::test]
async fn custom_session_writes_require_the_panel_request_header_and_origin() {
    let panel = active_admin()
        .mount(Router::new(), &context().await)
        .unwrap();
    let cookie = ("cookie", "host_session=session-one");
    let marker = ("x-activeadmin-request", "1");
    let post = || Some(json!({"name": "Supplies"}));
    for headers in [
        &[cookie][..],
        &[cookie, marker, ("sec-fetch-site", "cross-site")],
        &[cookie, marker, ("sec-fetch-site", "same-site")],
    ] {
        let (status, _, _) = call(&panel, Method::POST, CATEGORIES, headers, post()).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (_, _, list) = call(&panel, Method::GET, CATEGORIES, &[cookie], None).await;
    assert_eq!(list["rows"], json!([]));
    let (status, _, _) = call(
        &panel,
        Method::POST,
        CATEGORIES,
        &[cookie, marker, ("sec-fetch-site", "same-origin")],
        post(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    // Scripts written before may send the name it had.
    let old = ("x-station-request", "1");
    for (headers, expected) in [
        (&[cookie, old][..], StatusCode::CREATED),
        (
            &[cookie, old, ("sec-fetch-site", "cross-site")],
            StatusCode::FORBIDDEN,
        ),
    ] {
        let body = Some(json!({"name": "Paper"}));
        let (status, _, _) = call(&panel, Method::POST, CATEGORIES, headers, body).await;
        assert_eq!(status, expected);
    }
}

#[tokio::test]
async fn mfa_proof_is_bound_to_the_verified_host_session() {
    use super::mfa::{admin_mfa, code};

    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_mfa::Entity))
        .await
        .unwrap();
    let panel = active_admin()
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .require_mfa()
        .mount(Router::new(), &ctx)
        .unwrap();
    let signed = [
        ("cookie", "host_session=session-one"),
        ("x-activeadmin-request", "1"),
    ];
    let (status, _, setup) =
        call(&panel, Method::POST, "/admin/api/mfa/setup", &signed, None).await;
    assert_eq!(status, StatusCode::OK);
    let current = code(setup["secret"].as_str().unwrap(), 0);
    let (status, _, enabled) = call(
        &panel,
        Method::POST,
        "/admin/api/mfa/enable",
        &signed,
        Some(json!({"code": current})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let proof = ("x-mfa-token", enabled["token"].as_str().unwrap());
    assert_eq!(
        call(&panel, Method::GET, META, &[signed[0], proof], None)
            .await
            .0,
        StatusCode::OK
    );
    let (status, _, same_user) = call(
        &panel,
        Method::GET,
        META,
        &[("cookie", "host_session=session-two"), proof],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(same_user["mfa"], "verify");
    let (status, _, _) = call(
        &panel,
        Method::GET,
        META,
        &[("cookie", "host_session=missing-session-id"), proof],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn malformed_custom_auth_configuration_fails_at_mount() {
    use super::mfa::admin_mfa;

    let mut ctx = context().await;
    ctx.config.auth = None;
    for (active_admin, reason) in [
        (
            ActiveAdmin::new("Test").authenticate(resolve),
            "needs sign-in and sign-out",
        ),
        (
            ActiveAdmin::new("Test").auth_paths("/sign-in", "/sign-out"),
            "needs `ActiveAdmin::authenticate`",
        ),
        (
            active_admin().auth_paths("//other.example/sign-in", "/sign-out"),
            "same-origin",
        ),
        (
            active_admin().auth_paths("/sign-in", "/\\other.example"),
            "same-origin",
        ),
        (active_admin().auth_paths("/sign-in", ""), "same-origin"),
        (
            active_admin().mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>(),
            "needs a signing key",
        ),
    ] {
        let result = active_admin.mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}

#[tokio::test]
async fn an_explicit_signing_key_lets_custom_auth_use_mfa_without_a_jwt_secret() {
    use super::mfa::admin_mfa;

    let mut ctx = context().await;
    ctx.config.auth = None;
    let with_mfa = || active_admin().mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>();

    assert!(with_mfa()
        .signing_key("a signing key of the host's own")
        .mount(Router::new(), &ctx)
        .is_ok());
    for blank in ["", "   "] {
        let result = with_mfa().signing_key(blank).mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains("needs a signing key")),
            "{result:?}"
        );
    }
}

/// A context as a host that is not on Loco would build it: no `AppContext`
/// anywhere in it.
async fn bare_context() -> Context {
    let app = context().await;
    Context::new(
        app.db.clone(),
        Context::from(&app).storage,
        activeadmin::Environment::Test,
        (),
    )
}

#[tokio::test]
async fn mount_with_serves_a_panel_for_a_host_that_has_no_loco_app_context() {
    let panel = active_admin()
        .mount_with(Router::new(), bare_context().await)
        .unwrap();
    let session = [("cookie", "host_session=session-one")];

    let (status, _, meta) = call(&panel, Method::GET, META, &session, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(meta["resources"].as_array().unwrap().len(), 2);
    let (status, _, _) = call(&panel, Method::GET, META, &[], None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = call(
        &panel,
        Method::GET,
        META,
        &[("cookie", "host_session=staff")],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn mount_with_needs_something_that_signs_users_in() {
    let result: Result<Router, activeadmin::Error> = ActiveAdmin::new("Test")
        .authorize(|_, _| async { true })
        .mount_with(Router::new(), bare_context().await);

    assert!(
        matches!(&result, Err(error) if error.to_string().contains("nothing signs users in")),
        "{result:?}"
    );
}
