use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use axum::{http::StatusCode, Router};
use serde_json::{json, Value};
use stationmaster::{Card, CardRow, Rows, Station};

use crate::support::{self, context, products_resource, App};

const DASHBOARD: &str = "/admin/api/dashboard";

async fn mount(station: Station) -> App {
    App {
        router: station
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    }
}

#[tokio::test]
async fn lazy_loads_cache_per_viewer_locale_and_range_and_refresh_replaces_one_entry() {
    let calls = Arc::new(AtomicUsize::new(0));
    let query_calls = calls.clone();
    let card = Card::dashboard_value("sales", "Sales", move |ctx| {
        let n = query_calls.fetch_add(1, Ordering::SeqCst) + 1;
        async move {
            Ok(format!(
                "{}:{}:{}:{n}",
                ctx.user_pid,
                ctx.locale,
                ctx.range.unwrap()
            ))
        }
    })
    .ranges(&[("week", "Week"), ("month", "Month")])
    .initial_range("month")
    .refresh_every(Duration::from_secs(5))
    .refresh_button()
    .cache_for(Duration::from_secs(60))
    .lazy();

    let app = mount(Station::new("Test").locales(&["en", "vi"]).card(card)).await;
    let (_, dashboard) = app.get(DASHBOARD).await;
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let pending = &dashboard["cards"][0];
    assert_eq!(pending["pending"], true);
    assert_eq!(pending["range"], "month");
    assert_eq!(pending["refresh_ms"], 5000);
    assert_eq!(pending["refresh_button"], true);
    assert!(pending.get("data").is_none());

    for (method, viewer, lang, suffix, expected) in [
        ("GET", "ann", "en", "", "ann:en:month:1"),
        ("GET", "ann", "en", "?range=month", "ann:en:month:1"),
        ("GET", "ann", "en", "?range=week", "ann:en:week:2"),
        ("GET", "ann", "vi", "?range=month", "ann:vi:month:3"),
        ("GET", "bob", "en", "?range=month", "bob:en:month:4"),
        ("POST", "ann", "en", "?range=month", "ann:en:month:5"),
        ("GET", "ann", "en", "", "ann:en:month:5"),
        ("GET", "bob", "en", "", "bob:en:month:4"),
        ("GET", "ann", "en", "?range=week", "ann:en:week:2"),
    ] {
        let (status, card) = app
            .send(
                method,
                &format!("{DASHBOARD}/sales{suffix}"),
                Some(viewer),
                None,
                Some(lang),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{card}");
        assert_eq!(card["data"]["value"], expected);
    }

    let (status, card) = app.get(&format!("{DASHBOARD}/sales?range=unknown")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{card}");
    assert_eq!(calls.load(Ordering::SeqCst), 5);
}

#[tokio::test]
async fn loads_for_the_same_cache_key_share_a_query_and_expire() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let app = mount(
        Station::new("Test").card(
            Card::value("metric", "Metric", move |_| {
                let n = counter.fetch_add(1, Ordering::SeqCst) + 1;
                async move {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    Ok(n as u64)
                }
            })
            .cache_for(Duration::from_millis(500)),
        ),
    )
    .await;

    let url = format!("{DASHBOARD}/metric");
    let (left, right) = tokio::join!(app.get(&url), app.get(&url));
    assert_eq!(left.1["data"]["value"], 1);
    assert_eq!(right.1["data"]["value"], 1);
    assert_eq!(app.get(DASHBOARD).await.1["cards"][0]["data"]["value"], 1);
    tokio::time::sleep(Duration::from_millis(530)).await;
    assert_eq!(app.get(&url).await.1["data"]["value"], 2);
    assert_eq!(app.post(&url, Value::Null).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cached_tables_and_lists_recheck_record_and_card_access() {
    let rows_allowed = Arc::new(AtomicBool::new(true));
    let card_allowed = Arc::new(AtomicBool::new(true));
    let can_list = rows_allowed.clone();
    let can_see = card_allowed.clone();
    let resource = products_resource().rows(move |_, pid| {
        let allowed = pid == "admin" || can_list.load(Ordering::SeqCst);
        async move {
            if allowed {
                Rows::All
            } else {
                Rows::None
            }
        }
    });
    let ttl = Duration::from_secs(60);
    let app = mount(
        Station::new("Test")
            .resource(resource)
            .resource(support::categories_resource())
            .card(Card::list("list", "Product list", "products", &["name"], 3).cache_for(ttl))
            .card(
                Card::table("table", "Product table", &[("name", "Name")], |_| async {
                    Ok(vec![CardRow::new(["Product"]).record(1)])
                })
                .row_links("products")
                .cache_for(ttl)
                .refresh_button()
                .authorize(move |_, _| {
                    let allowed = can_see.load(Ordering::SeqCst);
                    async move { allowed }
                }),
            ),
    )
    .await;
    assert_eq!(app.product("Product", 4).await, 1);

    for (key, kind) in [("list", "list"), ("table", "table")] {
        let url = format!("{DASHBOARD}/{key}");
        let (_, card) = app.staff("GET", &url, None).await;
        assert_eq!(card["data"][kind]["rows"].as_array().unwrap().len(), 1);
    }
    rows_allowed.store(false, Ordering::SeqCst);
    for key in ["list", "table"] {
        let (_, card) = app.staff("GET", &format!("{DASHBOARD}/{key}"), None).await;
        assert_eq!(card["data"][key]["rows"], json!([]));
    }
    card_allowed.store(false, Ordering::SeqCst);
    let url = format!("{DASHBOARD}/table");
    assert_eq!(app.staff("GET", &url, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.staff("POST", &url, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cache_failures_can_retry_and_invalid_loading_is_refused_at_mount() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let card = Card::value("retry", "Retry", move |_| {
        let n = counter.fetch_add(1, Ordering::SeqCst);
        async move {
            if n == 0 {
                Err("private error".into())
            } else {
                Ok(1)
            }
        }
    })
    .lazy()
    .cache_for(Duration::from_secs(5));
    let app = mount(Station::new("Test").locales(&["en", "vi"]).card(card)).await;
    let url = format!("{DASHBOARD}/retry");
    let (_, locale) = app
        .send("GET", "/admin/api/locale", None, None, Some("vi"))
        .await;
    assert_eq!(locale["messages"]["dashboard.refresh_card"], "Làm mới");
    assert_eq!(
        locale["messages"]["dashboard.card_range"],
        "Khoảng thời gian cho %{label}"
    );
    let (_, failed) = app.send("GET", &url, Some("admin"), None, Some("vi")).await;
    assert_eq!(failed["error"], locale["messages"]["errors.card_failed"]);
    let (_, recovered) = app.send("GET", &url, Some("admin"), None, Some("vi")).await;
    assert_eq!(recovered["data"]["value"], 1);

    fn scoped() -> Card {
        Card::dashboard_value("scoped", "Scoped", |_| async { Ok(1) })
    }
    let ctx = context().await;
    for (card, reason) in [
        (scoped().refresh_every(Duration::ZERO), "refresh_every"),
        (scoped().cache_for(Duration::ZERO), "cache_for"),
        (
            scoped().ranges(&[("week", "Week"), ("week", "Again")]),
            "unique keys",
        ),
        (
            scoped().ranges(&[("week", "Week")]).initial_range("month"),
            "initial_range",
        ),
        (
            Card::value("legacy", "Legacy", |_| async { Ok(1) }).ranges(&[("week", "Week")]),
            "dashboard_value",
        ),
    ] {
        let result = Station::new("Test").card(card).mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
    let resource = products_resource()
        .card(Card::resource_value("rows", "Rows", |ctx| async move { ctx.count().await }).lazy());
    let result = Station::new("Test")
        .resource(resource)
        .resource(support::categories_resource())
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&result, Err(error) if error.to_string().contains("need a dashboard card")),
        "{result:?}"
    );
}
