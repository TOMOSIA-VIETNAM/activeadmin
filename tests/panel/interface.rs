//! The panel itself: mounting, languages, the interface, menu and dashboard.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Card, ChartSeries, Field, Resource, Tone};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{
    app_with, categories, categories_resource, context, products_resource, App, CATEGORIES,
    PRODUCTS,
};

#[tokio::test]
async fn locale_describes_text_direction_and_the_calendar_catalog() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi", "ar-EG", "he-IL"])
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    for (code, dir, open) in [
        ("en", "ltr", "Open calendar"),
        ("vi", "ltr", "Mở lịch"),
        ("ar-EG", "rtl", "فتح التقويم"),
        ("he-IL", "rtl", "פתיחת לוח השנה"),
    ] {
        let (status, body) = app
            .send("GET", "/admin/api/locale", None, None, Some(code))
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["locale"], code);
        assert_eq!(body["direction"], dir);
        assert_eq!(body["messages"]["calendar.open"], open);
        assert!(body["messages"]["plurals.values.item_count.other"].is_string());
    }
}

#[tokio::test]
async fn invalid_language_tags_stop_mount() {
    let ctx = context().await;
    for code in ["", "../en", "en_US", "en--US", "he/IL"] {
        let err = ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", code])
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(err.to_string().contains("Invalid locale code"), "{err}");
    }
}

#[tokio::test]
async fn answers_in_the_requested_language() {
    let app = App::new().await;
    let blank = Some(json!({}));
    let (_, body) = app
        .send("POST", CATEGORIES, Some("admin"), blank, Some("vi"))
        .await;
    assert_eq!(body["errors"]["name"], "Name không được để trống");

    let (_, body) = app
        .send("GET", "/admin/api/locale", None, None, Some("fr"))
        .await;
    assert_eq!(body["locale"], "en", "unsupported falls back to default");
}

#[tokio::test]
async fn errors_are_worded_in_the_requested_language() {
    let app = App::new().await;
    let missing = format!("{PRODUCTS}/999");
    for (user, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some("guest"), StatusCode::FORBIDDEN),
        (Some("admin"), StatusCode::NOT_FOUND),
    ] {
        let (got, english) = app.send("GET", &missing, user, None, Some("en")).await;
        assert_eq!(got, status);
        let (_, vietnamese) = app.send("GET", &missing, user, None, Some("vi")).await;
        assert!(english["message"].is_string(), "{english}");
        assert!(vietnamese["message"].is_string(), "{vietnamese}");
        assert_ne!(english["message"], vietnamese["message"]);
    }
}

#[tokio::test]
async fn save_confirmation_is_opt_in_and_does_not_change_api_writes() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource().confirm_on_save())
            .resource(products_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, meta) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    let resources = meta["resources"].as_array().unwrap();
    let confirms = |name| {
        resources
            .iter()
            .find(|resource| resource["name"] == name)
            .unwrap()["confirm_on_save"]
            .as_bool()
            .unwrap()
    };
    assert!(confirms("categories"));
    assert!(!confirms("products"));
    let (status, category) = app.post(CATEGORIES, json!({ "name": "Tools" })).await;
    assert_eq!(status, StatusCode::CREATED);
    let url = format!("{CATEGORIES}/{}", category["id"]);
    let (status, category) = app.patch(&url, json!({ "name": "Hardware" })).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(category["name"], "Hardware");
}

#[tokio::test]
async fn invalid_resource_with_save_confirmation_is_rejected_at_mount() {
    let resource = categories_resource()
        .confirm_on_save()
        .field(Field::text("missing_column"));
    let Err(error) = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .mount(Router::new(), &context().await)
    else {
        panic!("mounted a form field without a matching column");
    };
    assert!(error.to_string().contains("missing_column"));
}

