use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{self, products, App, CATEGORIES, PRODUCTS};

const STATUS: &str = "/admin/api/resources/products/summary/status";

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(
            Field::text("name")
                .searchable()
                .searchable_individually()
                .summarizable(),
        )
        .field(Field::number("price").filterable())
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                .filterable()
                .summarizable(),
        )
        .field(
            Field::status("badge")
                .neutral(&["draft"])
                .success(&["published"])
                .for_column("status")
                .summarizable(),
        )
        .field(
            Field::text("description")
                .summarizable()
                .visible_if(|_, pid| async move { pid == "admin" }),
        )
        .field(Field::belongs_to("category_id", "categories", "name"))
        .scope("priced", "Priced", || {
            Condition::all().add(products::Column::Price.ne(9))
        })
        .scope("names", "Names", Condition::all)
        .scope_columns("names", &["name"])
        .per_page(2)
        .authorize(|_, pid, action| async move { pid != "denied" || action != Action::Read })
        .rows(|_, pid| async move {
            if pid == "staff" {
                Condition::all().add(products::Column::Price.lt(100)).into()
            } else {
                activeadmin::Rows::All
            }
        })
}

#[tokio::test]
async fn counts_all_values_in_the_filtered_authorized_list() {
    let app = support::app_with(products()).await;
    for (name, price, state) in [
        ("Tea Hot A", 4, "draft"),
        ("Tea Hot B", 5, "draft"),
        ("Tea Hot C", 6, "draft"),
        ("Tea Hot D", 7, "published"),
        ("Tea Cold", 8, "draft"),
        ("Coffee Hot", 10, "draft"),
        ("Tea Hot below filter", 2, "draft"),
        ("Tea Hot outside scope", 9, "draft"),
        ("Tea Hot unreachable", 100, "draft"),
    ] {
        let (code, body) = app
            .post(
                PRODUCTS,
                json!({ "name": name, "price": price, "status": state }),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
    }

    let narrowed = "q=Tea&s.name=Hot&scope=priced&f.price.from=3&page=99&per_page=2";
    let (code, chart) = app
        .staff("GET", &format!("{STATUS}?{narrowed}"), None)
        .await;
    assert_eq!(code, StatusCode::OK, "{chart}");
    assert_eq!(
        chart,
        json!({
            "values": [{"value":"draft","count":3},{"value":"published","count":1}], "more": false
        })
    );

    let (code, badge) = app
        .staff("GET", &format!("{PRODUCTS}/summary/badge?{narrowed}"), None)
        .await;
    assert_eq!(code, StatusCode::OK, "{badge}");
    assert_eq!(badge, chart);

    let (code, chart) = app
        .staff(
            "GET",
            &format!("{STATUS}?{narrowed}&f.status=published"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{chart}");
    assert_eq!(chart["values"], json!([{"value":"published","count":1}]));

    assert_eq!(
        app.get(&format!("{STATUS}?scope=names")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&format!("{PRODUCTS}/summary/price")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.staff("GET", &format!("{PRODUCTS}/summary/description"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.as_user("denied", "GET", STATUS, None).await.0,
        StatusCode::FORBIDDEN
    );
    let (code, empty) = app.get(&format!("{STATUS}?q=absent")).await;
    assert_eq!(code, StatusCode::OK, "{empty}");
    assert_eq!(empty, json!({ "values": [], "more": false }));
}

#[tokio::test]
async fn related_distribution_requires_a_visible_parent_and_only_counts_its_children() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                support::categories_with_products().rows(|_, pid| async move {
                    if pid == "staff" {
                        activeadmin::Rows::None
                    } else {
                        activeadmin::Rows::All
                    }
                }),
            )
            .resource(products())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &support::context().await)
            .unwrap(),
    };
    let category = support::category(&app, "One").await;
    app.product("Outside", 5).await;
    for (name, status) in [("Tea", "draft"), ("Coffee", "published")] {
        let (code, row) = app
            .post(
                PRODUCTS,
                json!({"name":name,"price":4,"status":status,"category_id":category}),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    let url = format!("{CATEGORIES}/{category}/has_many/products/category_id/summary/status");
    let (code, chart) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{chart}");
    assert_eq!(
        chart["values"],
        json!([{"value":"draft","count":1},{"value":"published","count":1}])
    );
    let (code, chart) = app.get(&format!("{url}?q=Tea")).await;
    assert_eq!(code, StatusCode::OK, "{chart}");
    assert_eq!(chart["values"], json!([{"value":"draft","count":1}]));
    assert_eq!(app.staff("GET", &url, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn reports_null_and_bounds_the_number_of_groups() {
    let app = support::app_with(products()).await;
    for index in 0..21 {
        app.product(&format!("Name {index:02}"), 3).await;
    }
    let (code, chart) = app.get(&format!("{PRODUCTS}/summary/name")).await;
    assert_eq!(code, StatusCode::OK, "{chart}");
    let values = chart["values"].as_array().unwrap();
    assert_eq!(values.len(), 20);
    assert_eq!(values[0], json!({"value":"Name 00","count":1}));
    assert_eq!(values[19], json!({"value":"Name 19","count":1}));
    assert_eq!(chart["more"], true);

    let (code, chart) = app.get(&format!("{PRODUCTS}/summary/description")).await;
    assert_eq!(code, StatusCode::OK, "{chart}");
    assert_eq!(chart["values"], json!([{"value":null,"count":21}]));
}

#[tokio::test]
async fn invalid_distributions_fail_at_mount() {
    let ctx = support::context().await;
    for field in [
        Field::text("name").hide_on_index().summarizable(),
        Field::text("name").visible_when(|_| true).summarizable(),
        Field::text("price").summarizable(),
        Field::textarea("description").summarizable(),
        Field::password("name", |value| Ok(value.to_string())).summarizable(),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(field);
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains("`summarizable`")),
            "{result:?}"
        );
    }

    let action = CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
        .field(Field::text("input").summarizable());
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products().action(action))
        .resource(support::categories_resource())
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&result, Err(error) if error.to_string().contains("action fields cannot be `summarizable`")),
        "{result:?}"
    );
}
