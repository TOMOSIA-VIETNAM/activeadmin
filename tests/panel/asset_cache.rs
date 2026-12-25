//! How the interface's files are sent: kept by the browser, and compressed.

use activeadmin::ActiveAdmin;
use activeadmin::Mount;
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use tower::ServiceExt;

use crate::support::{context, App};

async fn fetch(app: &App, url: &str, known: Option<&str>) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder().uri(url);
    if let Some(tag) = known {
        request = request.header(header::IF_NONE_MATCH, tag);
    }
    let request = request.body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, String::from_utf8(body.to_vec()).unwrap())
}

/// The script the page starts with.
async fn script_of(app: &App) -> String {
    let (_, _, page) = fetch(app, "/admin", None).await;
    let start = page.find("/admin/static/js/").unwrap();
    page[start..start + page[start..].find('"').unwrap()].to_string()
}

#[tokio::test]
async fn the_interfaces_files_have_no_hash_in_their_names() {
    let app = App::new().await;
    let script = script_of(&app).await;
    assert!(
        script.ends_with("/index.js") || script.ends_with("/lib-react.js"),
        "{script}"
    );
}

#[tokio::test]
async fn files_at_a_fixed_address_are_sent_again_only_once_changed() {
    let app = App::new().await;
    let script = script_of(&app).await;
    for url in [
        "/admin",
        "/admin/products",
        "/admin/custom.js",
        script.as_str(),
    ] {
        let (status, headers, body) = fetch(&app, url, None).await;
        assert_eq!(status, StatusCode::OK, "{url}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-cache", "{url}");
        assert!(!body.is_empty(), "{url}");

        let tag = headers[header::ETAG].to_str().unwrap();
        // Also among others, and without the mark of a weak one.
        let listed = format!("\"old\", {}", tag.trim_start_matches("W/"));
        for known in [tag, listed.as_str()] {
            let (status, headers, body) = fetch(&app, url, Some(known)).await;
            assert_eq!(status, StatusCode::NOT_MODIFIED, "{url} {known}");
            assert_eq!(headers[header::ETAG], tag);
            assert!(body.is_empty(), "{url}");
        }
        let (status, _, _) = fetch(&app, url, Some("W/\"old\"")).await;
        assert_eq!(status, StatusCode::OK, "{url}");
    }
}

#[tokio::test]
async fn the_bundled_heroicon_catalog_is_served_as_svg() {
    let app = App::new().await;
    let path = "/admin/static/icons/heroicons.svg";
    let (status, headers, body) = fetch(&app, path, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "image/svg+xml");
    assert!(body.contains("<symbol id=\"cube\""));
    assert_eq!(
        body,
        include_str!("../../activeadmin-ui/frontend/public/static/icons/heroicons.svg"),
    );
    let tag = headers[header::ETAG].to_str().unwrap();
    assert_eq!(
        fetch(&app, path, Some(tag)).await.0,
        StatusCode::NOT_MODIFIED
    );
}

#[tokio::test]
async fn a_custom_stylesheet_follows_the_built_styles_on_every_panel_page() {
    let ctx = context().await;
    let styles = r#"main { color: rebeccapurple; &::before { content: "</head>"; } }"#;
    let app = App {
        router: ActiveAdmin::new("Shop")
            .open_by_default()
            .script("window.shopReady = true")
            .style(styles)
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    for path in ["/admin", "/admin/", "/admin/products/1"] {
        let (status, _, html) = fetch(&app, path, None).await;
        assert_eq!(status, StatusCode::OK);
        let built = html.find("/admin/static/css/").unwrap();
        let custom = html.find("/admin/custom.css").unwrap();
        assert!(
            built < custom && custom < html.find("</head>").unwrap(),
            "{html}"
        );
        assert_eq!(html.matches("/admin/custom.css").count(), 1, "{html}");
        assert!(html.find("/admin/custom.js").unwrap() < html.find("/admin/static/js/").unwrap());
        assert!(!html.contains(styles), "{html}");
    }

    let (status, headers, body) = fetch(&app, "/admin/custom.css", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, styles);
    assert_eq!(headers[header::CONTENT_TYPE], "text/css; charset=utf-8");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    let tag = headers[header::ETAG].to_str().unwrap();
    let (status, _, body) = fetch(&app, "/admin/custom.css", Some(tag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());

    let plain = App::new().await;
    let (_, _, html) = fetch(&plain, "/admin", None).await;
    assert!(!html.contains("/admin/custom.css"), "{html}");
    assert_eq!(
        fetch(&plain, "/admin/custom.css", None).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn mount_reports_invalid_styles_in_the_default_language() {
    let ctx = context().await;
    for (locale, styles, expected) in [
        ("en", "  ", "The stylesheet is empty"),
        ("vi", "  ", "Tệp CSS trống"),
        ("en", "main { color tomato; }", "Invalid stylesheet"),
        ("vi", "main { color tomato; }", "CSS không hợp lệ"),
    ] {
        let error = ActiveAdmin::new("Shop")
            .open_by_default()
            .locale(locale)
            .style(styles)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(
            error.contains("`style`") && error.contains(expected),
            "{error}"
        );
    }
}

#[tokio::test]
async fn the_interface_is_compressed_for_a_browser_that_takes_it() {
    let app = App::new().await;
    let plain = fetch(&app, "/admin", None).await.1;
    assert!(!plain.contains_key(header::CONTENT_ENCODING));
    let script = script_of(&app).await;
    for encoding in ["gzip", "br"] {
        let request = Request::builder()
            .uri(&script)
            .header(header::ACCEPT_ENCODING, encoding)
            .body(Body::empty())
            .unwrap();
        let response = app.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.headers()[header::CONTENT_ENCODING], encoding);
        assert_eq!(response.headers()[header::VARY], "accept-encoding");
    }
}