#[tokio::test]
async fn unknown_resources_are_not_found() {
    let app = App::new().await;
    assert_eq!(
        app.get("/admin/api/resources/users").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn serves_the_interface_without_a_token() {
    let app = App::new().await;
    let (status, _) = app.send("GET", "/admin", None, None, None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn every_page_has_an_address_of_its_own() {
    let app = App::new().await;
    for page in [
        "/admin/",
        "/admin/products",
        "/admin/products/3/edit",
        "/admin/_pages/reports",
    ] {
        let (status, _) = app.send("GET", page, None, None, None).await;
        assert_eq!(status, StatusCode::OK, "{page}");
    }
    // But what isn't there stays not found.
    for missing in ["/admin/api/nothing", "/admin/static/js/nothing.js"] {
        let (status, _) = app.send("GET", missing, None, None, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{missing}");
    }
}

#[tokio::test]
async fn refuses_a_resource_at_an_address_the_panel_uses() {
    let ctx = context().await;
    for name in ["api", "static", "pictures"] {
        let resource =
            Resource::new::<categories::Entity, categories::ActiveModel>(name, "Categories")
                .field(Field::text("name"));
        let panel = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource);
        assert!(panel.mount(Router::new(), &ctx).is_err(), "{name}");
    }
}

#[tokio::test]
async fn refuses_to_mount_a_wrong_declaration() {
    let ctx = context().await;
    let bad_column = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().field(Field::text("colour")));
    assert!(bad_column.mount(Router::new(), &ctx).is_err());

    // `products` points at `categories`, which isn't registered here.
    let missing_target = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource());
    assert!(missing_target.mount(Router::new(), &ctx).is_err());
}

#[tokio::test]
async fn refuses_two_resources_with_one_name() {
    let ctx = context().await;
    let twice = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource())
        .resource(categories_resource());
    assert!(twice.mount(Router::new(), &ctx).is_err());
}

#[tokio::test]
async fn the_dashboard_loads_the_cards_a_user_may_see() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource())
        .card(Card::value("count", "Categories", |ctx| async move {
            use sea_orm::{EntityTrait, PaginatorTrait};
            categories::Entity::find()
                .count(&ctx.db)
                .await
                .map_err(|e| e.to_string())
        }))
        .card(Card::bars("split", "Split", |_| async {
            Ok(vec![("A".to_string(), 2.0), ("B".to_string(), 0.5)])
        }))
        .card(Card::value("broken", "Broken", |_| async {
            Err::<i64, _>("connection to db.internal refused".to_string())
        }))
        .card(
            Card::value("money", "Money", |_| async { Ok("$1") })
                .authorize(|_, pid| async move { pid == "admin" }),
        )
        .authorize(|_, pid| async move { pid == "admin" || pid == "staff" })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    app.post(CATEGORIES, json!({ "name": "Mice" })).await;
    let url = "/admin/api/dashboard";

    let (status, body) = app.get(url).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["cards"],
        json!([
            { "key": "count", "label": "Categories", "data": { "value": 1 } },
            { "key": "split", "label": "Split", "data": { "bars": [
                { "label": "A", "value": 2.0 },
                { "label": "B", "value": 0.5 },
            ] } },
            // The reason stays in the log.
            { "key": "broken", "label": "Broken", "error": "Couldn't load this card" },
            { "key": "money", "label": "Money", "data": { "value": "$1" } },
        ])
    );

    let (_, staff) = app.staff("GET", url, None).await;
    assert_eq!(staff["cards"].as_array().unwrap().len(), 3);
    assert_eq!(
        app.send("GET", url, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.send("GET", url, Some("guest"), None, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.get("/admin/api/meta").await.1["dashboard"], true);
}

#[tokio::test]
async fn list_refresh_is_exposed_in_mounted_resource_metadata() {
    use std::time::Duration;

    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Refresh")
            .open_by_default()
            .resource(products_resource().refresh_every(Duration::from_millis(1500)))
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, meta) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    let resources = meta["resources"].as_array().unwrap();
    let products = resources
        .iter()
        .find(|item| item["name"] == "products")
        .unwrap();
    let categories = resources
        .iter()
        .find(|item| item["name"] == "categories")
        .unwrap();
    assert_eq!(products["refresh_every_ms"], 1500);
    assert!(categories.get("refresh_every_ms").unwrap().is_null());
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
}

#[tokio::test]
async fn invalid_list_refresh_intervals_fail_at_mount() {
    use std::time::Duration;

    let ctx = context().await;
    for interval in [
        Duration::ZERO,
        Duration::from_micros(999),
        Duration::from_millis(i32::MAX as u64 + 1),
        Duration::MAX,
    ] {
        let active_admin = ActiveAdmin::new("Refresh")
            .open_by_default()
            .resource(categories_resource().refresh_every(interval));
        let Err(error) = active_admin.mount(Router::new(), &ctx) else {
            panic!("mounted an unsupported refresh interval");
        };
        assert!(error.to_string().contains("`refresh_every`"));
    }
}

#[tokio::test]
async fn the_menu_knows_groups_and_icons() {
    let app = app_with(products_resource().group("Shop").icon("📦")).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["group"], "Shop");
    assert_eq!(meta["resources"][0]["icon"], "📦");
    assert_eq!(meta["resources"][1]["group"], Value::Null);
    assert_eq!(meta["dashboard"], false);
    // No `user_name` was given.
    assert_eq!(meta["user"], Value::Null);
}

#[tokio::test]
async fn refuses_two_cards_with_one_key() {
    let ctx = context().await;
    let card = || Card::value("a", "A", |_| async { Ok(1) });
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .card(card())
        .card(card());
    assert!(active_admin.mount(Router::new(), &ctx).is_err());
}

