use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Card, Rows, View};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{self, context, names, products::Column, products_resource, App, PRODUCTS};

fn count_card(key: &str) -> Card {
    Card::resource_value(key, "Matching products", |selection| async move {
        selection.count().await
    })
}

#[tokio::test]
async fn index_cards_follow_filters_search_scope_and_rows_across_pages() {
    let app = support::app_with(
        products_resource()
            .per_page(1)
            .countless()
            .scope("cheap", "Cheap", || {
                Condition::all().add(Column::Price.lt(10))
            })
            .rows(|_, pid| async move {
                match pid.as_str() {
                    "admin" => Rows::All,
                    "staff" => Condition::all().add(Column::Price.lt(100)).into(),
                    _ => Rows::None,
                }
            })
            .card(count_card("count"))
            .card(
                Card::resource_value("first", "First match", |selection| async move {
                    let first = selection.ids(0, 1).await?.first().copied();
                    Ok(first.map(Value::from))
                })
                .visible_on(View::Index),
            ),
    )
    .await;

    let older = app.product("Tea green", 2).await;
    let newer = app.product("Tea black", 5).await;
    app.product("Tea rare", 100).await;
    app.product("Tea set", 12).await;
    app.product("Coffee", 4).await;
    assert_eq!(
        app.post(
            PRODUCTS,
            json!({"name":"Tea published","price":2,"status":"published"})
        )
        .await
        .0,
        StatusCode::CREATED
    );

    let url =
        format!("{PRODUCTS}?cards=1&f.status=draft&scope=cheap&q=Tea&page=2&sort=name&dir=asc");
    let (status, list) = app.staff("GET", &url, None).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["Tea green"]);
    assert_eq!(list["rows"][0]["id"], older);
    assert_eq!(list["total"], Value::Null);
    assert_eq!(list["cards"][0]["data"]["value"], 2);
    assert_eq!(list["cards"][1]["data"]["value"], newer);

    let (status, list) = app
        .staff("GET", &format!("{PRODUCTS}?cards=1&q=rare"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(names(&list).is_empty());
    assert_eq!(list["cards"][0]["data"]["value"], 0);
    assert_eq!(list["cards"][1]["data"]["value"], Value::Null);

    let (_, list) = app.get(PRODUCTS).await;
    assert!(list.get("cards").is_none());
}

#[tokio::test]
async fn show_cards_get_the_open_id_after_permission_checks() {
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .authorize(|_, _| async { true })
        .resource(support::categories_resource())
        .resource(
            products_resource()
                .authorize(
                    |_, pid, action| async move { action != Action::Read || pid != "denied" },
                )
                .rows(|_, pid| async move {
                    if pid == "staff" {
                        Condition::all().add(Column::Price.lt(10)).into()
                    } else {
                        Rows::All
                    }
                })
                .card(count_card("list").visible_on(View::Index))
                .card(
                    Card::resource_value("open", "Open record", |selection| async move {
                        let id = selection.record_id().expect("Show has an ID");
                        assert_eq!(selection.ids(0, 1).await?, [id]);
                        Ok(Value::from(id))
                    })
                    .visible_on(View::Show),
                )
                .card(
                    Card::resource_value("broken", "Broken card", |_| async {
                        Err::<i64, _>("private query details".into())
                    })
                    .visible_on(View::Show),
                )
                .card(
                    Card::resource_value::<_, _, i64>("private", "Private card", |_| async {
                        panic!("the hidden card must not load")
                    })
                    .authorize(|_, _| async { false }),
                ),
        );
    let app = App {
        router: active_admin.mount(Router::new(), &context().await).unwrap(),
    };
    let open = app.product("Open", 1).await;
    let hidden = app.product("Hidden", 100).await;

    for (lang, section) in [("en", "Record summaries"), ("vi", "Tổng quan bản ghi")] {
        let (_, locale) = app
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        assert_eq!(locale["messages"]["dashboard.resource_cards"], section);
        let (status, row) = app
            .send(
                "GET",
                &format!("{PRODUCTS}/{open}?cards=1"),
                Some("staff"),
                None,
                Some(lang),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{row}");
        let cards = row["_cards"].as_array().unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0]["data"]["value"], open);
        assert_eq!(cards[1]["error"], locale["messages"]["errors.card_failed"]);
    }

    let (_, row) = app.get(&format!("{PRODUCTS}/{open}")).await;
    assert!(row.get("_cards").is_none());
    let (status, _) = app
        .staff("GET", &format!("{PRODUCTS}/{hidden}?cards=1"), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for url in [
        format!("{PRODUCTS}?cards=1"),
        format!("{PRODUCTS}/{open}?cards=1"),
    ] {
        let (status, _) = app.as_user("denied", "GET", &url, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{url}");
    }
}

#[tokio::test]
async fn invalid_resource_card_declarations_fail_at_mount() {
    let ctx = context().await;
    for (cards, reason) in [
        (vec![count_card("bad.key")], "key without dots"),
        (vec![count_card("match").size(0, 1)], "`size`"),
        (
            vec![count_card("match").visible_on(View::Export)],
            "Index or Show",
        ),
        (vec![count_card("same"), count_card("same")], "added twice"),
        (
            vec![count_card("match").trend(|_| async { Ok(1.0) })],
            "`trend` needs a dashboard value card",
        ),
        (
            vec![Card::value("dashboard", "Dashboard", |_| async { Ok(1) })],
            "needs `Card::resource_value`",
        ),
    ] {
        let resource = cards
            .into_iter()
            .fold(products_resource(), |resource, card| resource.card(card));
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(support::categories_resource())
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }

    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .card(count_card("wrong"))
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&result, Err(error) if error.to_string().contains("belongs on a resource")),
        "{result:?}"
    );
}
