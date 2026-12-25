//! What the menu lists.

use activeadmin::Mount;
use activeadmin::{
    Action, ActionResult, ActiveAdmin, Card, CustomAction, Dashboard, Menu, MenuBar, MenuTarget,
    Page, Rows,
};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    admin_changes, app_with, categories_resource, context, products_resource, App, PRODUCTS,
};

#[tokio::test]
async fn a_hidden_resource_still_works() {
    let app = app_with(products_resource().hide_from_menu()).await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["in_menu"], false, "{meta}");
    assert_eq!(meta["resources"][1]["in_menu"], true, "{meta}");
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
}

#[tokio::test]
async fn refuses_a_menu_group_for_what_is_not_in_the_menu() {
    let ctx = context().await;
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().group("Shop").hide_from_menu())
        .resource(categories_resource())
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(refused.contains("hidden from the menu"), "{refused}");
}

#[tokio::test]
async fn cluster_metadata_only_includes_readable_resources_and_keeps_their_policies() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .cluster(
                "Store settings",
                [
                    products_resource()
                        .authorize(|_, pid, _| async move { pid != "hidden" && pid != "guest" })
                        .rows(|_, pid| async move {
                            if pid == "no-rows" {
                                Rows::None
                            } else {
                                Rows::All
                            }
                        }),
                    categories_resource().authorize(|_, pid, _| async move { pid != "guest" }),
                ],
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let url = format!("{PRODUCTS}/{}", app.product("Pen", 2).await);
    let meta = "/admin/api/meta";
    let (status, all) = app.get(meta).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        all["clusters"],
        json!([{"key":"store-settings","label":"Store settings","resources":["products","categories"]}])
    );
    assert!(all["resources"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["in_menu"] == false));
    let (_, part) = app.send("GET", meta, Some("hidden"), None, None).await;
    assert_eq!(part["clusters"][0]["resources"], json!(["categories"]));
    let (_, guest) = app.send("GET", meta, Some("guest"), None, None).await;
    assert!(guest.get("clusters").is_none());
    assert_eq!(
        app.send("GET", &url, Some("hidden"), None, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("GET", &url, Some("no-rows"), None, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.patch(&url, json!({"price": 3})).await.0, StatusCode::OK);
    assert_eq!(
        app.get(&format!("{url}/history")).await.1[0]["action"],
        "update"
    );
}

#[tokio::test]
async fn mount_refuses_invalid_clusters_and_duplicate_members() {
    let ctx = context().await;
    for (active_admin, reason) in [
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .cluster("Settings", []),
            "at least one",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .cluster("...!", [categories_resource()]),
            "URL prefix",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .cluster("Store settings", [categories_resource()])
                .cluster("Store-settings", [products_resource()]),
            "URL prefix",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .cluster("First", [categories_resource()])
                .cluster("Second", [categories_resource()]),
            "already in a cluster",
        ),
        (
            ActiveAdmin::new("Test")
                .open_by_default()
                .cluster("First", [categories_resource()])
                .resource(categories_resource()),
            "registered twice",
        ),
    ] {
        let error = active_admin
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(error.contains(reason), "{error}");
    }
}

fn arranged() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            products_resource().authorize(|_, pid, action| async move {
                pid != "blind" || action != Action::Read
            }),
        )
        .resource(categories_resource())
        .page(Page::new("reports", "Reports"))
        .dashboard(Dashboard::new("sales", "Sales").card(Card::value(
            "orders",
            "Orders",
            |_| async { Ok(1_i64) },
        )))
        .script("activeadmin.page('reports', { render() {} });")
        .menu(
            Menu::new()
                .section("Shop", |section| {
                    section
                        .resource("categories")
                        .resource("products")
                        .visible(|_, pid| async move { pid != "quiet" })
                        .page("reports")
                        .dashboard("sales")
                        .collapsed()
                })
                .link("Docs", "https://example.com/docs", MenuTarget::External)
                .visible(|_, pid| async move { pid != "guest" }),
        )
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn a_declared_menu_keeps_its_order_links_and_folds() {
    let app = App {
        router: arranged().mount(Router::new(), &context().await).unwrap(),
    };
    let menu = app.get("/admin/api/meta").await.1["menu"].clone();
    assert_eq!(
        menu,
        json!([
            {
                "key": "Shop",
                "label": "Shop",
                "collapsed": true,
                "items": [
                    { "resource": "categories" },
                    { "resource": "products" },
                    { "page": "reports" },
                    { "dashboard": "sales" }
                ]
            },
            { "label": "Docs", "href": "https://example.com/docs", "external": true }
        ]),
        "{menu}"
    );

    let (code, hidden) = app.as_user("guest", "GET", "/admin/api/meta", None).await;
    assert_eq!(code, StatusCode::OK, "{hidden}");
    assert_eq!(hidden["menu"].as_array().unwrap().len(), 1, "{hidden}");
    let quiet = app.as_user("quiet", "GET", "/admin/api/meta", None).await.1;
    let names: Vec<_> = quiet["menu"][0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item.get("resource").and_then(|name| name.as_str()))
        .collect();
    assert_eq!(names, ["categories"], "{quiet}");
    assert_eq!(
        app.as_user("quiet", "GET", PRODUCTS, None).await.0,
        StatusCode::OK
    );

    let blind = app.as_user("blind", "GET", "/admin/api/meta", None).await.1;
    assert!(blind["menu"][0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["resource"] != "products"));
}

