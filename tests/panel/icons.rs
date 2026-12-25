//! Declared icons in the panel's metadata and mount checks.

use activeadmin::Mount;
use activeadmin::{
    ActiveAdmin, Card, CustomAction, CustomFilter, Dashboard, Discreet, DiscreetLink, Icon, Menu,
    MenuBar, MenuTarget, Page,
};
use axum::Router;
use sea_orm::Condition;

use crate::support::{categories_resource, context, products_resource, App};

fn action() -> CustomAction {
    CustomAction::new("export", "Export", |_, _| async { Ok(String::new()) })
}

fn filter() -> CustomFilter {
    CustomFilter::text("stock", "Stock", |_| Condition::all())
}

#[tokio::test]
async fn heroicons_and_legacy_icons_share_the_metadata_contract() {
    let app = App {
        router: ActiveAdmin::new("Shop")
            .open_by_default()
            .authorize(|_, _| async { true })
            .resource(
                products_resource()
                    .icon(Icon::heroicon("cube"))
                    .action(action().icon(Icon::heroicon("arrow-down-tray")))
                    .filter(filter().icon(Icon::heroicon("funnel")))
                    .filter(CustomFilter::text("tag", "Tag", |_| Condition::all())),
            )
            .resource(categories_resource().icon("📁"))
            .menu(Menu::new().section("Catalog", |section| {
                section
                    .icon(Icon::heroicon("shopping-bag"))
                    .resource("products")
                    .resource("categories")
            }))
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, meta) = app.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{meta}");
    let products = &meta["resources"][0];
    assert_eq!(products["icon"], "heroicon:cube");
    assert_eq!(products["actions"][0]["icon"], "heroicon:arrow-down-tray");
    assert_eq!(products["filters"][0]["icon"], "heroicon:funnel");
    assert!(products["filters"][1].get("icon").is_none());
    assert_eq!(meta["resources"][1]["icon"], "📁");
    assert_eq!(meta["menu"][0]["icon"], "heroicon:shopping-bag");
}

#[tokio::test]
async fn mount_checks_heroicons_wherever_they_are_declared() {
    let ctx = context().await;
    let icon = || Icon::heroicon("cube-missing");
    let active_admin = || {
        ActiveAdmin::new("Shop")
            .open_by_default()
            .resource(categories_resource())
    };
    let link = || MenuBar::new().link("Help", "/help", MenuTarget::Here);
    for (active_admin, location) in [
        (
            active_admin().resource(products_resource().icon(icon())),
            "resource `products`",
        ),
        (
            active_admin().resource(products_resource().action(action().icon(icon()))),
            "resource `products`",
        ),
        (
            active_admin().resource(products_resource().filter(filter().icon(icon()))),
            "resource `products`",
        ),
        (
            active_admin().resource(products_resource().discreet(&[Discreet::Link(
                DiscreetLink::new("help", "Help", "/help").icon(icon()),
            )])),
            "resource `products`",
        ),
        (
            active_admin()
                .page(Page::new("help", "Help").icon(icon()))
                .script("activeadmin.page('help', { render() {} });"),
            "page `help`",
        ),
        (
            active_admin().dashboard(
                Dashboard::new("sales", "Sales")
                    .icon(icon())
                    .card(Card::value("orders", "Orders", |_| async { Ok(12) })),
            ),
            "dashboard `sales`",
        ),
        (
            active_admin().menu(Menu::new().section("Catalog", |section| {
                section.group("Products", |group| {
                    group.link("Help", "/help", MenuTarget::Here).icon(icon())
                })
            })),
            "menu",
        ),
        (
            active_admin().profile_menu(link().icon(icon())),
            "profile menu",
        ),
        (
            active_admin().header_menu(link().icon(icon())),
            "header menu",
        ),
    ] {
        let error = active_admin
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(location) && error.contains("Unknown Heroicon \"cube-missing\""),
            "{error}"
        );
    }

    let error = active_admin()
        .locale("vi")
        .resource(products_resource().icon(Icon::heroicon("")))
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Không tìm thấy biểu tượng Heroicons"),
        "{error}"
    );
}