#[tokio::test]
async fn dashboard_charts_keep_series_aligned_and_fail_independently() {
    fn timeline() -> Vec<ChartSeries> {
        vec![
            ChartSeries::new("Sales", vec![("Jan".into(), 1200.5), ("Feb".into(), 17.0)]),
            ChartSeries::new("Returns", vec![("Feb".into(), -3.0), ("Mar".into(), -1.0)]),
        ]
    }

    fn slices() -> Vec<(String, f64)> {
        vec![("Draft".into(), 3.0), ("Published".into(), 12.0)]
    }

    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .card(Card::line("line", "Trend", |_| async { Ok(timeline()) }))
            .card(Card::area("area", "Volume", |_| async { Ok(timeline()) }))
            .card(Card::column("column", "Monthly", |_| async {
                Ok(timeline())
            }))
            .card(Card::stacked("stacked", "Totals", |_| async {
                Ok(timeline())
            }))
            .card(Card::pie("pie", "Stock", |_| async { Ok(slices()) }))
            .card(
                Card::donut("donut", "Stock mix", |_| async { Ok(slices()) })
                    .color("Draft", Tone::Warning)
                    .color("Published", Tone::Success),
            )
            .card(Card::pie("zero", "No stock", |_| async {
                Ok(vec![("Draft".into(), 0.0)])
            }))
            .card(
                Card::line("empty", "No sales", |_| async { Ok(vec![]) })
                    .empty_message("No sales yet"),
            )
            .card(Card::line("duplicate", "Invalid timeline", |_| async {
                Ok(vec![ChartSeries::new(
                    "Sales",
                    vec![("Jan".into(), 1.0), ("Jan".into(), 2.0)],
                )])
            }))
            .card(Card::pie("negative", "Invalid slices", |_| async {
                Ok(vec![("Draft".into(), -1.0)])
            }))
            .card(Card::area("nan", "Invalid volume", |_| async {
                Ok(vec![ChartSeries::new(
                    "Sales",
                    vec![("Jan".into(), f64::NAN)],
                )])
            }))
            .card(
                Card::line("private", "Private", |_| async {
                    panic!("an unauthorized chart must not load")
                })
                .authorize(|_, _| async { false }),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };

    for (lang, empty, data_label, category_label, value_label) in [
        (
            "en",
            "No records found.",
            "View chart data",
            "Category",
            "Value",
        ),
        (
            "vi",
            "Không tìm thấy bản ghi.",
            "Xem dữ liệu biểu đồ",
            "Danh mục",
            "Giá trị",
        ),
    ] {
        let (status, body) = app
            .send(
                "GET",
                "/admin/api/dashboard",
                Some("admin"),
                None,
                Some(lang),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let cards = body["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 11);
        for (card, kind) in cards.iter().zip(["line", "area", "column", "stacked"]) {
            assert_eq!(
                card["data"]["chart"],
                json!({
                    "kind": kind,
                    "labels": ["Jan", "Feb", "Mar"],
                    "series": [
                        { "label": "Sales", "values": [1200.5, 17.0, null] },
                        { "label": "Returns", "values": [null, -3.0, -1.0] },
                    ]
                })
            );
        }
        for (card, kind) in cards[4..].iter().zip(["pie", "donut"]) {
            assert_eq!(
                card["data"]["chart"],
                json!({
                    "kind": kind,
                    "labels": ["Draft", "Published"],
                    "series": [{ "label": "", "values": [3.0, 12.0] }]
                })
            );
        }
        assert_eq!(cards[4]["data"].get("colors"), None);
        assert_eq!(
            cards[5]["data"]["colors"],
            json!({ "Draft": "warning", "Published": "success" })
        );
        assert_eq!(cards[6]["data"]["chart"]["labels"], json!([]));
        assert_eq!(cards[6]["data"]["empty"], empty);
        assert_eq!(cards[7]["data"]["chart"]["labels"], json!([]));
        assert_eq!(cards[7]["data"]["empty"], "No sales yet");

        let (_, catalog) = app
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        let messages = &catalog["messages"];
        assert_eq!(messages["dashboard.chart_data"], data_label);
        assert_eq!(messages["dashboard.chart_category"], category_label);
        assert_eq!(messages["dashboard.chart_value"], value_label);
        for card in &cards[8..] {
            assert!(card.get("data").is_none());
            assert_eq!(card["error"], messages["errors.card_failed"]);
        }
    }
}

#[tokio::test]
async fn refuses_invalid_chart_declarations_before_loading() {
    use activeadmin::Density;

    fn chart(key: &str, label: &str) -> Card {
        Card::line(key, label, |_| async {
            panic!("mount must not load chart data")
        })
    }

    let ctx = context().await;
    for (card, reason) in [
        (chart("", "Trend"), "a chart needs a key"),
        (chart("trend.total", "Trend"), "a chart needs a key"),
        (chart("trend", " "), "a chart needs a key"),
        (
            chart("trend", "Trend").density(Density::Tight),
            "uses `density`",
        ),
        (
            chart("trend", "Trend").row_links("categories"),
            "uses `row_links`",
        ),
        (
            Card::value("total", "Total", |_| async { Ok(1) }).color("Total", Tone::Info),
            "only a chart card uses `color`",
        ),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource())
            .card(card)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}
