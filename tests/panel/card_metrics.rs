use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Card, MetricFormat};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{context, App};

#[tokio::test]
async fn shows_current_metrics_and_previous_period_comparisons() {
    fn compared(key: &str, current: f64, previous: f64) -> Card {
        Card::value(key, key, move |_| async move { Ok(current) })
            .trend(move |_| async move { Ok(previous) })
    }

    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .card(
                compared("up", 1250.5, 1000.4)
                    .prefix("$")
                    .suffix(" USD")
                    .format(MetricFormat::Decimal { digits: 2 }),
            )
            .card(compared("down", 75.0, 100.0).format(MetricFormat::Compact))
            .card(compared("negative_base", -75.0, -100.0))
            .card(compared("unchanged", 0.0, 0.0))
            .card(compared("zero_base", 25.0, 0.0))
            .card(Card::value("text", "Text", |_| async { Ok("OK") }).prefix("Status: "))
            .card(
                Card::value("bad_value", "Bad value", |_| async { Ok("oops") }).trend(|_| async {
                    panic!("do not run the comparison of a nonnumeric metric")
                }),
            )
            .card(compared("bad_previous", 100.0, f64::NAN))
            .card(
                Card::value("failing_query", "Query", |_| async { Ok(100) })
                    .trend(|_| async { Err("connection to db.internal refused".into()) }),
            )
            .card(Card::value("legacy", "Legacy", |_| async {
                Ok("Unchanged")
            }))
            .card(
                Card::value("private", "Private", |_| async { Ok(100) })
                    .trend(|_| async { panic!("do not load an unauthorized comparison") })
                    .authorize(|_, _| async { false }),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };

    for (language, comparison, unavailable) in [
        (
            "en",
            "%{change} vs. previous period",
            "Percentage change unavailable",
        ),
        (
            "vi",
            "%{change} so với kỳ trước",
            "Không thể tính phần trăm thay đổi",
        ),
    ] {
        let (_, locale) = app
            .send("GET", "/admin/api/locale", None, None, Some(language))
            .await;
        let messages = &locale["messages"];
        assert_eq!(messages["dashboard.metric_comparison"], comparison);
        assert_eq!(
            messages["dashboard.metric_comparison_unavailable"],
            unavailable
        );

        let (status, body) = app
            .send(
                "GET",
                "/admin/api/dashboard",
                Some("admin"),
                None,
                Some(language),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let cards = body["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 10);
        assert_eq!(cards[0]["data"]["value"], 1250.5);
        let display = &cards[0]["data"]["display"];
        assert_eq!(display["prefix"], "$");
        assert_eq!(display["suffix"], " USD");
        assert_eq!(display["format"], json!({"style": "decimal", "digits": 2}));
        assert!((display["trend"]["change"].as_f64().unwrap() - 0.25).abs() < 1e-12);
        assert_eq!(
            cards[1]["data"]["display"]["format"],
            json!({"style": "compact"})
        );
        for (card, expected) in
            cards[1..]
                .iter()
                .zip([json!(-0.25), json!(0.25), json!(0.0), Value::Null])
        {
            assert_eq!(card["data"]["display"]["trend"]["change"], expected);
        }
        assert_eq!(cards[5]["data"]["value"], "OK");
        assert_eq!(cards[5]["data"]["display"]["prefix"], "Status: ");
        for card in &cards[6..9] {
            assert!(card.get("data").is_none());
            assert_eq!(card["error"], messages["errors.card_failed"]);
        }
        assert_eq!(cards[9]["data"], json!({ "value": "Unchanged" }));
    }
}

#[tokio::test]
async fn rejects_metric_options_on_other_cards_and_invalid_precision_at_mount() {
    fn bars() -> Card {
        Card::bars("bars", "Bars", |_| async {
            panic!("mount must not load data")
        })
    }
    let ctx = context().await;
    for (card, reason) in [
        (bars().prefix("$"), "only a value card"),
        (bars().suffix("%"), "only a value card"),
        (bars().format(MetricFormat::Compact), "only a value card"),
        (
            bars().trend(|_| async { panic!("mount must not load prior data") }),
            "only a value card",
        ),
        (
            Card::value("metric", "Metric", |_| async { Ok(0) })
                .format(MetricFormat::Decimal { digits: 21 }),
            "0 to 20 fractional digits",
        ),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .card(card)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}
