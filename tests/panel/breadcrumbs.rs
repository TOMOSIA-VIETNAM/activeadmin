use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Breadcrumb, Page, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{
    categories, categories_with_products, context, products, products_resource, App, CATEGORIES,
};

#[tokio::test]
async fn resolves_a_parent_only_for_an_allowed_relationship_and_matching_child() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                categories_with_products()
                    .title("name")
                    .rows(|_, pid| async move {
                        if pid == "staff" {
                            Condition::all()
                                .add(categories::Column::Name.ne("Secret"))
                                .into()
                        } else {
                            Rows::All
                        }
                    }),
            )
            .resource(products_resource().rows(|_, pid| async move {
                if pid == "staff" {
                    Condition::all()
                        .add(products::Column::Name.ne("Mouse"))
                        .into()
                } else {
                    Rows::All
                }
            }))
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (parent, child) = app.category_with_product().await;
    let parent_id: i64 = parent.rsplit('/').next().unwrap().parse().unwrap();
    let child_id = child.rsplit('/').next().unwrap();
    let relation = format!("{parent}/has_many/products/category_id/parent");
    let address = format!("{relation}?record={child_id}");
    let expected = json!({ "id": parent_id, "_title": "Secret" });
    assert_eq!(app.get(&address).await, (StatusCode::OK, expected.clone()));
    assert_eq!(app.get(&relation).await, (StatusCode::OK, expected));

    let other = crate::support::category(&app, "Others").await;
    for address in [
        format!("{CATEGORIES}/{other}/has_many/products/category_id/parent?record={child_id}"),
        format!("{parent}/has_many/products/price/parent?record={child_id}"),
        format!("{relation}?record=invalid"),
    ] {
        assert_eq!(app.get(&address).await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(
        app.staff("GET", &address, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.staff("GET", &relation, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.send("GET", &address, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn shares_initial_and_custom_page_links_and_localizes_the_landmark() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .breadcrumbs([Breadcrumb::new("store", "Store", "/admin")])
            .page(
                Page::new("sales", "Sales")
                    .breadcrumb(Breadcrumb::new("reports", "Reports", "/reports"))
                    .authorize(|_, pid| async move { pid == "admin" }),
            )
            .script("activeadmin.page('sales', { render() {} });")
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };

    let (_, body) = app.get("/admin/api/meta").await;
    assert_eq!(
        body["breadcrumbs"],
        json!([{ "label": "Store", "href": "/admin" }])
    );
    assert_eq!(
        body["pages"][0]["breadcrumbs"],
        json!([{ "label": "Reports", "href": "/reports" }])
    );
    let (_, staff) = app.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(staff["pages"], json!([]));

    for (lang, navigation) in [("en", "Breadcrumb"), ("vi", "Đường dẫn điều hướng")] {
        let (_, locale) = app
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        assert_eq!(locale["messages"]["breadcrumb.navigation"], navigation);
    }
}

#[tokio::test]
async fn refuses_invalid_breadcrumbs_at_mount() {
    let ctx = context().await;
    for crumb in [
        Breadcrumb::new("bad.key", "Visible", "/admin"),
        Breadcrumb::new("empty", " ", "/admin"),
        Breadcrumb::new("absolute", "Absolute", "https://example.com"),
        Breadcrumb::new("host", "Host", "//example.com"),
        Breadcrumb::new("backslash", "Backslash", "/\\example.com"),
        Breadcrumb::new("control", "Control", "/\n/example.com"),
    ] {
        let bad = ActiveAdmin::new("Test")
            .open_by_default()
            .breadcrumbs([crumb.clone()]);
        let bad_page = ActiveAdmin::new("Test")
            .open_by_default()
            .script("")
            .page(Page::new("p", "Page").breadcrumb(crumb));
        for active_admin in [bad, bad_page] {
            assert!(
                matches!(active_admin.mount(Router::new(), &ctx), Err(err) if err.to_string().contains("breadcrumb"))
            );
        }
    }
    let crumb = Breadcrumb::new("twice", "Twice", "/");
    assert!(ActiveAdmin::new("Test")
        .open_by_default()
        .breadcrumbs([crumb.clone(), crumb])
        .mount(Router::new(), &ctx)
        .is_err());
}
