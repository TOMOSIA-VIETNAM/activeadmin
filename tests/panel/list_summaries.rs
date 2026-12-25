use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, CustomAction, Field, Resource, Rows, Summary};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, names, products, App, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable().sortable())
        .field(
            Field::number("price")
                .sortable()
                .summary(Summary::Sum)
                .summary(Summary::Avg)
                .summary(Summary::Count)
                .summary(Summary::Min)
                .summary(Summary::Max)
                .visible_if(|_, pid| async move { pid != "redacted" }),
        )
        .field(Field::text("description").summary(Summary::Count))
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")]).filterable(),
        )
        .field(Field::belongs_to("category_id", "categories", "name"))
        .scope("priced", "Priced", || {
            Condition::all().add(products::Column::Price.gte(2))
        })
        .scope("names", "Names", Condition::all)
        .scope_columns("names", &["id", "name"])
        .per_page(2)
        .countless()
        .authorize(|_, pid, action| async move { action != Action::Read || pid != "denied" })
        .rows(|_, pid| async move {
            if pid == "staff" {
                Condition::all().add(products::Column::Price.lt(100)).into()
            } else {
                Rows::All
            }
        })
}

#[tokio::test]
async fn summary_uses_the_filtered_authorized_set_and_exact_page() {
    let app = crate::support::app_with(products()).await;
    for (name, price, status, description) in [
        ("Tea A", 2, "draft", Some("notes")),
        ("Tea B", 6, "draft", None),
        ("Tea C", 7, "draft", None),
        ("Tea cheap", 1, "draft", None),
        ("Tea published", 32, "published", None),
        ("Coffee", 23, "draft", None),
        ("Tea hidden", 123, "draft", None),
    ] {
        let (status, result) = app
            .post(
                PRODUCTS,
                json!({
                    "name":name,"price":price,"status":status,"description":description,
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{result}");
    }
    let base =
        format!("{PRODUCTS}?summaries=1&q=Tea&f.status=draft&scope=priced&sort=name&dir=asc");
    let (status, list) = app.staff("GET", &base, None).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["Tea A", "Tea B"]);
    assert_eq!(list["total"], Value::Null);
    assert_eq!(
        list["summaries"],
        json!({
            "price":{
                "sum":{"page":8.0,"all":15.0},"avg":{"page":4.0,"all":5.0},
                "count":{"page":2,"all":3},"min":{"page":2.0,"all":2.0},"max":{"page":6.0,"all":7.0}
            },
            "description":{"count":{"page":1,"all":1}}
        })
    );
    let (_, list) = app.staff("GET", &format!("{base}&page=2"), None).await;
    assert_eq!(names(&list), ["Tea C"]);
    assert_eq!(
        list["summaries"]["price"]["sum"],
        json!({"page":7.0,"all":15.0})
    );

    let (status, list) = app
        .staff(
            "GET",
            &format!("{PRODUCTS}?summaries=1&scope=priced&q=absent"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(names(&list).is_empty());
    assert_eq!(
        list["summaries"]["price"]["sum"],
        json!({"page":null,"all":null})
    );
    assert_eq!(
        list["summaries"]["price"]["count"],
        json!({"page":0,"all":0})
    );
    let (_, list) = app
        .get(&format!("{PRODUCTS}?summaries=1&scope=names"))
        .await;
    assert!(list.get("summaries").is_none());
    let (_, list) = app.get(PRODUCTS).await;
    assert!(list.get("summaries").is_none());
    let (status, list) = app
        .as_user("redacted", "GET", &format!("{PRODUCTS}?summaries=1"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(list["summaries"].get("price").is_none());
    assert!(list["summaries"]["description"]["count"]["all"].is_number());
    assert_eq!(
        app.as_user("denied", "GET", &base, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn related_summaries_stay_inside_the_parent() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(crate::support::categories_with_products())
            .resource(products())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let category = crate::support::category(&app, "One").await;
    app.product("outside", 5).await;
    let (status, made) = app
        .post(
            PRODUCTS,
            json!({"name":"inside","price":4,"status":"draft","category_id":category}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (status, list) = app
        .get(&format!(
            "/admin/api/resources/categories/{category}/has_many/products/category_id?summaries=1"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(
        list["summaries"]["price"]["sum"],
        json!({"page":4.0,"all":4.0})
    );
}

#[tokio::test]
async fn invalid_summaries_fail_at_mount() {
    let ctx = context().await;
    for (field, error) in [
        (
            Field::number("price")
                .summary(Summary::Min)
                .summary(Summary::Min),
            "once per field",
        ),
        (
            Field::number("price")
                .hide_on_index()
                .summary(Summary::Count),
            "stored index field",
        ),
        (
            Field::text("name").summary(Summary::Avg),
            "stored number field",
        ),
        (
            Field::number("name").summary(Summary::Max),
            "numeric column",
        ),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(field);
        let found = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&found, Err(found) if found.to_string().contains(error)),
            "{found:?}"
        );
    }
    let action = CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
        .field(Field::text("input").summary(Summary::Count));
    let found = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products().action(action))
        .resource(categories_resource())
        .mount(Router::new(), &ctx);
    assert!(matches!(&found, Err(error) if error.to_string().contains("action fields")));
}
