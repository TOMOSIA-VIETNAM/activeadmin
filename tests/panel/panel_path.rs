//! Mounting the same panel under a different path.

use std::sync::{atomic::AtomicBool, Arc};

use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
    routing::get,
    Router,
};
use stationmaster::{Csp, Station};
use tower::ServiceExt;

use crate::{
    custom_auth,
    support::{context, station, App},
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
async fn nested_mount_moves_pages_api_and_assets_together() {
    let ctx = context().await;
    let base = "/staff/backoffice";
    let app = App {
        router: station()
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
        assert!(html.contains(&format!("data-stationmaster-path=\"{base}\"")));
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
        router: custom_auth::station()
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
        router: tenancy::station(Arc::new(AtomicBool::new(true)))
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
        router: station()
            .path("/")
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, _, html) = fetch(&app, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("data-stationmaster-path=\"\""));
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
        let err = station()
            .path(path)
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Invalid panel path"), "{path:?}: {err}");
    }
    let err = station()
        .locale("vi")
        .path("bad")
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Đường dẫn panel"), "{err}");
}
