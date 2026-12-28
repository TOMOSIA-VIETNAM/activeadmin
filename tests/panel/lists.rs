//! Search, sorting and pages.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Card, Density, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{
    app_with, categories_resource, context, names, products, products_resource, App, PRODUCTS,
};

#[tokio::test]
async fn searches_sorts_and_paginates() {
    let app = App::new().await;
    for i in 1..=25 {
        app.product(&format!("Item {i:02}"), 100 - i).await;
    }

    // Newest first, 20 to a page.
    let (_, first) = app.get(PRODUCTS).await;
    assert_eq!(first["total"], 25);
    assert_eq!(first["total_pages"], 2);
    assert_eq!(names(&first).len(), 20);
    assert_eq!(names(&first)[0], "Item 25");
    let (_, second) = app.get(&format!("{PRODUCTS}?page=2")).await;
    assert_eq!(names(&second).len(), 5);

    let (_, cheapest) = app.get(&format!("{PRODUCTS}?sort=price&dir=asc")).await;
    assert_eq!(names(&cheapest)[0], "Item 25");
    let (_, dearest) = app.get(&format!("{PRODUCTS}?sort=price&dir=desc")).await;
    assert_eq!(names(&dearest)[0], "Item 01");

    let (_, found) = app.get(&format!("{PRODUCTS}?q=Item%200")).await;
    assert_eq!(found["total"], 9);

    // Columns not marked sortable, or not real, are ignored.
    for sort in ["status", "nope"] {
        let (status, list) = app.get(&format!("{PRODUCTS}?sort={sort}")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(names(&list)[0], "Item 25");
    }

    // A silly page number is an empty page, not a crash.
    let (status, far) = app
        .get(&format!("{PRODUCTS}?page=18446744073709551615"))
        .await;
    assert_eq!(status, StatusCode::OK, "{far}");
}

#[tokio::test]
async fn search_treats_wildcards_as_text() {
    let app = App::new().await;
    for name in ["Mouse", "100% cotton", "snake_case", "back\\slash"] {
        app.product(name, 1).await;
    }
    for (query, found) in [
        ("%25", "100% cotton"),
        ("_", "snake_case"),
        ("%5C", "back\\slash"),
    ] {
        let (_, list) = app.get(&format!("{PRODUCTS}?q={query}")).await;
        assert_eq!(names(&list), [found], "{query}");
    }
}

#[tokio::test]
async fn search_ignores_case_and_reads_numbers_as_text() {
    let ctx = context().await;
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable())
        .field(Field::number("price").searchable())
        .field(Field::select("status", &[("draft", "Draft")]));
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    app.product("Mouse", 4250).await;
    app.product("Desk", 10).await;
    for query in ["mouse", "MOUSE", "425"] {
        let (_, list) = app.get(&format!("{PRODUCTS}?q={query}")).await;
        assert_eq!(names(&list), ["Mouse"], "{query}");
    }
}

#[tokio::test]
async fn a_list_starts_in_its_own_order_and_page_size() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().default_sort("price").per_page(2))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    for (name, price) in [("B", 2), ("C", 3), ("A", 1)] {
        let body = json!({ "name": name, "price": price, "status": "draft" });
        assert_eq!(app.post(PRODUCTS, body).await.0, StatusCode::CREATED);
    }
    let list = app.get(PRODUCTS).await.1;
    assert_eq!(names(&list), ["A", "B"]);
    assert_eq!(list["total_pages"], 2);
    // The user's own sorting wins.
    let list = app.get(&format!("{PRODUCTS}?sort=price&dir=desc")).await.1;
    assert_eq!(names(&list), ["C", "B"]);
    // So does a size on offer; any other is ignored.
    let list = app.get(&format!("{PRODUCTS}?per_page=50")).await.1;
    assert_eq!(names(&list), ["A", "B", "C"]);
    let list = app.get(&format!("{PRODUCTS}?per_page=100000")).await.1;
    assert_eq!(names(&list).len(), 2);

    let meta = app.get("/admin/api/meta").await.1;
    let products = &meta["resources"][0];
    assert_eq!(
        products["sort"],
        json!([{ "key": "price", "descending": false }])
    );
    assert_eq!(products["page_sizes"], json!([2, 20, 50, 100]));
}

#[tokio::test]
async fn a_list_cannot_be_declared_wrong() {
    let ctx = context().await;
    for (resource, complaint) in [
        (products_resource().default_sort("pirce"), "pirce"),
        (products_resource().per_page(0), "from 1 to 100"),
        (products_resource().per_page(101), "from 1 to 100"),
        (
            products_resource().infinite_scroll().reorderable("price"),
            "infinite_scroll",
        ),
        (
            products_resource().group_by(&["nope"]),
            "can't group by `nope`",
        ),
        (
            products_resource().group_by(&["price", "price"]),
            "can't group by `price` twice",
        ),
        (
            products_resource()
                .group_by(&["price"])
                .default_group("name"),
            "isn't one of `group_by`",
        ),
        (
            products_resource()
                .group_by(&["price"])
                .reorderable("price"),
            "`group_by` lists can't be reordered",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(complaint), "{error}");
    }
}

#[tokio::test]
async fn a_list_can_load_more_instead_of_paging() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().infinite_scroll())
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["infinite_scroll"], true);
    assert_eq!(meta["resources"][1]["infinite_scroll"], false);
}

