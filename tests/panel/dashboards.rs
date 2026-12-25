//! Dashboards besides the cards on the front page.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Card, Dashboard};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{context, App};

fn orders(value: i64) -> Card {
    Card::value("orders", "Orders", move |_| async move { Ok(value) }).refresh_button()
}

fn sales() -> Dashboard {
    Dashboard::new("sales", "Sales")
        .description("What sold this week.")
        .group("Shop")
        .icon("chart")
        .card(orders(7))
}

async fn mounted(active_admin: ActiveAdmin) -> App {
    App {
        router: active_admin.mount(Router::new(), &context().await).unwrap(),
    }
}

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .card(Card::value("count", "Categories", |_| async { Ok(2) }))
        .dashboard(sales())
        .authorize(|_, pid| async move { pid == "admin" || pid == "staff" })
}

#[tokio::test]
async fn a_dashboard_has_its_own_page_cards_and_menu_entry() {
    let app = mounted(active_admin()).await;
    let page = "/admin/api/dashboards/sales";
    let card = "/admin/api/dashboards/sales/orders";

    let (status, body) = app.get(page).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["cards"],
        json!([{ "key": "orders", "label": "Orders", "data": { "value": 7 }, "refresh_button": true }])
    );
    let (status, one) = app.get(card).await;
    assert_eq!(status, StatusCode::OK, "{one}");
    assert_eq!(one["data"]["value"], 7);
    let (status, refreshed) = app.post(card, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{refreshed}");
    assert_eq!(refreshed["data"]["value"], 7);

    // The front page keeps its own cards, and a shared card key does not cross.
    let (_, front) = app.get("/admin/api/dashboard").await;
    assert_eq!(front["cards"][0]["key"], "count");
    assert_eq!(front["cards"][0]["data"]["value"], 2);
    assert_eq!(
        app.get("/admin/api/dashboard/orders").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get("/admin/api/dashboards/sales/count").await.0,
        StatusCode::NOT_FOUND
    );

    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["dashboard"], true);
    assert_eq!(
        meta["dashboards"],
        json!([{
            "key": "sales",
            "label": "Sales",
            "description": "What sold this week.",
            "group": "Shop",
            "icon": "chart",
        }])
    );
}

#[tokio::test]
async fn someone_who_fails_authorize_is_not_told_the_dashboard_exists() {
    let hidden = sales().authorize(|_, pid| async move { pid == "admin" });
    let app = mounted(
        ActiveAdmin::new("Test")
            .open_by_default()
            .dashboard(hidden)
            .authorize(|_, pid| async move { pid == "admin" || pid == "staff" }),
    )
    .await;

    let page = "/admin/api/dashboards/sales";
    let card = "/admin/api/dashboards/sales/orders";
    assert_eq!(app.get(page).await.0, StatusCode::OK);
    assert_eq!(app.staff("GET", page, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.staff("GET", card, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.staff("POST", card, Some(json!({}))).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.staff("GET", "/admin/api/meta", None).await.1["dashboards"],
        json!([])
    );
    assert_eq!(
        app.send("GET", page, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.send("GET", page, Some("guest"), None, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_missing_dashboard_is_not_found() {
    let app = mounted(active_admin()).await;
    assert_eq!(
        app.get("/admin/api/dashboards/missing").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn refuses_dashboards_that_cant_work() {
    let ctx = context().await;
    let card = || Card::value("orders", "Orders", |_| async { Ok(1) });
    let cases = [
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .dashboard(Dashboard::new("sales", "Sales")),
            "dashboard `sales` needs a card",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .dashboard(Dashboard::new("Bad key", "Sales").card(card())),
            "dashboard `Bad key` needs a key of letters, digits, `-` and `_`",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .dashboard(Dashboard::new("", "Sales").card(card())),
            "dashboard `` needs a key of letters, digits, `-` and `_`",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .dashboard(sales())
                .dashboard(sales()),
            "dashboard `sales` is added twice",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .dashboard(Dashboard::new("sales", "Sales").card(card()).card(card())),
            "dashboard `sales`: card `orders` is added twice",
        ),
        (
            ActiveAdmin::new("Test").open_by_default().dashboard(
                Dashboard::new("sales", "Sales")
                    .card_divider(" ")
                    .card(card()),
            ),
            "dashboard `sales` divider \" \" needs a label",
        ),
        (
            ActiveAdmin::new("Test").open_by_default().dashboard(
                Dashboard::new("sales", "Sales")
                    .card(card())
                    .card_divider("Later"),
            ),
            "dashboard `sales` divider \"Later\" needs at least one card after it",
        ),
    ];
    for (active_admin, expected) in cases {
        let error = active_admin
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
}