#[tokio::test]
async fn a_menu_nests_groups_actions_and_the_other_bars() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                products_resource().action(
                    CustomAction::with_result("export", "Export", |_| async {
                        Ok(ActionResult::success("Done"))
                    })
                    .standalone(),
                ),
            )
            .resource(categories_resource())
            .page(Page::new("reports", "Reports"))
            .script("activeadmin.page('reports', { render() {} });")
            .menu(Menu::new().section("Shop", |section| {
                section
                    .icon("store")
                    .group("Catalog", |group| {
                        group
                            .resource("products")
                            .icon("box")
                            .color("success")
                            .hotkey("g p")
                            .with(|items| {
                                items.link("Published", "/admin/products", MenuTarget::Here)
                            })
                            .action("products", "export")
                            .slot("note")
                    })
                    .page("reports")
            }))
            .profile_menu(
                MenuBar::new()
                    .link("Account", "/account", MenuTarget::Here)
                    .icon("user"),
            )
            .header_menu(
                MenuBar::new()
                    .link("Docs", "https://example.com/docs", MenuTarget::External)
                    .hotkey("g d"),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(
        meta["menu"],
        json!([{
            "key": "Shop",
            "label": "Shop",
            "icon": "store",
            "items": [
                {
                    "group": true,
                    "key": "Catalog",
                    "label": "Catalog",
                    "items": [
                        {
                            "resource": "products",
                            "icon": "box",
                            "color": "success",
                            "hotkey": "g p",
                            "items": [{ "label": "Published", "href": "/admin/products", "external": false }]
                        },
                        { "resource": "products", "action": "export" },
                        { "slot": "note" }
                    ]
                },
                { "page": "reports" }
            ]
        }]),
        "{}",
        meta["menu"]
    );
    assert_eq!(
        meta["profile"],
        json!([{ "label": "Account", "href": "/account", "external": false, "icon": "user" }])
    );
    assert_eq!(
        meta["header"],
        json!([{ "label": "Docs", "href": "https://example.com/docs", "external": true, "hotkey": "g d" }])
    );
}

#[tokio::test]
async fn a_bad_menu_is_refused_at_mount() {
    let ctx = context().await;
    let base = || {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource())
            .authorize(|_, _| async { true })
    };
    for (menu, phrase) in [
        (Menu::new(), "menu has nothing in it"),
        (
            Menu::new().visible(|_, _| async { true }),
            "visible must follow a menu section or link",
        ),
        (
            Menu::new().section("Shop", |section| section),
            "has nothing in it",
        ),
        (
            Menu::new().section("Shop", |section| section.resource("missing")),
            "which is not declared",
        ),
        (
            Menu::new().section("Shop", |section| {
                section.resource("products").resource("products")
            }),
            "twice",
        ),
        (
            Menu::new().link("Docs", "javascript:alert(1)", MenuTarget::External),
            "needs an http or https address",
        ),
        (
            Menu::new().link("Help", "https://example.com", MenuTarget::Here),
            "needs a path starting with /",
        ),
        (
            Menu::new().section("Shop", |section| section.hotkey("g")),
            "hotkey must follow a menu item",
        ),
        (
            Menu::new().section("Shop", |section| section.resource("products").color("teal")),
            "not a panel tone",
        ),
        (
            Menu::new().section("Shop", |section| section.resource("products").hotkey("Go")),
            "needs one to three letters or digits",
        ),
        (
            Menu::new().section("Shop", |section| {
                section.group("Inner", |group| {
                    group.group("Deeper", |deeper| deeper.resource("products"))
                })
            }),
            "cannot sit inside a group",
        ),
        (
            Menu::new().section("Shop", |section| {
                section
                    .group("Catalog", |group| group.resource("products"))
                    .icon("box")
            }),
            "cannot have an icon",
        ),
        (
            Menu::new().section("Shop", |section| section.action("products", "export")),
            "not standalone",
        ),
        (
            Menu::new().section("Shop", |section| section.slot("")),
            "menu slot needs a key",
        ),
    ] {
        let error = base()
            .menu(menu)
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains(phrase), "{phrase}: {error}");
    }
}
