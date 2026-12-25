//! The buttons and links beside a dashboard's heading.

use activeadmin::Mount;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use activeadmin::{Action, ActiveAdmin, Card, CustomAction, Dashboard, DashboardControls};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, products_resource, App, PRODUCTS};

const SALES: &str = "/admin/api/dashboards/sales";

fn board() -> Dashboard {
    Dashboard::new("sales", "Sales").card(Card::value("orders", "Orders", |_| async { Ok(1) }))
}

fn active_admin(board: Dashboard) -> ActiveAdmin {
    let sync = CustomAction::with_context("sync", "Sync", |_| async { Ok("done".to_string()) })
        .standalone()
        .requires(Action::Update);
    let products = products_resource()
        .action(sync)
        .action(CustomAction::new("touch", "Touch", |_, _| async {
            Ok(String::new())
        }))
        .authorize(|_, pid, action| async move {
            pid == "admin" || (pid == "staff" && action == Action::Read)
        });
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories_resource())
        .dashboard(board)
        .authorize(|_, _| async { true })
}

async fn app(board: Dashboard) -> App {
    App {
        router: active_admin(board)
            .mount(Router::new(), &context().await)
            .unwrap(),
    }
}

fn all(c: DashboardControls) -> DashboardControls {
    c.refresh()
        .action("products", "sync")
        .link("Reports", "/reports")
}

#[tokio::test]
async fn a_dashboard_without_controls_says_nothing_of_them() {
    let (status, page) = app(board()).await.get(SALES).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.get("controls").is_none());
}

#[tokio::test]
async fn controls_come_in_the_order_declared() {
    let (_, page) = app(board().controls(all)).await.get(SALES).await;
    assert_eq!(
        page["controls"],
        json!([
            { "kind": "refresh" },
            { "kind": "action", "resource": "products", "key": "sync" },
            { "kind": "link", "label": "Reports", "href": "/reports" },
        ])
    );
    assert_eq!(page["reloads"], true);
}

#[tokio::test]
async fn an_action_is_offered_only_to_who_may_run_it() {
    let app = app(board().controls(all)).await;
    let run = format!("{PRODUCTS}/actions/sync");
    let body = json!({ "ids": [] });
    // `staff` may read products but not update them, `guest` not even read.
    for user in ["staff", "guest"] {
        let (_, page) = app.as_user(user, "GET", SALES, None).await;
        let kinds: Vec<_> = page["controls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["refresh", "link"], "{user}");
        let (status, _) = app.as_user(user, "POST", &run, Some(body.clone())).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}");
    }
    assert_eq!(app.post(&run, body).await.0, StatusCode::OK);
}

fn counted(calls: &Arc<AtomicUsize>) -> Card {
    let calls = calls.clone();
    Card::value("orders", "Orders", move |_| {
        let n = calls.fetch_add(1, Ordering::SeqCst) + 1;
        async move { Ok(n as u64) }
    })
    .cache_for(Duration::from_secs(60))
}

#[tokio::test]
async fn refresh_loads_a_card_past_its_cache() {
    let calls = Arc::new(AtomicUsize::new(0));
    let app = app(Dashboard::new("sales", "Sales")
        .card(counted(&calls))
        .controls(|c| c.refresh()))
    .await;
    let card = format!("{SALES}/orders");
    assert_eq!(app.get(&card).await.1["data"]["value"], 1);
    assert_eq!(app.get(&card).await.1["data"]["value"], 1);
    assert_eq!(app.post(&card, Value::Null).await.1["data"]["value"], 2);
    assert_eq!(app.get(&card).await.1["data"]["value"], 2);
}

#[tokio::test]
async fn links_alone_do_not_let_cards_be_reloaded() {
    let calls = Arc::new(AtomicUsize::new(0));
    let app = app(Dashboard::new("sales", "Sales")
        .card(counted(&calls))
        .controls(|c| c.link("Reports", "/reports")))
    .await;
    let (status, _) = app.post(&format!("{SALES}/orders"), Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(app.get(SALES).await.1["reloads"], false);
}

#[tokio::test]
async fn refresh_does_not_get_past_who_may_see_the_dashboard_or_the_card() {
    let hidden = Card::value("secret", "Secret", |_| async { Ok(1) })
        .authorize(|_, pid| async move { pid == "admin" });
    let app = app(board()
        .card(hidden)
        .authorize(|_, pid| async move { pid != "guest" })
        .controls(|c| c.refresh()))
    .await;
    for (user, card) in [("guest", "orders"), ("staff", "secret")] {
        let url = format!("{SALES}/{card}");
        let (status, _) = app.as_user(user, "POST", &url, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{user} {card}");
    }
}

#[tokio::test]
async fn mount_refuses_controls_that_could_not_work() {
    let ctx = context().await;
    type Build = fn(DashboardControls) -> DashboardControls;
    let cases: [(Build, &str); 9] = [
        (|c| c, "needs a refresh"),
        (|c| c.refresh().refresh(), "added twice"),
        (|c| c.action("nope", "sync"), "not a resource"),
        (|c| c.action("products", "nope"), "doesn't have"),
        (|c| c.action("products", "touch"), "not standalone"),
        (
            |c| c.action("products", "sync").action("products", "sync"),
            "added twice",
        ),
        (|c| c.link(" ", "/reports"), "needs a label"),
        (|c| c.link("Bad", "javascript:alert(1)"), "site path"),
        (|c| c.link("Away", "//example.com"), "site path"),
    ];
    for (build, said) in cases {
        let error = active_admin(board().controls(build))
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains(said), "{said}: {error}");
    }
    let unaddressable = Dashboard::new("sales", "Sales")
        .card(Card::value("all orders", "Orders", |_| async { Ok(1) }))
        .controls(|c| c.refresh());
    let error = active_admin(unaddressable)
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(error.contains("needs a key"), "{error}");
}
