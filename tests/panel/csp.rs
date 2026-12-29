//! A Content Security Policy for the panel's pages.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Csp};
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use tower::ServiceExt;

use crate::support::{context, App};

async fn app_with(active_admin: ActiveAdmin) -> App {
    let ctx = context().await;
    App {
        router: active_admin
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    }
}

async fn fetch(app: &App, url: &str) -> (StatusCode, HeaderMap, String) {
    let request = Request::builder().uri(url).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, String::from_utf8(body.to_vec()).unwrap())
}

fn policy(headers: &HeaderMap) -> String {
    headers[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_string()
}

/// The nonce the page offers, where the editors look for it.
fn nonce_in(page: &str) -> String {
    let tag = "<meta name=\"csp-nonce\" content=\"";
    let at = page.find(tag).unwrap() + tag.len();
    page[at..at + page[at..].find('"').unwrap()].to_string()
}

#[tokio::test]
async fn pages_carry_a_policy_that_lets_nothing_inline_run() {
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .script("window.activeadmin.field('x', () => null);")
        .style("body { color: red }")
        .csp(Csp::strict());
    let app = app_with(active_admin).await;
    for url in ["/admin", "/admin/products", "/admin/products/1/edit"] {
        let (status, headers, page) = fetch(&app, url).await;
        assert_eq!(status, StatusCode::OK, "{url}");
        let policy = policy(&headers);
        assert!(!policy.contains("unsafe-"), "{policy}");
        assert!(policy.contains("script-src 'self';"), "{policy}");
        assert!(policy.contains("default-src 'none'"), "{policy}");
        assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
        assert!(policy.contains("object-src 'none'"), "{policy}");
        // The style an editor adds may carry this page's nonce, and only that.
        let nonce = nonce_in(&page);
        assert!(
            policy.contains(&format!("style-src 'self' 'nonce-{nonce}';")),
            "{policy}"
        );
        // Nothing for the policy to stop: no script or style written into the page.
        assert!(!page.contains("<style"), "{page}");
        assert!(!page.contains(" style="), "{page}");
        assert!(!page.contains(" onclick="), "{page}");
        for script in page.split("<script").skip(1) {
            let tag = &script[..script.find('>').unwrap()];
            assert!(tag.contains("src=\"/admin/"), "{tag}");
        }
    }
}

#[tokio::test]
async fn each_page_gets_a_nonce_of_its_own() {
    let app = app_with(
        ActiveAdmin::new("Test")
            .open_by_default()
            .csp(Csp::strict()),
    )
    .await;
    let (_, first, page) = fetch(&app, "/admin").await;
    let (_, second, other) = fetch(&app, "/admin").await;
    assert_ne!(nonce_in(&page), nonce_in(&other));
    assert_ne!(policy(&first), policy(&second));
    assert!(nonce_in(&page).len() >= 20);
}

#[tokio::test]
async fn without_a_policy_nothing_is_added() {
    let app = app_with(ActiveAdmin::new("Test").open_by_default()).await;
    let (_, headers, page) = fetch(&app, "/admin").await;
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_none());
    assert!(!page.contains("csp-nonce"));
}

#[tokio::test]
async fn the_apps_own_hosts_are_added_to_a_directive() {
    let active_admin = ActiveAdmin::new("Test").open_by_default().csp(
        Csp::strict()
            .allow("img-src", "https://cdn.example.com")
            .allow("img-src", "https://uploads.example.com")
            .allow("frame-src", "https://www.youtube.com"),
    );
    let app = app_with(active_admin).await;
    let (_, headers, _) = fetch(&app, "/admin").await;
    let policy = policy(&headers);
    assert!(
        policy.contains(
            "img-src 'self' data: blob: https://cdn.example.com https://uploads.example.com;"
        ),
        "{policy}"
    );
    assert!(
        policy.contains("frame-src https://www.youtube.com;"),
        "{policy}"
    );
    assert!(policy.contains("connect-src 'self';"), "{policy}");
}

#[tokio::test]
async fn refuses_a_policy_that_loosens_it() {
    let ctx = context().await;
    for (policy, says) in [
        (
            Csp::strict().allow("script-src", "'unsafe-inline'"),
            "loosen",
        ),
        (Csp::strict().allow("script-src", "'UNSAFE-EVAL'"), "loosen"),
        (Csp::strict().allow("style-src", "unsafe-inline"), "loosen"),
        (Csp::strict().allow("script-src", "'nonce-abc'"), "loosen"),
        (Csp::strict().allow("img-src", "*"), "loosen"),
        (Csp::strict().allow("script-src", "data:"), "loosen"),
        (Csp::strict().allow("script-src", "https:"), "loosen"),
        (Csp::strict().allow("style-src", "blob:"), "loosen"),
        (Csp::strict().allow("script-src", "https://*"), "loosen"),
        (Csp::strict().allow("script-src", "*:443"), "loosen"),
        (
            Csp::strict().allow("img-src", "a.com; script-src *"),
            "one source",
        ),
        (Csp::strict().allow("img-src", "a.com b.com"), "one source"),
        (Csp::strict().allow("img-src", ""), "one source"),
        (
            Csp::strict().allow("default-src", "'self'"),
            "not a directive",
        ),
        (
            Csp::strict().allow("scrip-src", "'self'"),
            "not a directive",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .status_page(|_, _| async { true })
            .csp(policy)
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains("csp") && error.contains(says), "{error}");
    }
}
