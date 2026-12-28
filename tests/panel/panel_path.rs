//! Mounting the same panel under a different path.

use activeadmin::Mount;
use std::sync::{atomic::AtomicBool, Arc};

use activeadmin::{ActiveAdmin, Appearance, Change, Csp, Rows};
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
    routing::get,
    Router,
};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;
use tower::ServiceExt;

use crate::{
    custom_auth,
    support::{active_admin, admin_changes, categories_resource, context, products_resource, App},
    tenancy,
};

async fn fetch(app: &App, path: &str) -> (StatusCode, HeaderMap, String) {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    (
        parts.status,
        parts.headers,
        String::from_utf8(body.to_vec()).unwrap(),
    )
}

#[tokio::test]
async fn panels_share_a_router_but_keep_their_assets_policies_and_history() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let admin = active_admin()
        .script("window.adminPanel = true;")
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .audit_log(|_, _| async { true });
    let seller = ActiveAdmin::new("Seller")
        .open_by_default()
        .path("/seller/")
        .locale("vi")
        .appearance(Appearance::dark())
        .script("window.sellerPanel = true;")
        .resource(categories_resource())
        .resource(products_resource().rows(|_, pid| async move {
            if pid == "vendor" {
                Rows::None
            } else {
                Rows::All
            }
        }))
        .authorize(|_, pid| async move { pid == "seller" || pid == "vendor" })
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .audit_log(|_, _| async { true });
    let app = App {
        router: seller
            .mount(admin.mount(Router::new(), &ctx).unwrap(), &ctx)
            .unwrap(),
    };

    for (base, script, locale) in [
        ("/admin", "window.adminPanel = true;", "en"),
        ("/seller", "window.sellerPanel = true;", "vi"),
    ] {
        let (status, _, html) = fetch(&app, &format!("{base}/products/1")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains(&format!("data-activeadmin-path=\"{base}\"")));
        assert!(html.contains(&format!("{base}/static/js/index.js")));
        assert!(fetch(&app, &format!("{base}/custom.js"))
            .await
            .2
            .contains(script));
        assert_eq!(
            fetch(&app, &format!("{base}/static/js/index.js")).await.0,
            StatusCode::OK
        );
        let (_, catalog) = app
            .send("GET", &format!("{base}/api/locale"), None, None, None)
            .await;
        assert_eq!(catalog["locale"], locale);
    }
    assert!(fetch(&app, "/seller")
        .await
        .2
        .contains("data-theme=\"dark\""));
    assert_eq!(
        app.as_user("seller", "GET", "/admin/api/meta", None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.get("/seller/api/meta").await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        app.as_user("seller", "GET", "/seller/api/meta", None)
            .await
            .1["title"],
        "Seller"
    );

    let id = app.product("Pencil", 1).await;
    let admin_record = format!("/admin/api/resources/products/{id}");
    let seller_record = format!("/seller/api/resources/products/{id}");
    assert_eq!(
        app.as_user("vendor", "GET", &seller_record, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.as_user("seller", "PATCH", &seller_record, Some(json!({"price":2})))
            .await
            .0,
        StatusCode::OK
    );
    Change::new("products", id, "update")
        .panel_path("/seller/")
        .by("import")
        .field("price", 2, 3)
        .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
        .await
        .unwrap();

    let (_, admin_history) = app.get(&format!("{admin_record}/history")).await;
    assert_eq!(
        admin_history.as_array().unwrap().len(),
        1,
        "{admin_history}"
    );
    assert_eq!(admin_history[0]["action"], "create");
    let (_, seller_history) = app
        .as_user("seller", "GET", &format!("{seller_record}/history"), None)
        .await;
    assert_eq!(
        seller_history.as_array().unwrap().len(),
        2,
        "{seller_history}"
    );
    assert_eq!(seller_history[0]["user"], "import");
    assert_eq!(seller_history[1]["user"], "seller");
    assert_eq!(
        app.get("/admin/api/history").await.1["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        app.as_user("seller", "GET", "/seller/api/history", None)
            .await
            .1["entries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let (_, restricted) = app
        .as_user("vendor", "GET", "/seller/api/history", None)
        .await;
    assert_eq!(restricted["entries"], json!([]));
}

#[tokio::test]
async fn mount_reports_registered_routes_in_the_panels_language() {
    let ctx = context().await;
    let first = active_admin().mount(Router::new(), &ctx).unwrap();
    let error = active_admin()
        .path("/admin/")
        .locale("vi")
        .mount(first, &ctx)
        .unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("Đường dẫn panel /admin trùng"),
        "{message}"
    );
}

#[tokio::test]
async fn nested_mount_moves_pages_api_and_assets_together() {
    let ctx = context().await;
    let base = "/staff/backoffice";
    let app = App {
        router: active_admin()
            .path("/staff/backoffice/")
            .csp(Csp::strict())
            .script("window.demo = true;")
            .style("main { color: rebeccapurple; }")
            .mount(
                Router::new().route("/status", get(|| async { "Host" })),
                &ctx,
            )
            .unwrap(),
    };

    for path in ["", "/", "/products/42/edit"] {
        let (status, headers, html) = fetch(&app, &format!("{base}{path}")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));
        assert!(html.contains(&format!("data-activeadmin-path=\"{base}\"")));
        assert!(!html.contains("/admin/"));
        for asset in [
            "static/theme.js",
            "static/js/index.js",
            "static/css/index.css",
            "custom.js",
            "custom.css",
        ] {
            assert!(html.contains(&format!("{base}/{asset}")), "{asset}");
        }
    }
    for (asset, content_type) in [
        ("static/theme.js", "text/javascript"),
        ("static/js/index.js", "text/javascript"),
        ("static/css/index.css", "text/css"),
        ("static/icons/heroicons.svg", "image/svg+xml"),
        ("custom.js", "text/javascript"),
        ("custom.css", "text/css"),
    ] {
        let (status, headers, body) = fetch(&app, &format!("{base}/{asset}")).await;
        assert_eq!(status, StatusCode::OK, "{asset}");
        assert!(headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with(content_type));
        assert!(!body.is_empty());
    }

    for lang in ["en", "vi"] {
        let (status, messages) = app
            .send("GET", &format!("{base}/api/locale"), None, None, Some(lang))
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(messages["locale"], lang);
    }
    assert_eq!(app.get(&format!("{base}/api/meta")).await.0, StatusCode::OK);
    for path in [
        "/admin",
        "/admin/api/meta",
        "/admin/static/theme.js",
        "/staff/backoffice-extra",
        "/staff/backoffice/api/missing",
        "/staff/backoffice/static/missing.js",
    ] {
        assert_eq!(fetch(&app, path).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(fetch(&app, "/status").await.2, "Host");
}

#[tokio::test]
async fn custom_paths_keep_the_api_cache_policies() {
    let ctx = context().await;
    let app = App {
        router: custom_auth::active_admin()
            .path("/office")
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, headers, _) = fetch(&app, "/office/api/meta").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        fetch(&app, "/office").await.1[header::CACHE_CONTROL],
        "no-cache"
    );

    let ctx = tenancy::identity().await;
    let app = App {
        router: tenancy::active_admin(Arc::new(AtomicBool::new(true)))
            .await
            .path("/office")
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, headers, _) = app
        .raw(
            "GET",
            "/office/api/tenants/north/resources/products",
            "admin",
            vec![],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
}

#[tokio::test]
async fn root_mount_has_absolute_assets() {
    let app = App {
        router: active_admin()
            .path("/")
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, _, html) = fetch(&app, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("data-activeadmin-path=\"\""));
    assert!(html.contains("src=\"/static/js/index.js\""));
    assert_eq!(fetch(&app, "/static/theme.js").await.0, StatusCode::OK);
    assert_eq!(fetch(&app, "/api/locale").await.0, StatusCode::OK);
}

#[tokio::test]
async fn mount_rejects_non_literal_panel_paths_in_the_default_language() {
    let ctx = context().await;
    for path in [
        "",
        "admin",
        "https://example.com/admin",
        "//example.com/admin",
        "/office//",
        "/office/../admin",
        "/./admin",
        "/office/{name}",
        "/office/{*all}",
        "/office?x=1",
        "/office#menu",
        "/office space",
        "/office%2fstaff",
        "/office\\staff",
    ] {
        let err = active_admin()
            .path(path)
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Invalid panel path"), "{path:?}: {err}");
    }
    let err = active_admin()
        .locale("vi")
        .path("bad")
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Đường dẫn panel"), "{err}");
}