#[tokio::test]
async fn a_list_offers_the_columns_it_can_be_grouped_by() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            products_resource()
                .group_by(&["price"])
                .default_group("price"),
        )
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["group_by"], json!(["price"]));
    assert_eq!(meta["resources"][0]["default_group"], "price");
    assert_eq!(meta["resources"][1]["group_by"], json!([]));
    assert_eq!(
        meta["resources"][1]["default_group"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn grouping_respects_field_visibility_and_row_permissions() {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").sortable())
        .field(Field::text("status"))
        .field(
            Field::number("price")
                .sortable()
                .visible_if(|_, pid| async move { pid == "admin" }),
        )
        .group_by(&["price", "name"])
        .default_group("price")
        .authorize(|_, pid, action| async move { pid != "denied" || action != Action::Read })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Rows::Where(Condition::all().add(products::Column::Price.eq(5)))
            }
        });
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    for (name, price) in [("A", 20), ("B", 5), ("C", 5)] {
        app.product(name, price).await;
    }

    let (_, meta) = app.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(meta["resources"][0]["group_by"], json!(["name"]));
    assert!(meta["resources"][0]["default_group"].is_null());
    let url = format!("{PRODUCTS}?sort=price,name");
    let (status, shown) = app.staff("GET", &url, None).await;
    assert_eq!(status, StatusCode::OK, "{shown}");
    assert_eq!(names(&shown), ["B", "C"]);
    assert!(shown["rows"][0].get("price").is_none());
    assert_eq!(
        app.as_user("denied", "GET", &url, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn the_station_sets_page_sizes_for_every_list() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .per_page(2)
        .per_page_steps(&[2, 4])
        .resource(products_resource())
        .resource(categories_resource().per_page(3))
        .authorize(|_, _| async { true });
    let router = active_admin.mount(Router::new(), &ctx).unwrap();
    let app = App { router };
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["per_page"], 2);
    assert_eq!(meta["resources"][0]["page_sizes"], json!([2, 4]));
    // A resource's own size is offered besides.
    assert_eq!(meta["resources"][1]["per_page"], 3);
    assert_eq!(meta["resources"][1]["page_sizes"], json!([2, 3, 4]));

    for name in ["A", "B", "C", "D", "E"] {
        app.post(
            PRODUCTS,
            json!({ "name": name, "price": 1, "status": "draft" }),
        )
        .await;
    }
    for (asked, shown) in [("", 2), ("per_page=4", 4), ("per_page=50", 2)] {
        let list = app.get(&format!("{PRODUCTS}?{asked}")).await.1;
        assert_eq!(
            list["rows"].as_array().unwrap().len(),
            shown,
            "{asked}: {list}"
        );
    }
}

#[tokio::test]
async fn a_countless_list_says_only_whether_more_follows() {
    let app = app_with(products_resource().per_page(2).countless()).await;
    for name in ["A", "B", "C", "D"] {
        app.post(
            PRODUCTS,
            json!({ "name": name, "price": 1, "status": "draft" }),
        )
        .await;
    }
    for (asked, rows, more) in [
        ("page=1", 2, true),
        ("page=2", 2, false),
        ("page=3", 0, false),
        ("q=A", 1, false),
    ] {
        let list = app.get(&format!("{PRODUCTS}?{asked}")).await.1;
        assert_eq!(
            list["rows"].as_array().unwrap().len(),
            rows,
            "{asked}: {list}"
        );
        assert_eq!(list["more"], more, "{asked}: {list}");
        assert_eq!(list["total"], json!(null));
        assert_eq!(list["total_pages"], json!(null));
    }
}

#[tokio::test]
async fn station_density_reaches_resource_tables_and_dashboard_cards() {
    let ctx = context().await;
    let active_admin = || {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource().has_many("products", "category_id"))
            .resource(products_resource())
            .card(Card::list("recent", "Recent", "products", &["name"], 5))
            .card(
                Card::table("table", "Overview", &[("name", "Name")], |_| async {
                    Ok(vec![])
                })
                .density(Density::Normal),
            )
            .authorize(|_, _| async { true })
    };
    for (active_admin, expected) in [
        (active_admin(), "normal"),
        (active_admin().density(Density::Tight), "tight"),
        (active_admin().density("relaxed"), "relaxed"),
    ] {
        let app = App {
            router: active_admin.mount(Router::new(), &ctx).unwrap(),
        };
        let (status, meta) = app.get("/admin/api/meta").await;
        assert_eq!(status, StatusCode::OK);
        let resources = meta["resources"].as_array().unwrap();
        assert_eq!(resources.len(), 2);
        assert!(resources
            .iter()
            .all(|resource| resource["density"] == expected));

        let (status, dashboard) = app.get("/admin/api/dashboard").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(dashboard["cards"][0]["data"]["list"]["density"], expected);
        assert_eq!(dashboard["cards"][1]["data"]["table"]["density"], "normal");
    }
}

#[tokio::test]
async fn mount_refuses_an_unknown_row_density() {
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .density("compressed")
        .mount(Router::new(), &context().await)
        .expect_err("mounted")
        .to_string();
    assert!(refused.contains("`density`"), "{refused}");
    assert!(refused.contains("compressed"), "{refused}");
}

#[tokio::test]
async fn refuses_page_settings_that_cannot_work() {
    let ctx = context().await;
    let active_admin = || {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource())
    };
    let counted = products_resource()
        .scope("all", "All", sea_orm::Condition::all)
        .count_scopes()
        .countless();
    for (active_admin, said) in [
        (active_admin().per_page(0), "`per_page`"),
        (active_admin().per_page_steps(&[]), "`per_page_steps`"),
        (
            active_admin().per_page_steps(&[10, 500]),
            "`per_page_steps`",
        ),
        (active_admin().resource(counted), "count_scopes"),
    ] {
        let refused = active_admin
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
}
