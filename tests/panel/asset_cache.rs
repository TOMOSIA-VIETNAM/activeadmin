//! How the interface's files are sent: kept by the browser, and compressed.

use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
};
use tower::ServiceExt;

use crate::support::App;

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

#[tokio::test]
async fn hashed_files_are_kept_for_good() {
    let app = App::new().await;
    let (_, _, page) = fetch(&app, "/admin", None).await;
    let start = page.find("/admin/static/js/").unwrap();
    let script = &page[start..start + page[start..].find('"').unwrap()];
    let (status, headers, _) = fetch(&app, script, None).await;
    assert_eq!(status, StatusCode::OK, "{script}");
    assert_eq!(
        headers[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
}

#[tokio::test]
async fn files_at_a_fixed_address_are_sent_again_only_once_changed() {
    let app = App::new().await;
    for url in ["/admin", "/admin/products", "/admin/custom.js"] {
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
async fn the_interface_is_compressed_for_a_browser_that_takes_it() {
    let app = App::new().await;
    let plain = fetch(&app, "/admin", None).await.1;
    assert!(!plain.contains_key(header::CONTENT_ENCODING));
    let (_, _, page) = fetch(&app, "/admin", None).await;
    let start = page.find("/admin/static/js/").unwrap();
    let script = &page[start..start + page[start..].find('"').unwrap()];
    for encoding in ["gzip", "br"] {
        let request = Request::builder()
            .uri(script)
            .header(header::ACCEPT_ENCODING, encoding)
            .body(Body::empty())
            .unwrap();
        let response = app.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.headers()[header::CONTENT_ENCODING], encoding);
        assert_eq!(response.headers()[header::VARY], "accept-encoding");
    }
}
