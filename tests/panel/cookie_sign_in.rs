//! A Loco app that keeps its JWT in a cookie: the browser sends it by itself,
//! whoever's page asked, so a request has to show it comes from the panel.

use activeadmin::Mount;
use axum::{body::Body, http::Request, http::StatusCode, Router};
use loco_rs::auth::jwt::JWT;
use serde_json::json;
use tower::ServiceExt;

use crate::support::{active_admin, context, item, App, PRODUCTS, SECRET};

async fn app() -> App {
    let mut ctx = context().await;
    ctx.config.auth = Some(
        serde_json::from_value(json!({ "jwt": {
            "secret": SECRET,
            "expiration": 3600,
            "location": [{ "from": "Cookie", "name": "token" }, { "from": "Bearer" }],
        } }))
        .unwrap(),
    );
    App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    }
}

fn token() -> String {
    JWT::new(SECRET)
        .generate_token(3600, "admin".into(), serde_json::Map::new())
        .unwrap()
}

async fn call(app: &App, method: &str, url: &str, headers: &[(&str, &str)]) -> StatusCode {
    let mut request = Request::builder().method(method).uri(url);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let body = if method == "POST" {
        Body::from(item("Forged", "draft").to_string())
    } else {
        Body::empty()
    };
    let response = app.router.clone().oneshot(request.body(body).unwrap());
    response.await.unwrap().status()
}

#[tokio::test]
async fn another_site_cannot_act_with_the_cookie() {
    let app = app().await;
    let cookie = format!("token={}", token());
    let json = ("content-type", "application/json");
    let signed = ("cookie", cookie.as_str());
    let (_, made) = app.post(PRODUCTS, item("Lamp", "draft")).await;
    let record = format!("{PRODUCTS}/{}", made["id"]);

    // A form on another page: no header can be added to it.
    for site in ["cross-site", "same-site"] {
        let from = ("sec-fetch-site", site);
        assert_eq!(
            call(&app, "DELETE", &record, &[signed, from]).await,
            StatusCode::FORBIDDEN,
            "{site}"
        );
    }
    // An older browser doesn't say where the request is from.
    assert_eq!(
        call(&app, "DELETE", &record, &[signed]).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.get(&record).await.0, StatusCode::OK);

    // The panel's own requests, and reading a page it opens.
    let ours = [
        signed,
        json,
        ("sec-fetch-site", "same-origin"),
        ("x-activeadmin-request", "1"),
    ];
    assert_eq!(
        call(&app, "POST", PRODUCTS, &ours).await,
        StatusCode::CREATED
    );
    assert_eq!(
        call(&app, "GET", &record, &[signed, ("sec-fetch-site", "none")]).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_client_that_sends_the_token_itself_needs_nothing_more() {
    let app = app().await;
    let bearer = format!("Bearer {}", token());
    let headers = [
        ("authorization", bearer.as_str()),
        ("content-type", "application/json"),
        // Some other cookie of the site.
        ("cookie", "theme=dark"),
    ];
    assert_eq!(
        call(&app, "POST", PRODUCTS, &headers).await,
        StatusCode::CREATED
    );
}
